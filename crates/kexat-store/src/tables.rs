//! The tables of the encrypted database and the calls that save and read a record (SA 5.1,
//! ADR 0051). The database checks every rule of a row itself, so a mistake in this code ends in an
//! error and not in a wrong row.

use kexat_types::{ItemId, KeyEpoch, RecordKind, VaultId, VersionId, VersionNumber};
use rusqlite::{Connection, Params, types::Value};

use crate::{
    StoreError,
    database::{Database, failure},
};

/// Every object of the database in the order of creation. SQLite keeps these texts, and
/// [`Store::open`] compares them, so a change of one is a new schema version.
///
/// The tables `item` and `item_version` have no hidden row number, and their insert triggers refuse
/// a key that is there: `INSERT OR REPLACE` removes the old row without running the triggers for a
/// deletion (ADR 0051, amendment of 2026-12-30 on the agent-exposed flag, item 1).
const SCHEMA: [&str; 10] = [
    "CREATE TABLE vault (
    only_row INTEGER NOT NULL PRIMARY KEY CHECK (only_row = 1),
    vault_id BLOB NOT NULL CHECK (length(vault_id) = 16),
    schema_version INTEGER NOT NULL CHECK (schema_version = 1),
    key_epoch INTEGER NOT NULL CHECK (key_epoch >= 1)
) STRICT",
    "CREATE TABLE item (
    id BLOB NOT NULL PRIMARY KEY CHECK (length(id) = 16),
    kind INTEGER NOT NULL CHECK (kind IN (1, 3)),
    name TEXT NOT NULL CHECK (length(CAST(name AS BLOB)) BETWEEN 1 AND 256),
    created_by INTEGER NOT NULL CHECK (created_by IN (1, 2, 3)),
    current_version_id BLOB NOT NULL CHECK (length(current_version_id) = 16)
        REFERENCES item_version (version_id) DEFERRABLE INITIALLY DEFERRED
) STRICT, WITHOUT ROWID",
    "CREATE TABLE item_version (
    version_id BLOB NOT NULL PRIMARY KEY CHECK (length(version_id) = 16),
    item_id BLOB NOT NULL CHECK (length(item_id) = 16) REFERENCES item (id),
    number INTEGER NOT NULL CHECK (number >= 1),
    key_epoch INTEGER NOT NULL CHECK (key_epoch >= 1),
    origin INTEGER NOT NULL CHECK (origin IN (1, 2, 3, 4)),
    sealed BLOB NOT NULL CHECK (length(sealed) BETWEEN 41 AND 1048617)
) STRICT, WITHOUT ROWID",
    "CREATE UNIQUE INDEX item_version_number ON item_version (item_id, number)",
    "CREATE TRIGGER item_no_replace BEFORE INSERT ON item
WHEN EXISTS (SELECT 1 FROM item WHERE id = NEW.id)
BEGIN SELECT RAISE(ABORT, 'item exists'); END",
    "CREATE TRIGGER item_no_change BEFORE UPDATE OF id, kind ON item
BEGIN SELECT RAISE(ABORT, 'item is fixed'); END",
    "CREATE TRIGGER item_no_delete BEFORE DELETE ON item
BEGIN SELECT RAISE(ABORT, 'item stays'); END",
    "CREATE TRIGGER item_version_no_replace BEFORE INSERT ON item_version
WHEN EXISTS (SELECT 1 FROM item_version WHERE version_id = NEW.version_id)
    OR EXISTS (SELECT 1 FROM item_version WHERE item_id = NEW.item_id AND number = NEW.number)
BEGIN SELECT RAISE(ABORT, 'version exists'); END",
    "CREATE TRIGGER item_version_no_change BEFORE UPDATE ON item_version
BEGIN SELECT RAISE(ABORT, 'version is fixed'); END",
    "CREATE TRIGGER item_version_no_delete BEFORE DELETE ON item_version
BEGIN SELECT RAISE(ABORT, 'version stays'); END",
];

/// The version of [`SCHEMA`].
const SCHEMA_VERSION: i64 = 1;

/// Each record with its current version. A version that is missing or belongs to another record
/// gives NULL in its columns, and [`stored_version`] refuses that.
const RECORDS: &str = "SELECT item.id, item.kind, item.name, item.created_by, version.version_id,
    version.number, version.key_epoch, version.origin, version.sealed
FROM item LEFT JOIN item_version AS version
    ON version.version_id = item.current_version_id AND version.item_id = item.id";

/// The one row about the vault itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultRow {
    /// The identifier of the vault.
    pub vault_id: VaultId,
    /// The generation of the vault's keys.
    pub key_epoch: KeyEpoch,
}

/// Who created a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatedBy {
    /// The owner, in a root step.
    Owner,
    /// An ordinary save.
    Agent,
    /// An import.
    Import,
}

impl CreatedBy {
    /// The stored number (ADR 0051, amendment of 2026-12-30 on the stored numbers).
    fn number(self) -> i64 {
        match self {
            Self::Owner => 1,
            Self::Agent => 2,
            Self::Import => 3,
        }
    }

    /// Take the stored number.
    ///
    /// # Errors
    /// [`StoreError::Damaged`] for a number outside the set.
    fn from_number(number: i64) -> Result<Self, StoreError> {
        [Self::Owner, Self::Agent, Self::Import]
            .into_iter()
            .find(|created_by| created_by.number() == number)
            .ok_or(StoreError::Damaged)
    }
}

/// Where the value of a version comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The owner, in a root step.
    Owner,
    /// An ordinary save of a value that Kexat did not generate.
    AgentTyped,
    /// Kexat generated it.
    VaultGenerated,
    /// An import.
    Import,
}

impl Origin {
    /// The stored number (ADR 0051, amendment of 2026-12-30 on the stored numbers).
    fn number(self) -> i64 {
        match self {
            Self::Owner => 1,
            Self::AgentTyped => 2,
            Self::VaultGenerated => 3,
            Self::Import => 4,
        }
    }

    /// Take the stored number.
    ///
    /// # Errors
    /// [`StoreError::Damaged`] for a number outside the set.
    fn from_number(number: i64) -> Result<Self, StoreError> {
        [
            Self::Owner,
            Self::AgentTyped,
            Self::VaultGenerated,
            Self::Import,
        ]
        .into_iter()
        .find(|origin| origin.number() == number)
        .ok_or(StoreError::Damaged)
    }
}

/// A new record with its first version. It has no `Debug`, which would print the name.
pub struct NewVersion<'a> {
    /// The identifier of the record.
    pub item_id: ItemId,
    /// The identifier of the version.
    pub version_id: VersionId,
    /// The kind of the record.
    pub kind: RecordKind,
    /// The name of the record, 1 to 256 bytes.
    pub name: &'a str,
    /// Who creates the record.
    pub created_by: CreatedBy,
    /// Where the value comes from.
    pub origin: Origin,
    /// The generation of the keys that sealed the value.
    pub key_epoch: KeyEpoch,
    /// The sealed value, 41 to 1,048,617 bytes.
    pub sealed: &'a [u8],
}

/// A record with its current version. It has no `Debug`, which would print the name.
pub struct StoredVersion {
    /// The identifier of the record.
    pub item_id: ItemId,
    /// The identifier of the version.
    pub version_id: VersionId,
    /// The kind of the record.
    pub kind: RecordKind,
    /// The name of the record.
    pub name: String,
    /// The number of the version, counted for each record.
    pub number: VersionNumber,
    /// The generation of the keys that sealed the value.
    pub key_epoch: KeyEpoch,
    /// Who created the record.
    pub created_by: CreatedBy,
    /// Where the value comes from.
    pub origin: Origin,
    /// The sealed value.
    pub sealed: Vec<u8>,
}

/// The records of one open vault.
pub struct Store {
    database: Database,
}

impl Store {
    /// Create all tables and the row of the vault in one write.
    ///
    /// # Errors
    /// [`StoreError::Storage`] when the write fails, [`StoreError::Damaged`] when a page does.
    pub(crate) fn create(mut database: Database, vault: VaultRow) -> Result<Self, StoreError> {
        let key_epoch = stored_counter(vault.key_epoch.get())?;
        database.write(|db| {
            for sql in SCHEMA {
                db.execute(sql, ()).map_err(|e| failure(&e))?;
            }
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

    /// Take a database whose objects are exactly those of [`SCHEMA`] and that has its one row about
    /// the vault.
    ///
    /// # Errors
    /// [`StoreError::Damaged`] when it is not such a database, [`StoreError::Storage`] when a read
    /// fails.
    pub(crate) fn open(database: Database) -> Result<Self, StoreError> {
        // An index on `sqlite_schema` could hide a row (ADR 0013, amendment of 2026-12-30).
        let found = database.read(|db| {
            rows(
                db,
                "SELECT sql FROM main.sqlite_schema NOT INDEXED ORDER BY rowid",
                (),
            )
        })?;
        if found != SCHEMA.map(|sql| [Value::Text(sql.to_owned())]) {
            return Err(StoreError::Damaged);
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
        let found = self.database.read(|db| {
            rows(
                db,
                "SELECT vault_id, schema_version, key_epoch FROM vault",
                (),
            )
        })?;
        let [[vault_id, schema_version, key_epoch]] =
            <[_; 1]>::try_from(found).map_err(|_| StoreError::Damaged)?;
        if integer(schema_version)? != SCHEMA_VERSION {
            return Err(StoreError::Damaged);
        }
        Ok(VaultRow {
            vault_id: VaultId::from_bytes(id(vault_id)?).map_err(|_| StoreError::Damaged)?,
            key_epoch: KeyEpoch::new(counter(key_epoch)?).map_err(|_| StoreError::Damaged)?,
        })
    }

    /// Save a new record with its first version, both or neither.
    ///
    /// # Errors
    /// [`StoreError::Storage`] when an identifier exists already, a field breaks a rule of its
    /// table or the write fails, [`StoreError::Damaged`] when a page does.
    pub fn add(&mut self, version: &NewVersion<'_>) -> Result<(), StoreError> {
        let number = stored_counter(VersionNumber::FIRST.get())?;
        let key_epoch = stored_counter(version.key_epoch.get())?;
        self.database.write(|db| {
            // The record comes first: its link to the version is checked at the commit, the link
            // from the version to the record at once.
            db.execute(
                "INSERT INTO item (id, kind, name, created_by, current_version_id)
                VALUES (?1, ?2, ?3, ?4, ?5)",
                (
                    version.item_id.as_bytes(),
                    version.kind.number(),
                    version.name,
                    version.created_by.number(),
                    version.version_id.as_bytes(),
                ),
            )
            .map_err(|e| failure(&e))?;
            db.execute(
                "INSERT INTO item_version (version_id, item_id, number, key_epoch, origin, sealed)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (
                    version.version_id.as_bytes(),
                    version.item_id.as_bytes(),
                    number,
                    key_epoch,
                    version.origin.number(),
                    version.sealed,
                ),
            )
            .map_err(|e| failure(&e))?;
            Ok(())
        })
    }

    /// Read a record with its current version, or `None` when no record has the identifier.
    ///
    /// # Errors
    /// [`StoreError::Damaged`] when a field of the row is not valid, [`StoreError::Storage`] when
    /// the read fails.
    pub fn current(&self, item: ItemId) -> Result<Option<StoredVersion>, StoreError> {
        let sql = format!("{RECORDS} WHERE item.id = ?1");
        let found = self
            .database
            .read(|db| rows(db, &sql, (item.as_bytes(),)))?;
        found.into_iter().next().map(stored_version).transpose()
    }

    /// Read up to `limit` records in the order of their identifiers, from the first one after
    /// `after`, and say whether more follow. The caller keeps `limit` small: each record brings its
    /// sealed value of up to 1 MiB into memory.
    ///
    /// # Errors
    /// As [`Store::current`].
    pub fn list(
        &self,
        after: Option<ItemId>,
        limit: u32,
    ) -> Result<(Vec<StoredVersion>, bool), StoreError> {
        let sql = format!("{RECORDS} WHERE item.id > ?1 ORDER BY item.id LIMIT ?2");
        // Every identifier comes after the empty one.
        let after: &[u8] = after.as_ref().map_or(&[], |item| item.as_bytes());
        // One row more than asked for shows whether more follow.
        let with_next = i64::from(limit).saturating_add(1);
        let found = self
            .database
            .read(|db| rows(db, &sql, (after, with_next)))?;
        let limit = usize::try_from(limit).map_err(|_| StoreError::Storage)?;
        let more = found.len() > limit;
        let records = found.into_iter().take(limit).map(stored_version);
        Ok((records.collect::<Result<_, _>>()?, more))
    }

    /// Close the database.
    ///
    /// # Errors
    /// [`StoreError::Storage`] when the system refuses the last write.
    pub fn close(self) -> Result<(), StoreError> {
        self.database.close()
    }
}

/// Read every row of a query as raw values, to be checked after the page checks of
/// [`Database::read`]. A text that is not UTF-8 becomes NULL, which no field accepts.
///
/// # Errors
/// The error of `rusqlite` when the query fails.
fn rows<const N: usize>(
    db: &Connection,
    sql: &str,
    params: impl Params,
) -> rusqlite::Result<Vec<[Value; N]>> {
    let mut statement = db.prepare(sql)?;
    let found = statement.query_map(params, |row| {
        Ok(std::array::from_fn(|column| {
            row.get(column).unwrap_or(Value::Null)
        }))
    })?;
    found.collect()
}

/// Check one row of [`RECORDS`].
///
/// # Errors
/// [`StoreError::Damaged`] when a field is not valid.
fn stored_version(row: [Value; 9]) -> Result<StoredVersion, StoreError> {
    let [
        item_id,
        kind,
        name,
        created_by,
        version_id,
        number,
        key_epoch,
        origin,
        sealed,
    ] = row;
    let kind = u8::try_from(integer(kind)?).map_err(|_| StoreError::Damaged)?;
    let (Value::Text(name), Value::Blob(sealed)) = (name, sealed) else {
        return Err(StoreError::Damaged);
    };
    if !(1..=256).contains(&name.len()) || !(41..=1_048_617).contains(&sealed.len()) {
        return Err(StoreError::Damaged);
    }
    Ok(StoredVersion {
        item_id: ItemId::from_bytes(id(item_id)?).map_err(|_| StoreError::Damaged)?,
        version_id: VersionId::from_bytes(id(version_id)?).map_err(|_| StoreError::Damaged)?,
        kind: RecordKind::from_number(kind).map_err(|_| StoreError::Damaged)?,
        name,
        number: VersionNumber::new(counter(number)?).map_err(|_| StoreError::Damaged)?,
        key_epoch: KeyEpoch::new(counter(key_epoch)?).map_err(|_| StoreError::Damaged)?,
        created_by: CreatedBy::from_number(integer(created_by)?)?,
        origin: Origin::from_number(integer(origin)?)?,
        sealed,
    })
}

/// Take a stored number.
///
/// # Errors
/// [`StoreError::Damaged`] for a value of another type.
fn integer(value: Value) -> Result<i64, StoreError> {
    match value {
        Value::Integer(number) => Ok(number),
        _ => Err(StoreError::Damaged),
    }
}

/// Take the stored number of a counter.
///
/// # Errors
/// [`StoreError::Damaged`] for a negative number or a value of another type.
fn counter(value: Value) -> Result<u64, StoreError> {
    u64::try_from(integer(value)?).map_err(|_| StoreError::Damaged)
}

/// Take the 16 bytes of a stored identifier.
///
/// # Errors
/// [`StoreError::Damaged`] for another length or a value of another type.
fn id(value: Value) -> Result<[u8; 16], StoreError> {
    match value {
        Value::Blob(bytes) => bytes.try_into().map_err(|_| StoreError::Damaged),
        _ => Err(StoreError::Damaged),
    }
}

/// The number to store for a counter. A number in SQLite ends at 2^63 - 1.
///
/// # Errors
/// [`StoreError::Storage`] for a larger one.
fn stored_counter(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::Storage)
}

#[cfg(test)]
mod tests;
