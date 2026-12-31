use std::{
    env, fs,
    path::PathBuf,
    process::{self, Command},
};

use super::*;

// Made-up values.
const KEY: [u8; KEY_LENGTH] = *b"made-up database key for a test!";
const MARKER: &str = "made-up marker that no file may hold in the clear";

fn secret(bytes: &[u8]) -> SecretBuf {
    let mut buffer = SecretBuf::new(bytes.len()).unwrap();
    buffer.expose_mut().copy_from_slice(bytes);
    buffer
}

/// A folder of one test, which goes when the test ends.
struct Place(PathBuf);

impl Place {
    fn new(test: &str) -> Self {
        let name = format!("kexat-database-{}-{test}", process::id());
        // On a Mac this folder is behind a link, and SQLite refuses that.
        let folder = env::temp_dir().canonicalize().unwrap().join(name);
        fs::create_dir(&folder).unwrap();
        Self(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("vault.db")
    }

    fn create(&self) -> Database {
        Database::create(&self.file(), &secret(&KEY)).unwrap()
    }

    fn open(&self) -> Result<Database, StoreError> {
        Database::open(&self.file(), &secret(&KEY))
    }

    /// Whether a file of the folder holds the bytes.
    fn holds(&self, bytes: &[u8]) -> bool {
        fs::read_dir(&self.0).unwrap().any(|entry| {
            let content = fs::read(entry.unwrap().path()).unwrap();
            content.windows(bytes.len()).any(|part| part == bytes)
        })
    }

    fn change_byte(&self, position: usize) {
        let mut content = fs::read(self.file()).unwrap();
        content[position] ^= 1;
        fs::write(self.file(), content).unwrap();
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn save(database: &mut Database, value: &str) {
    database
        .write(|db| {
            db.execute_batch("CREATE TABLE IF NOT EXISTS made_up (value TEXT) STRICT")
                .and_then(|()| db.execute("INSERT INTO made_up VALUES (?1)", [value]))
                .map_err(|e| failure(&e))
        })
        .unwrap();
}

fn saved(database: &Database) -> Result<Vec<String>, StoreError> {
    database.read(|db| {
        db.prepare("SELECT value FROM made_up")?
            .query_map((), |row| row.get(0))?
            .collect()
    })
}

/// Runs a test in a process of its own, because the memory setting and the first connection belong
/// to the process. `test` is its name with all modules.
pub(crate) fn alone(test: &str, body: impl FnOnce()) {
    const CHILD: &str = "KEXAT_TEST_ALONE";
    if env::var_os(CHILD).is_some() {
        return body();
    }
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", test])
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

fn provider(db: &Connection) -> rusqlite::Result<String> {
    db.query_one("PRAGMA cipher_provider", (), |row| row.get(0))
}

#[test]
fn the_library_is_the_expected_build() {
    assert_eq!(start(), Ok(()));
    let db = Connection::open_in_memory().unwrap();
    let options = strings(&db, "PRAGMA compile_options").unwrap();
    assert!(build_is_expected(&options), "{options:?}");
}

/// The build leaves out the code that switches the log on when SQLCipher starts.
#[test]
fn the_log_is_off_when_sqlcipher_has_started() {
    alone(
        "database::tests::the_log_is_off_when_sqlcipher_has_started",
        || {
            assert!(kexat_sys::start_sqlite());
            let db = Connection::open_in_memory().unwrap();
            assert!(answers(&db, "PRAGMA cipher_log_level", "NONE").unwrap());
        },
    );
}

/// The log goes into a file at the level that SQLCipher sets by itself. The first part proves that a
/// wrong key writes a line there, so the second part fails when an open leaves the log on.
#[test]
fn an_open_writes_no_line_into_the_log() {
    alone(
        "database::tests::an_open_writes_no_line_into_the_log",
        || {
            let place = Place::new("log");
            drop(place.create());
            let wrong = secret(&[7; KEY_LENGTH]);
            let log = place.0.join("log");
            let switch = Connection::open_in_memory().unwrap();
            let log_into = |target: &str| {
                let target =
                    format!("PRAGMA cipher_log = '{target}'; PRAGMA cipher_log_level = WARN");
                switch.execute_batch(&target).unwrap();
            };

            log_into(log.to_str().unwrap());
            let db = Connection::open(place.file()).unwrap();
            let statement = key_statement(&wrong).unwrap();
            db.execute_batch(str::from_utf8(statement.expose()).unwrap())
                .unwrap();
            assert!(strings(&db, "SELECT name FROM sqlite_schema").is_err());
            drop(db);
            log_into("off");
            assert!(fs::read_to_string(&log).unwrap().contains("ERROR CORE"));

            fs::remove_file(&log).unwrap();
            log_into(log.to_str().unwrap());
            assert!(Database::open(&place.file(), &wrong).is_err());
            assert!(answers(&switch, "PRAGMA cipher_log_level", "NONE").unwrap());
            drop(place.open().unwrap());
            log_into("off");
            assert_eq!(fs::read_to_string(&log).unwrap(), "");
        },
    );
}

#[test]
fn a_build_with_one_other_option_is_refused() {
    let good = [
        "COMPILER=made-up",
        "EXTRA_INIT=sqlcipher_extra_init",
        "EXTRA_INIT_MUTEXED=sqlcipher_extra_init",
        "MAX_COLUMN=16",
        "MAX_EXPR_DEPTH=16",
        "OMIT_LOAD_EXTENSION",
        "TEMP_STORE=3",
    ]
    .map(str::to_owned);
    assert!(build_is_expected(&good));
    for missing in 1..good.len() {
        let mut options = good.to_vec();
        options.remove(missing);
        assert!(!build_is_expected(&options), "{options:?}");
    }
    for more in [
        "ENABLE_LOAD_EXTENSION",
        "ENABLE_FTS3",
        "ENABLE_FTS3_PARENTHESIS",
        "ENABLE_FTS5",
        "ENABLE_RTREE",
        "ENABLE_DBSTAT_VTAB",
        "ENABLE_DBSTAT_VTAB=1",
    ] {
        let mut options = good.to_vec();
        options.push(more.to_owned());
        assert!(!build_is_expected(&options), "{more}");
    }
}

#[test]
fn a_build_without_the_memory_setting_is_refused() {
    alone(
        "database::tests::a_build_without_the_memory_setting_is_refused",
        || {
            assert!(kexat_sys::start_sqlite());
            let db = Connection::open_in_memory().unwrap();
            assert_eq!(
                guard(&db, "PRAGMA cipher_memory_security", "1"),
                Err(StoreError::Guard)
            );
            db.execute_batch("PRAGMA cipher_memory_security = ON")
                .unwrap();
            assert_eq!(guard(&db, "PRAGMA cipher_memory_security", "1"), Ok(()));
        },
    );
}

#[test]
fn another_version_is_refused_before_the_key() {
    alone(
        "database::tests::another_version_is_refused_before_the_key",
        || {
            let other = Build {
                version: "4.22.0 community",
                ..BUILD
            };
            assert!(kexat_sys::start_sqlite());
            assert_eq!(first_connection(&other), Err(StoreError::Guard));
            let db = Connection::open_in_memory().unwrap();
            assert_eq!(give_key(&db, &secret(&KEY), &other), Err(StoreError::Guard));
            assert_eq!(provider(&db), Err(rusqlite::Error::QueryReturnedNoRows));
            assert_eq!(give_key(&db, &secret(&KEY), &BUILD), Ok(()));
            assert_eq!(provider(&db).as_deref(), Ok(BUILD.provider));
        },
    );
}

#[test]
fn another_provider_is_refused_at_the_first_connection() {
    alone(
        "database::tests::another_provider_is_refused_at_the_first_connection",
        || {
            let other = Build {
                provider: "libtomcrypt",
                ..BUILD
            };
            assert!(kexat_sys::start_sqlite());
            assert_eq!(first_connection(&other), Err(StoreError::Guard));
            assert_eq!(first_connection(&BUILD), Ok(()));
        },
    );
}

#[test]
fn only_the_exact_answer_passes_the_guard() {
    start().unwrap();
    let db = Connection::open_in_memory().unwrap();
    for answer in [
        "'4.20.0 community'",
        "'4.21.1 community'",
        "'4.21.0'",
        "'4.21.0 community '",
        "''",
        "NULL",
        "x'342E32312E3020636F6D6D756E697479'",
        "'made up' WHERE false",
        "no_such_column",
    ] {
        assert_eq!(
            guard(&db, &format!("SELECT {answer}"), BUILD.version),
            Err(StoreError::Guard),
            "{answer}"
        );
    }
    assert_eq!(
        guard(&db, "SELECT '4.21.0 community'", BUILD.version),
        Ok(())
    );
}

#[test]
fn every_setting_holds_on_an_open_database() {
    let place = Place::new("settings");
    let database = place.create().0.into_inner().unwrap();
    for (_, ask, answer) in SETTINGS {
        assert_eq!(answers(&database, ask, answer), Ok(true), "{ask}");
    }
    for (switch, on) in SWITCHES {
        assert_eq!(database.db_config(switch), Ok(on));
    }
    let no_checkpoint = DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE;
    assert_eq!(database.db_config(no_checkpoint), Ok(false));
}

#[test]
fn a_value_that_needs_too_much_memory_is_an_error() {
    let database = Place::new("huge").create();
    let length = |bytes: u32| {
        let sql = format!("SELECT length(randomblob({bytes}))");
        database.read(|db| db.query_one(&sql, (), |row| row.get::<_, u32>(0)))
    };
    assert_eq!(length(100_000_000), Err(StoreError::Storage));
    assert_eq!(length(2_000_000), Ok(2_000_000));
}

#[test]
fn a_saved_value_is_there_after_a_new_open() {
    let place = Place::new("saved");
    let mut database = place.create();
    save(&mut database, MARKER);
    database.close().unwrap();
    assert_eq!(saved(&place.open().unwrap()).unwrap(), [MARKER]);
    assert_eq!(fs::read_dir(&place.0).unwrap().count(), 1);
}

#[test]
fn a_failed_change_leaves_nothing() {
    let place = Place::new("failed-change");
    let mut database = place.create();
    save(&mut database, "first");
    let refused: Result<(), _> = database.write(|db| {
        db.execute("INSERT INTO made_up VALUES ('second')", ())
            .map_err(|e| failure(&e))?;
        Err(StoreError::Damaged)
    });
    assert_eq!(refused, Err(StoreError::Damaged));
    assert_eq!(saved(&database).unwrap(), ["first"]);
    save(&mut database, "third");
    assert_eq!(saved(&database).unwrap(), ["first", "third"]);
}

/// Only one process opens a vault, so no write waits for another one in normal use.
#[test]
fn a_write_beside_an_open_one_is_refused() {
    let place = Place::new("two-writers");
    let mut first = place.create();
    save(&mut first, "first");
    let mut second = place.open().unwrap();
    first
        .write(|db| {
            db.execute("INSERT INTO made_up VALUES ('second')", ())
                .map_err(|e| failure(&e))?;
            let refused = second.write(|_| Ok(()));
            assert_eq!(refused, Err(StoreError::Storage));
            assert_eq!(saved(&second).unwrap(), ["first"]);
            Ok(())
        })
        .unwrap();
    assert_eq!(saved(&second).unwrap(), ["first", "second"]);
    save(&mut second, "third");
    assert_eq!(saved(&first).unwrap(), ["first", "second", "third"]);
}

#[test]
fn no_file_holds_a_value_in_the_clear() {
    let place = Place::new("clear");
    let mut database = place.create();
    save(&mut database, MARKER);
    assert!(place.0.join("vault.db-wal").exists());
    assert!(!place.holds(MARKER.as_bytes()));
    database.close().unwrap();
    assert!(!place.holds(MARKER.as_bytes()));
    assert!(!place.holds(b"SQLite format 3"));
    assert!(!place.holds(&KEY));

    // The search finds the value where nothing encrypts it.
    let control = Connection::open(place.0.join("control.db")).unwrap();
    control
        .execute_batch(&format!(
            "CREATE TABLE made_up AS SELECT '{MARKER}' AS value"
        ))
        .unwrap();
    assert!(place.holds(MARKER.as_bytes()));
}

#[test]
fn a_damaged_or_foreign_file_is_refused_and_stays_as_it_is() {
    let place = Place::new("damaged");
    let mut database = place.create();
    save(&mut database, MARKER);
    database.close().unwrap();
    let good = fs::read(place.file()).unwrap();

    let refused = |content: &[u8], key: &[u8; KEY_LENGTH], what: &str| {
        fs::write(place.file(), content).unwrap();
        let result = Database::open(&place.file(), &secret(key)).err();
        assert_eq!(result, Some(StoreError::Damaged), "{what}");
        assert_eq!(fs::read(place.file()).unwrap(), content, "{what}");
        // A file that SQLite takes for its own at first gets a log, which stays empty.
        let log = fs::metadata(place.0.join("vault.db-wal")).map_or(0, |log| log.len());
        assert_eq!(log, 0, "{what}");
    };
    // The salt, the encrypted part, the nonce and the tag of the first page.
    for position in [0, 15, 16, 2000, 4015, 4016, 4031, 4032, 4095] {
        let mut content = good.clone();
        content[position] ^= 1;
        refused(&content, &KEY, &format!("byte {position}"));
    }
    let mut other_key = KEY;
    other_key[31] ^= 1;
    refused(&good, &other_key, "another key");
    refused(&[], &KEY, "an empty file");
    refused(&good[..100], &KEY, "a part of the first page");
    refused(&good[..4096], &KEY, "the first page alone");
    refused(&vec![0x5a; good.len()], &KEY, "no database");
    fs::write(place.file(), &good).unwrap();
    assert!(place.open().is_ok());
}

#[test]
fn a_refused_open_leaves_the_log_of_a_killed_process() {
    let place = Place::new("killed");
    let mut database = place.create();
    save(&mut database, MARKER);
    // The files as a kill would leave them.
    let log = place.0.join("vault.db-wal");
    let (file, content) = (fs::read(place.file()).unwrap(), fs::read(&log).unwrap());
    database.close().unwrap();
    fs::write(place.file(), &file).unwrap();
    fs::write(&log, &content).unwrap();

    let mut other_key = KEY;
    other_key[0] ^= 1;
    let result = Database::open(&place.file(), &secret(&other_key)).err();
    assert_eq!(result, Some(StoreError::Damaged));
    assert_eq!(fs::read(place.file()).unwrap(), file);
    assert_eq!(fs::read(&log).unwrap(), content);
    assert_eq!(saved(&place.open().unwrap()).unwrap(), [MARKER]);
}

#[test]
fn a_damaged_later_page_is_never_half_an_answer() {
    let place = Place::new("later-page");
    let mut database = place.create();
    save(&mut database, &"made-up long value ".repeat(5000));
    database.close().unwrap();
    let length = fs::metadata(place.file()).unwrap().len();
    place.change_byte(usize::try_from(length).unwrap() - 2000);
    let mut database = place.open().unwrap();
    assert_eq!(saved(&database), Err(StoreError::Damaged));
    // The connection is closed, so nothing is read or saved after the damage.
    assert!(database.0.borrow().is_none());
    let read = database.read(|db| db.query_one("SELECT 1", (), |_| Ok(())));
    assert_eq!(read, Err(StoreError::Damaged));
    assert_eq!(database.write(|_| Ok(())), Err(StoreError::Damaged));
    assert_eq!(database.close(), Err(StoreError::Damaged));

    let mut database = place.open().unwrap();
    let written = database.write(|db| {
        db.execute("UPDATE made_up SET value = value || 'more'", ())
            .map_err(|e| failure(&e))
    });
    assert_eq!(written, Err(StoreError::Damaged));
    assert!(database.0.borrow().is_none());
}

/// The newest page is damaged in the log while the database is open. The older one in the file is good
/// and has to stay, and the next open goes back to it.
#[test]
fn a_page_that_is_damaged_in_the_log_never_replaces_the_good_one() {
    let place = Place::new("log-page");
    let mut database = place.create();
    save(&mut database, "first");
    database.close().unwrap();
    let mut database = place.open().unwrap();
    save(&mut database, "second");
    let file = fs::read(place.file()).unwrap();
    let log = place.0.join("vault.db-wal");
    let mut content = fs::read(&log).unwrap();
    // The log starts with 32 bytes and each page in it with 24. In place, so that SQLite sees it.
    content[32 + 24 + 2000] ^= 1;
    fs::write(&log, &content).unwrap();
    // SQLite reads the page again only when it keeps none.
    database
        .read(|db| db.execute_batch("PRAGMA shrink_memory"))
        .unwrap();

    assert_eq!(saved(&database), Err(StoreError::Damaged));
    drop(database);
    assert_eq!(fs::read(place.file()).unwrap(), file);
    assert_eq!(fs::read(&log).unwrap(), content);
    assert_eq!(saved(&place.open().unwrap()).unwrap(), ["first"]);
}

#[test]
fn a_dropped_database_keeps_every_save_in_its_log() {
    let place = Place::new("dropped");
    let mut database = place.create();
    save(&mut database, "first");
    drop(database);
    let mut database = place.open().unwrap();
    save(&mut database, "second");
    drop(database);
    let database = place.open().unwrap();
    assert_eq!(saved(&database).unwrap(), ["first", "second"]);
    // A close moves them into the file.
    database.close().unwrap();
    assert!(!place.0.join("vault.db-wal").exists());
    assert_eq!(saved(&place.open().unwrap()).unwrap(), ["first", "second"]);
}

#[test]
fn only_an_absolute_path_is_opened() {
    start().unwrap();
    for path in [
        "",
        "vault.db",
        "file:vault.db",
        "file:/vault.db",
        ":memory:",
    ] {
        let result = Database::connect(Path::new(path), &secret(&KEY)).err();
        assert_eq!(result, Some(StoreError::Storage), "{path}");
        assert!(path.is_empty() || !Path::new(path).exists());
    }
}

#[test]
fn a_file_that_is_there_is_never_a_new_database() {
    let place = Place::new("exists");
    fs::write(place.file(), b"made up").unwrap();
    let result = Database::create(&place.file(), &secret(&KEY)).err();
    assert_eq!(result, Some(StoreError::Exists));
    assert_eq!(fs::read(place.file()).unwrap(), b"made up");
}

#[test]
fn a_key_of_another_length_is_refused() {
    for length in [1, 31, 33, 64] {
        let result = key_statement(&secret(&vec![7; length])).err();
        assert_eq!(result, Some(StoreError::Storage), "{length}");
    }
    let statement = key_statement(&secret(&KEY)).unwrap();
    let digits: String = KEY.iter().map(|byte| format!("{byte:02x}")).collect();
    let expected = format!("PRAGMA key = \"x'{digits}'\"");
    assert!(statement.expose() == expected.as_bytes());
}
