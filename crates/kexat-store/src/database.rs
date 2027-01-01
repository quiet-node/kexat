//! The one way to open an encrypted database (ADR 0013). No other code of Kexat opens one.

use std::{cell::RefCell, path::Path, sync::OnceLock, time::Duration};

use kexat_sys::SecretBuf;
use kexat_types::KEY_LENGTH;
use rusqlite::{
    Connection, ErrorCode, OpenFlags, Transaction, TransactionBehavior, config::DbConfig,
    types::ValueRef,
};

use crate::StoreError;

/// Length of the text that gives the key to SQLCipher, see [`key_text`].
const KEY_TEXT_LENGTH: usize = 67;
const _: () = assert!(KEY_TEXT_LENGTH == 2 + 2 * KEY_LENGTH + 1);

/// What SQLCipher has to say about itself.
struct Build {
    version: &'static str,
    provider: &'static str,
}

/// The pinned build. Kexat runs on macOS only; Linux builds and tests it with OpenSSL.
const BUILD: Build = Build {
    version: "4.21.0 community",
    provider: if cfg!(target_os = "macos") {
        "commoncrypto"
    } else {
        "openssl"
    },
};

/// The longest wait for a lock that another program holds on the files. None is meant to, and the
/// owner waits for the answer to each save.
const WAIT_FOR_OTHERS: Duration = Duration::from_millis(200);

/// The settings of every connection, each with the answer that proves it. `journal_mode` is the
/// first that reads the file, so it comes last. The first one caps the memory of SQLite, so that a
/// file with a huge value ends in an error; no value of a vault comes near it.
const SETTINGS: [(&str, &str, &str); 6] = [
    (
        "PRAGMA hard_heap_limit = 67108864",
        "PRAGMA hard_heap_limit",
        "67108864",
    ),
    ("PRAGMA synchronous = FULL", "PRAGMA synchronous", "2"),
    ("PRAGMA fullfsync = ON", "PRAGMA fullfsync", "1"),
    ("PRAGMA secure_delete = ON", "PRAGMA secure_delete", "1"),
    ("PRAGMA foreign_keys = ON", "PRAGMA foreign_keys", "1"),
    ("PRAGMA journal_mode = WAL", "PRAGMA journal_mode", "wal"),
];
/// The switches of every connection, each of which answers with its new state.
const SWITCHES: [(DbConfig, bool); 4] = [
    (DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true),
    (DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false),
    (DbConfig::SQLITE_DBCONFIG_DQS_DML, false),
    (DbConfig::SQLITE_DBCONFIG_DQS_DDL, false),
];

/// An open encrypted database whose first read has passed the page checks of SQLCipher.
///
/// It holds no connection any more after a page has failed a check (ADR 0013, amendment of
/// 2026-12-26, point 1). Every later call then ends with [`StoreError::Damaged`].
pub(crate) struct Database(RefCell<Option<Connection>>);

impl Database {
    /// Create the database at an absolute path where no file is.
    ///
    /// # Errors
    /// [`StoreError::Exists`] when a file is there, else as [`Database::open`].
    pub(crate) fn create(path: &Path, key: &SecretBuf) -> Result<Self, StoreError> {
        // `create_new` never opens a file that is there. SQLite then finds an empty file, which it
        // takes for a new database.
        crate::folder::new_file(path)?;
        Self::connect(path, key)
    }

    /// Open the database at an absolute path.
    ///
    /// # Errors
    /// [`StoreError::Guard`] when SQLCipher is not the expected build, [`StoreError::Damaged`]
    /// for a wrong key or a damaged file, [`StoreError::Storage`] for every other failure.
    pub(crate) fn open(path: &Path, key: &SecretBuf) -> Result<Self, StoreError> {
        // An empty file is a new database for SQLite, and a vault never is one.
        let length = std::fs::metadata(path)
            .map_err(|_| StoreError::Storage)?
            .len();
        if length == 0 {
            return Err(StoreError::Damaged);
        }
        Self::connect(path, key)
    }

    /// Open the file at an absolute path, check the build, give the key and read the first page.
    ///
    /// # Errors
    /// As [`Database::open`], and [`StoreError::NotStarted`] when SQLCipher did not start.
    fn connect(path: &Path, key: &SecretBuf) -> Result<Self, StoreError> {
        // SQLite reads a name that starts with `file:` as a URI; an absolute path starts with `/`.
        if !path.is_absolute() {
            return Err(StoreError::Storage);
        }
        start()?;
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW;
        let connection = Connection::open_with_flags(path, flags).map_err(|e| failure(&e))?;
        connection
            .busy_timeout(WAIT_FOR_OTHERS)
            .map_err(|e| failure(&e))?;
        give_key(&connection, key, &BUILD)?;
        // SQLite moves the write-ahead log into the file at the last close, without a check of its
        // pages. Only `close` allows that. A connection that is dropped, because the vault is refused
        // or a page is damaged, leaves both files as they are.
        set_switch(
            &connection,
            DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            true,
        )?;
        configure(&connection)?;
        let first = connection.query_one("SELECT count(*) FROM sqlite_schema", (), |_| Ok(()));
        intact(&connection)?;
        first.map_err(|e| failure(&e))?;
        Ok(Self(RefCell::new(Some(connection))))
    }

    /// Run queries and give back their result only after SQLCipher confirms that every page it
    /// read was authentic (ADR 0013, amendment of 2026-12-26, point 1).
    ///
    /// # Errors
    /// [`StoreError::Damaged`] when a page was not authentic or an earlier one was not, else the
    /// sorted error of the queries ([`failure`]).
    pub(crate) fn read<T>(
        &self,
        queries: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<T, StoreError> {
        let (result, intact) = match &*self.0.borrow() {
            Some(db) => (queries(db).map_err(|e| failure(&e)), intact(db)),
            None => return Err(StoreError::Damaged),
        };
        if intact.is_err() {
            self.0.replace(None);
        }
        intact.and(result)
    }

    /// Run one change in one transaction. `Ok` means that it is saved; after an error nothing of
    /// it is, except after [`StoreError::Storage`], where only a new open shows it. A saved change
    /// goes from the write-ahead log into the file at once ([`Database::empty_log`]).
    ///
    /// # Errors
    /// [`StoreError::Damaged`] when a page was not authentic or an earlier one was not,
    /// [`StoreError::Storage`] when the transaction fails, else the error of the change.
    pub(crate) fn write<T>(
        &mut self,
        change: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let connection = self.0.get_mut();
        let db = connection.as_mut().ok_or(StoreError::Damaged)?;
        let result = in_transaction(db, change);
        if result.is_ok() {
            self.empty_log();
        } else if intact(db).is_err() {
            *connection = None;
        }
        result
    }

    /// Move the write-ahead log into the file and empty it. At an open, SQLite reads the log up to
    /// the first damaged page and leaves out the rest without an error, so every save that is in the
    /// log alone is lost with that page. An empty log has none to lose.
    ///
    /// A failure is not reported, because it takes nothing away: SQLite empties the log only after
    /// it has flushed the file, and until then every save is still in the log. The next call tries
    /// it again.
    pub(crate) fn empty_log(&self) {
        if let Some(db) = &*self.0.borrow() {
            let _ = db.query_one("PRAGMA wal_checkpoint(TRUNCATE)", (), |_| Ok(()));
        }
    }

    /// Close the database. The write-ahead log goes into the file.
    ///
    /// # Errors
    /// [`StoreError::Damaged`] when a page was not authentic earlier, else the error of SQLite.
    pub(crate) fn close(self) -> Result<(), StoreError> {
        let connection = self.0.into_inner().ok_or(StoreError::Damaged)?;
        set_switch(
            &connection,
            DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            false,
        )?;
        connection.close().map_err(|(_, e)| failure(&e))
    }
}

/// Run one change in one transaction, which commits only when every page it read was authentic.
///
/// # Errors
/// As [`Database::write`].
fn in_transaction<T>(
    db: &mut Connection,
    change: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let transaction = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| failure(&e))?;
    let result = change(&transaction);
    match intact(&transaction).and(result) {
        Ok(result) => {
            transaction.commit().map_err(|e| failure(&e))?;
            Ok(result)
        }
        Err(error) => {
            transaction.rollback().map_err(|_| StoreError::Storage)?;
            Err(error)
        }
    }
}

/// Start SQLCipher once for the whole process. A failed start is final, because a second one
/// would use freed memory (ADR 0013, amendment of 2026-12-26).
///
/// # Errors
/// [`StoreError::NotStarted`], or [`StoreError::Guard`] when the build is not the expected one.
pub(crate) fn start() -> Result<(), StoreError> {
    static STARTED: OnceLock<Result<(), StoreError>> = OnceLock::new();
    *STARTED.get_or_init(|| {
        if !kexat_sys::start_sqlite() {
            return Err(StoreError::NotStarted);
        }
        first_connection(&BUILD)
    })
}

/// Look at the build of SQLCipher on a connection to no file, before any other opens (ADR 0013,
/// amendment of 2026-12-28, point 3). A wrong build then never gets the key of a vault.
///
/// # Errors
/// [`StoreError::Guard`] when the build is not the expected one.
fn first_connection(build: &Build) -> Result<(), StoreError> {
    let key = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Guard)?;
    let connection = Connection::open_in_memory().map_err(|_| StoreError::Guard)?;
    // The key is 32 zero bytes. It protects nothing.
    give_key(&connection, &key, build)?;
    let functions = strings(
        &connection,
        "SELECT DISTINCT name FROM pragma_function_list",
    )?;
    connection.close().map_err(|_| StoreError::Guard)?;
    if functions.iter().any(|name| name == "sqlcipher_export") {
        Ok(())
    } else {
        Err(StoreError::Guard)
    }
}

/// All answers of a statement that gives texts.
///
/// # Errors
/// [`StoreError::Guard`] when the statement fails or an answer is no text.
fn strings(db: &Connection, sql: &str) -> Result<Vec<String>, StoreError> {
    db.prepare(sql)
        .and_then(|mut statement| statement.query_map((), |row| row.get(0))?.collect())
        .map_err(|_| StoreError::Guard)
}

/// Whether the options are those of ADR 0013: temporary data in memory only, SQLCipher ready
/// before the first connection, and none of the modules that Kexat leaves out.
fn build_is_expected(options: &[String]) -> bool {
    const LISTED: &[&str] = &[
        "OMIT_LOAD_EXTENSION",
        "MAX_COLUMN=16",
        "MAX_EXPR_DEPTH=16",
        "TEMP_STORE=3",
        "EXTRA_INIT=sqlcipher_extra_init",
        "EXTRA_INIT_MUTEXED=sqlcipher_extra_init",
    ];
    const LEFT_OUT: [&str; 6] = [
        "ENABLE_LOAD_EXTENSION",
        "ENABLE_FTS3",
        "ENABLE_FTS3_PARENTHESIS",
        "ENABLE_FTS5",
        "ENABLE_RTREE",
        "ENABLE_DBSTAT_VTAB",
    ];
    let name = |option: &str| option.split('=').next().unwrap_or_default().to_owned();
    LISTED
        .iter()
        .all(|listed| options.iter().any(|option| option == listed))
        && !options
            .iter()
            .any(|option| LEFT_OUT.contains(&name(option).as_str()))
}

/// Check the build and give the key once, in the order of ADR 0013 (amendments of 2026-12-28 and
/// 2026-12-31). Nothing here reads a page. The build leaves the log of SQLCipher off; the first
/// statement keeps it off where a build does not.
///
/// # Errors
/// [`StoreError::Guard`] for every answer that is not the expected one, none and an error included,
/// and [`StoreError::Storage`] for a key of another length or no memory for its text.
fn give_key(db: &Connection, key: &SecretBuf, build: &Build) -> Result<(), StoreError> {
    guard(db, "PRAGMA cipher_log_level = NONE", "NONE")?;
    db.execute_batch("PRAGMA cipher_memory_security = ON")
        .map_err(|_| StoreError::Guard)?;
    guard(db, "PRAGMA cipher_memory_security", "1")?;
    guard(db, "PRAGMA cipher_version", build.version)?;
    if !build_is_expected(&strings(db, "PRAGMA compile_options")?) {
        return Err(StoreError::Guard);
    }
    db.key(None::<&str>, key_text(key)?.expose(), false)
        .map_err(|_| StoreError::Guard)?;
    guard(db, "PRAGMA cipher_provider", build.provider)
}

/// Refuse the build unless it gives this answer.
///
/// # Errors
/// [`StoreError::Guard`] for every other answer, none and an error included.
fn guard(db: &Connection, question: &str, answer: &str) -> Result<(), StoreError> {
    match answers(db, question, answer) {
        Ok(true) => Ok(()),
        _ => Err(StoreError::Guard),
    }
}

/// Set one switch and check its new state.
///
/// # Errors
/// [`StoreError::Storage`] when the switch does not take the state.
fn set_switch(db: &Connection, switch: DbConfig, on: bool) -> Result<(), StoreError> {
    match db.set_db_config(switch, on) {
        Ok(is_on) if is_on == on => Ok(()),
        _ => Err(StoreError::Storage),
    }
}

/// Set and read back every setting of a connection that has its key.
///
/// # Errors
/// [`StoreError::Storage`] when a setting does not hold, [`StoreError::Damaged`] when the first read
/// of the file fails.
fn configure(db: &Connection) -> Result<(), StoreError> {
    for (switch, on) in SWITCHES {
        set_switch(db, switch, on)?;
    }
    for (set, ask, answer) in SETTINGS {
        db.execute_batch(set).map_err(|e| failure(&e))?;
        if !answers(db, ask, answer).map_err(|e| failure(&e))? {
            return Err(StoreError::Storage);
        }
    }
    Ok(())
}

/// The raw key form of SQLCipher, `x'` and the key in hexadecimal digits and `'`, in a buffer that is
/// wiped (ADR 0013, amendment of 2026-12-22, point 7). It goes to SQLCipher by reference and never into
/// the text of a statement, which would leave copies (`third_party/sqlcipher/rusqlite-0.44.0.md`,
/// finding 4). SQLCipher keeps copies of its own (SEC 6).
///
/// # Errors
/// [`StoreError::Storage`] for a key of another length, or when there is no memory for the buffer.
fn key_text(key: &SecretBuf) -> Result<SecretBuf, StoreError> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    if key.expose().len() != KEY_LENGTH {
        return Err(StoreError::Storage);
    }
    let digits = key.expose().iter().flat_map(|byte| [byte >> 4, byte & 15]);
    let digits = digits.filter_map(|digit| DIGITS.get(usize::from(digit)).copied());
    let bytes = b"x'".iter().copied().chain(digits).chain([b'\'']);
    let mut text = SecretBuf::new(KEY_TEXT_LENGTH).map_err(|_| StoreError::Storage)?;
    for (place, byte) in text.expose_mut().iter_mut().zip(bytes) {
        *place = byte;
    }
    Ok(text)
}

/// Ask one question and compare the one answer.
///
/// # Errors
/// The error of `rusqlite` when the question fails or has not exactly one row.
fn answers(db: &Connection, question: &str, expected: &str) -> rusqlite::Result<bool> {
    db.query_one(question, (), |row| {
        Ok(match row.get_ref(0)? {
            ValueRef::Text(text) => text == expected.as_bytes(),
            ValueRef::Integer(number) => number.to_string() == expected,
            _ => false,
        })
    })
}

/// Whether every page read since the key was given was authentic.
///
/// # Errors
/// [`StoreError::Damaged`] when one was not, or when SQLCipher does not say so.
fn intact(db: &Connection) -> Result<(), StoreError> {
    match answers(db, "PRAGMA cipher_status", "1") {
        Ok(true) => Ok(()),
        _ => Err(StoreError::Damaged),
    }
}

/// Sort an error of `rusqlite` at once: its text can hold the path and the statement.
pub(crate) fn failure(error: &rusqlite::Error) -> StoreError {
    match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => StoreError::Damaged,
        _ => StoreError::Storage,
    }
}

#[cfg(test)]
pub(crate) mod tests;
