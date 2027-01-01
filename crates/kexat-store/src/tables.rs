//! The two tables of the encrypted database, `vault` and `login`, and the calls that write and read
//! the one row of `vault` (SA 5.1). The database checks every rule of a row itself, so a mistake in
//! this code ends in an error and not in a wrong row.

use kexat_types::{KeyEpoch, VaultId};
use rusqlite::{Connection, types::Value};

use crate::{
    StoreError,
    database::{Database, failure},
};

/// The first object of the database. SQLite keeps this text, and [`Store::open`] compares it, so a
/// change of it is a new schema version. It stays the same up to that number in every version, and
/// this table stays the first object, see [`refusal`].
const VAULT_TABLE: &str = "CREATE TABLE vault (
    only_row INTEGER NOT NULL PRIMARY KEY CHECK (only_row = 1),
    vault_id BLOB NOT NULL CHECK (length(vault_id) = 16),
    schema_version INTEGER NOT NULL CHECK (schema_version = 1),
    key_epoch INTEGER NOT NULL CHECK (key_epoch >= 1)
) STRICT";

/// The second object of the database, with one row for each saved login. The name and the username
/// stand in `sealed` with the password, so no column has them (ADR 0051). A row without a number of
/// its own has its id as the only key, so the table needs no index beside it.
const LOGIN_TABLE: &str = "CREATE TABLE login (
    item_id BLOB NOT NULL PRIMARY KEY CHECK (length(item_id) = 16),
    version_id BLOB NOT NULL CHECK (length(version_id) = 16),
    sealed BLOB NOT NULL
) STRICT, WITHOUT ROWID";

/// The version of the schema, which [`VAULT_TABLE`] names as well.
const SCHEMA_VERSION: i64 = 1;

/// The one row about the vault itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultRow {
    /// The identifier of the vault.
    pub vault_id: VaultId,
    /// The generation of the vault's keys.
    pub key_epoch: KeyEpoch,
}

/// The database of one open vault.
pub struct Store {
    pub(crate) database: Database,
}

impl Store {
    /// Create the two tables and the row of the vault in one write.
    ///
    /// # Errors
    /// [`StoreError::Storage`] when the write fails or the number of the key generation is above
    /// 2^63 - 1, where a number in SQLite ends, [`StoreError::Damaged`] when a page does not pass its
    /// check.
    pub(crate) fn create(mut database: Database, vault: VaultRow) -> Result<Self, StoreError> {
        let key_epoch = i64::try_from(vault.key_epoch.get()).map_err(|_| StoreError::Storage)?;
        database.write(|db| {
            db.execute(VAULT_TABLE, ()).map_err(|e| failure(&e))?;
            db.execute(LOGIN_TABLE, ()).map_err(|e| failure(&e))?;
            db.execute(
                "INSERT INTO vault (only_row, vault_id, schema_version, key_epoch)
                VALUES (1, ?1, ?2, ?3)",
                (vault.vault_id.as_bytes(), SCHEMA_VERSION, key_epoch),
            )
            .map_err(|e| failure(&e))?;
            Ok(())
        })?;
        Ok(Self { database })
    }

    /// Take a database whose only objects are the tables of [`VAULT_TABLE`] and [`LOGIN_TABLE`] and
    /// that has its one row about the vault. This build knows one schema, so no value of the file says
    /// which one to expect.
    ///
    /// The comparison holds for this moment. A program that has the key and may write the file can
    /// change the schema while the vault is open, and SQLite then reads the new one by itself (#474).
    ///
    /// # Errors
    /// [`StoreError::UnknownFormat`] when the database names another schema version,
    /// [`StoreError::Damaged`] when it is no such database, [`StoreError::Storage`] when a read fails.
    pub(crate) fn open(database: Database) -> Result<Self, StoreError> {
        // The order that ADR 0013 asks for (amendments of 2026-12-28, 2026-12-30 and, for the limits,
        // "SQLite takes at most 16 columns and an expression depth of 16"): the limits of the
        // build, then the key and the settings in `Database::open`, then this comparison, and only
        // then any other statement. A name of the schema can belong to a view, and a query would run
        // it. An index of the file on `sqlite_schema` could hide a row, so none is used. One row more
        // than the schema has is enough to refuse it.
        let found: Vec<[Value; 4]> = database.read(|db| {
            rows(
                db,
                "SELECT type, name, tbl_name, sql FROM main.sqlite_schema NOT INDEXED
                ORDER BY rowid LIMIT 3",
            )
        })?;
        if found != expected_schema() {
            return Err(refusal(&found));
        }
        let store = Self { database };
        store.vault()?;
        Ok(store)
    }

    /// Read the row about the vault.
    ///
    /// # Errors
    /// [`StoreError::Damaged`] when there is not exactly one valid row, [`StoreError::Storage`]
    /// when the read fails.
    pub fn vault(&self) -> Result<VaultRow, StoreError> {
        let found: Vec<[Value; 3]> = self.database.read(|db| {
            rows(
                db,
                "SELECT vault_id, schema_version, key_epoch FROM vault LIMIT 2",
            )
        })?;
        let [
            [
                Value::Blob(vault_id),
                Value::Integer(SCHEMA_VERSION),
                Value::Integer(key_epoch),
            ],
        ] = found.as_slice()
        else {
            return Err(StoreError::Damaged);
        };
        let vault_id =
            <[u8; 16]>::try_from(vault_id.as_slice()).map_err(|_| StoreError::Damaged)?;
        let key_epoch = u64::try_from(*key_epoch).map_err(|_| StoreError::Damaged)?;
        Ok(VaultRow {
            vault_id: VaultId::from_bytes(vault_id).map_err(|_| StoreError::Damaged)?,
            key_epoch: KeyEpoch::new(key_epoch).map_err(|_| StoreError::Damaged)?,
        })
    }

    /// Move what a killed process left in the write-ahead log into the file, then check every page
    /// of the file. Only for a vault that has passed every other check, since a vault that fails one
    /// of those keeps its log.
    ///
    /// # Errors
    /// As [`Database::check_file`].
    pub(crate) fn check_file(&self) -> Result<(), StoreError> {
        self.database.check_file()
    }

    /// Close the database and move its write-ahead log into the file. SQLite does not say when that
    /// fails: the log then stays. A store that is dropped leaves both as they are. Each time the next
    /// open finds the same row.
    ///
    /// # Errors
    /// [`StoreError::Storage`] when SQLite does not close the connection, [`StoreError::Damaged`]
    /// when a page did not pass its check earlier.
    pub fn close(self) -> Result<(), StoreError> {
        self.database.close()
    }
}

/// The two rows of `sqlite_schema` in a vault, each with the four values that ADR 0013 names. The
/// number of the root page is left out on purpose. A wrong number only makes a table read other pages
/// of this file, and whoever can change it could write any content into the right ones. The row about
/// the vault and the rows of the logins are checked at each read for that reason.
fn expected_schema() -> [[Value; 4]; 2] {
    [("vault", VAULT_TABLE), ("login", LOGIN_TABLE)]
        .map(|(name, sql)| ["table", name, name, sql].map(|text| Value::Text(text.to_owned())))
}

/// Why a database with other objects is refused: its first text names another schema version, or it
/// is damaged. Nothing else of such a file is read.
fn refusal(found: &[[Value; 4]]) -> StoreError {
    let version = |sql: &str| {
        let (start, _) = VAULT_TABLE.split_once("schema_version = ")?;
        let rest = sql.strip_prefix(start)?.strip_prefix("schema_version = ")?;
        rest.split_once(')')?.0.parse::<i64>().ok()
    };
    match found.first() {
        Some([.., Value::Text(sql)])
            if version(sql).is_some_and(|number| number != SCHEMA_VERSION) =>
        {
            StoreError::UnknownFormat
        }
        _ => StoreError::Damaged,
    }
}

/// Read every row of a query as raw values, to be checked after the page checks of
/// [`Database::read`]. A text that is not UTF-8 becomes a floating-point number, which no column
/// accepts.
///
/// # Errors
/// The error of `rusqlite` when the query fails.
fn rows<const N: usize>(db: &Connection, sql: &str) -> rusqlite::Result<Vec<[Value; N]>> {
    // A wider query does not build and needs a new decision (ADR 0013, amendment "SQLite takes at most
    // 16 columns and an expression depth of 16", point 3).
    const { assert!(N <= 12) };
    let mut statement = db.prepare(sql)?;
    let mut rows = statement.query(())?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        found.push(std::array::from_fn(|column| {
            row.get(column).unwrap_or(Value::Real(0.0))
        }));
    }
    Ok(found)
}

#[cfg(test)]
pub(crate) mod tests;
