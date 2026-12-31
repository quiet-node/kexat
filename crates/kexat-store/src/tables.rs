//! The tables of the encrypted database and the calls that save and read a record (SA 5.1,
//! ADR 0051). The database checks every rule of a row itself, so a mistake in this code ends in an
//! error and not in a wrong row.

use kexat_types::{ItemId, KeyEpoch, RecordKind, VaultId, VersionId, VersionNumber};
use rusqlite::{Connection, ToSql, params, types::Value};

use crate::{
    StoreError,
    database::{Database, failure},
};

/// Every object of the database in the order of creation. SQLite keeps these texts, and
/// [`Store::open`] compares them, so a change of one is a new schema version. The first text stays the
/// same up to that number in every version, see [`refusal`].
///
/// The tables `item` and `item_version` have no hidden row number, and their insert triggers refuse
/// a key that is there: `INSERT OR REPLACE` removes the old row without running the triggers for a
/// deletion (ADR 0051, amendment of 2026-12-30 on the agent-exposed flag, item 1).
const SCHEMA: [[&str; 4]; 10] = [
    [
        "table",
        "vault",
        "vault",
        "CREATE TABLE vault (
    only_row INTEGER NOT NULL PRIMARY KEY CHECK (only_row = 1),
    vault_id BLOB NOT NULL CHECK (length(vault_id) = 16),
    schema_version INTEGER NOT NULL CHECK (schema_version = 1),
    key_epoch INTEGER NOT NULL CHECK (key_epoch >= 1)
) STRICT",
    ],
    [
        "table",
        "item",
        "item",
        "CREATE TABLE item (
    id BLOB NOT NULL PRIMARY KEY CHECK (length(id) = 16),
    kind INTEGER NOT NULL CHECK (kind IN (1, 3)),
    name TEXT NOT NULL CHECK (length(CAST(name AS BLOB)) BETWEEN 1 AND 256),
    created_by INTEGER NOT NULL CHECK (created_by IN (1, 2, 3)),
    place_host TEXT CHECK (place_host IS NULL
        OR (kind = 3 AND length(CAST(place_host AS BLOB)) BETWEEN 1 AND 253)),
    deleted INTEGER NOT NULL CHECK (deleted IN (0, 1)),
    current_version_id BLOB NOT NULL CHECK (length(current_version_id) = 16)
        REFERENCES item_version (version_id) DEFERRABLE INITIALLY DEFERRED
) STRICT, WITHOUT ROWID",
    ],
    [
        "table",
        "item_version",
        "item_version",
        "CREATE TABLE item_version (
    version_id BLOB NOT NULL PRIMARY KEY CHECK (length(version_id) = 16),
    item_id BLOB NOT NULL CHECK (length(item_id) = 16) REFERENCES item (id),
    number INTEGER NOT NULL CHECK (number >= 1),
    created_at INTEGER NOT NULL CHECK (created_at >= 0),
    key_epoch INTEGER NOT NULL CHECK (key_epoch >= 1),
    origin INTEGER NOT NULL CHECK (origin IN (1, 2, 3, 4)),
    sealed BLOB NOT NULL CHECK (length(sealed) BETWEEN 41 AND 1048617)
) STRICT, WITHOUT ROWID",
    ],
    [
        "index",
        "item_version_number",
        "item_version",
        "CREATE UNIQUE INDEX item_version_number ON item_version (item_id, number)",
    ],
    [
        "trigger",
        "item_no_replace",
        "item",
        "CREATE TRIGGER item_no_replace BEFORE INSERT ON item
WHEN EXISTS (SELECT 1 FROM item WHERE id = NEW.id)
BEGIN SELECT RAISE(ABORT, 'item exists'); END",
    ],
    [
        "trigger",
        "item_no_change",
        "item",
        "CREATE TRIGGER item_no_change BEFORE UPDATE OF id, kind, created_by, place_host ON item
BEGIN SELECT RAISE(ABORT, 'item is fixed'); END",
    ],
    [
        "trigger",
        "item_no_delete",
        "item",
        "CREATE TRIGGER item_no_delete BEFORE DELETE ON item
BEGIN SELECT RAISE(ABORT, 'item stays'); END",
    ],
    [
        "trigger",
        "item_version_no_replace",
        "item_version",
        "CREATE TRIGGER item_version_no_replace BEFORE INSERT ON item_version
WHEN EXISTS (SELECT 1 FROM item_version WHERE version_id = NEW.version_id)
    OR EXISTS (SELECT 1 FROM item_version WHERE item_id = NEW.item_id AND number = NEW.number)
BEGIN SELECT RAISE(ABORT, 'version exists'); END",
    ],
    [
        "trigger",
        "item_version_no_change",
        "item_version",
        "CREATE TRIGGER item_version_no_change BEFORE UPDATE ON item_version
BEGIN SELECT RAISE(ABORT, 'version is fixed'); END",
    ],
    [
        "trigger",
        "item_version_no_delete",
        "item_version",
        "CREATE TRIGGER item_version_no_delete BEFORE DELETE ON item_version
BEGIN SELECT RAISE(ABORT, 'version stays'); END",
    ],
];

/// The version of [`SCHEMA`].
const SCHEMA_VERSION: i64 = 1;

/// The columns that [`stored_version`] takes.
const COLUMNS: &str = "item.id, item.kind, item.name, item.created_by, item.place_host,
    item.deleted, version.version_id, version.number, version.created_at, version.key_epoch,
    version.origin, version.sealed";

/// Each record with its current version. A version that is missing or belongs to another record
/// gives NULL in its columns, and [`stored_version`] refuses that.
const CURRENT: &str = "item LEFT JOIN item_version AS version
    ON version.version_id = item.current_version_id AND version.item_id = item.id";

/// The record whose current version has the number that the caller expects. A change of a record
/// starts here, so that it never builds on a version that the caller has not seen.
const EXPECTED: &str = "id = ?1 AND current_version_id =
    (SELECT version_id FROM item_version WHERE item_id = ?1 AND number = ?2)";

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
pub struct NewRecord<'a> {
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
    /// The host of the website of a login, 1 to 253 bytes.
    pub place_host: Option<&'a str>,
    /// When the version is saved, in seconds since 1970 (UTC).
    pub created_at: u64,
    /// Where the value comes from.
    pub origin: Origin,
    /// The generation of the keys that sealed the value.
    pub key_epoch: KeyEpoch,
    /// The sealed value, 41 to 1,048,617 bytes.
    pub sealed: &'a [u8],
}

/// The next version of a record. It has no `Debug`, which would print the name.
pub struct NextVersion<'a> {
    /// The identifier of the record.
    pub item_id: ItemId,
    /// The number of the version that the caller takes for the current one.
    pub expected: VersionNumber,
    /// The identifier of the new version.
    pub version_id: VersionId,
    /// The name of the record from now on, 1 to 256 bytes.
    pub name: &'a str,
    /// When the version is saved, in seconds since 1970 (UTC).
    pub created_at: u64,
    /// Where the value comes from.
    pub origin: Origin,
    /// The generation of the keys that sealed the value.
    pub key_epoch: KeyEpoch,
    /// The sealed value, 41 to 1,048,617 bytes.
    pub sealed: &'a [u8],
}

/// A record with one of its versions. It has no `Debug`, which would print the name.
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
    /// The host of the website of a login.
    pub place_host: Option<String>,
    /// Whether the record is deleted. All its versions are still there.
    pub deleted: bool,
    /// When the version was saved, in seconds since 1970 (UTC).
    pub created_at: u64,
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
            for [.., sql] in SCHEMA {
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
    /// the vault. This build knows one schema, so no value of the file says which one to expect.
    ///
    /// The comparison holds for this moment. A program that has the key and may write the file can
    /// change the schema while the vault is open, and SQLite then reads the new one by itself (#474).
    ///
    /// # Errors
    /// [`StoreError::UnknownFormat`] when the database names another schema version,
    /// [`StoreError::Damaged`] when it is no such database, [`StoreError::Storage`] when a read fails.
    pub(crate) fn open(database: Database) -> Result<Self, StoreError> {
        // The order that ADR 0013 asks for (amendments of 2026-12-28 and 2026-12-30): the limits of the
        // build, then the key and the settings in `Database::open`, then this comparison, and only
        // then any other statement. A name of the schema can belong to a view, and a query would run
        // it. An index of the file on `sqlite_schema` could hide a row, so none is used. One row more
        // than the schema has is enough to refuse it.
        let found = database.read(|db| {
            rows(
                db,
                "SELECT type, name, tbl_name, sql FROM main.sqlite_schema NOT INDEXED
                ORDER BY rowid LIMIT 11",
                &[],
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
        let found = self.database.read(|db| {
            rows(
                db,
                "SELECT vault_id, schema_version, key_epoch FROM vault LIMIT 2",
                &[],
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
    pub fn add(&mut self, version: &NewRecord<'_>) -> Result<(), StoreError> {
        let number = stored_counter(VersionNumber::FIRST.get())?;
        let created_at = stored_counter(version.created_at)?;
        let key_epoch = stored_counter(version.key_epoch.get())?;
        self.database.write(|db| {
            // The record comes first: its link to the version is checked at the commit, the link
            // from the version to the record at once.
            db.execute(
                "INSERT INTO item (id, kind, name, created_by, place_host, deleted,
                    current_version_id)
                VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
                (
                    version.item_id.as_bytes(),
                    version.kind.number(),
                    version.name,
                    version.created_by.number(),
                    version.place_host,
                    version.version_id.as_bytes(),
                ),
            )
            .map_err(|e| failure(&e))?;
            insert_version(
                db,
                params![
                    version.version_id.as_bytes(),
                    version.item_id.as_bytes(),
                    number,
                    created_at,
                    key_epoch,
                    version.origin.number(),
                    version.sealed,
                ],
            )
        })
    }

    /// Save the next version of a record and give back its number. The earlier versions stay, and a
    /// deleted record is there again.
    ///
    /// # Errors
    /// [`StoreError::Conflict`] when the record has another current version or does not exist, else
    /// as [`Store::add`].
    pub fn append(&mut self, version: &NextVersion<'_>) -> Result<VersionNumber, StoreError> {
        let next = version.expected.next().map_err(|_| StoreError::Storage)?;
        let expected = stored_counter(version.expected.get())?;
        let number = stored_counter(next.get())?;
        let created_at = stored_counter(version.created_at)?;
        let key_epoch = stored_counter(version.key_epoch.get())?;
        self.database.write(|db| {
            // The link to the new version is checked at the commit.
            let sql = format!(
                "UPDATE item SET name = ?3, deleted = 0, current_version_id = ?4 WHERE {EXPECTED}"
            );
            let changed = db.execute(
                &sql,
                (
                    version.item_id.as_bytes(),
                    expected,
                    version.name,
                    version.version_id.as_bytes(),
                ),
            );
            one_record(changed)?;
            insert_version(
                db,
                params![
                    version.version_id.as_bytes(),
                    version.item_id.as_bytes(),
                    number,
                    created_at,
                    key_epoch,
                    version.origin.number(),
                    version.sealed,
                ],
            )
        })?;
        Ok(next)
    }

    /// Mark a record as deleted. All its versions stay, and [`Store::append`] brings it back.
    ///
    /// # Errors
    /// [`StoreError::Conflict`] when the record has another current version, is deleted already or
    /// does not exist, [`StoreError::Storage`] when the write fails, [`StoreError::Damaged`] when a
    /// page does.
    pub fn delete(&mut self, item: ItemId, expected: VersionNumber) -> Result<(), StoreError> {
        let expected = stored_counter(expected.get())?;
        let sql = format!("UPDATE item SET deleted = 1 WHERE deleted = 0 AND {EXPECTED}");
        self.database
            .write(|db| one_record(db.execute(&sql, (item.as_bytes(), expected))))
    }

    /// Read a record with its current version, or `None` when no record has the identifier.
    ///
    /// # Errors
    /// [`StoreError::Damaged`] when a field of the row is not valid, [`StoreError::Storage`] when
    /// the read fails.
    pub fn current(&self, item: ItemId) -> Result<Option<StoredVersion>, StoreError> {
        let sql = format!("SELECT {COLUMNS} FROM {CURRENT} WHERE item.id = ?1");
        let found = self
            .database
            .read(|db| rows(db, &sql, params![item.as_bytes()]))?;
        found.into_iter().next().map(stored_version).transpose()
    }

    /// Read a record with one of its versions, or `None` when there is no such version.
    ///
    /// # Errors
    /// As [`Store::current`].
    pub fn version(
        &self,
        item: ItemId,
        number: VersionNumber,
    ) -> Result<Option<StoredVersion>, StoreError> {
        let number = stored_counter(number.get())?;
        let sql = format!(
            "SELECT {COLUMNS} FROM item JOIN item_version AS version ON version.item_id = item.id
            WHERE item.id = ?1 AND version.number = ?2"
        );
        let found = self
            .database
            .read(|db| rows(db, &sql, params![item.as_bytes(), number]))?;
        found.into_iter().next().map(stored_version).transpose()
    }

    /// Read the numbers of up to `limit` versions of a record, each with the time of its save, in
    /// rising order from the first one after `after`, and say whether more follow.
    ///
    /// # Errors
    /// As [`Store::current`].
    pub fn versions(
        &self,
        item: ItemId,
        after: Option<VersionNumber>,
        limit: u32,
    ) -> Result<(Vec<(VersionNumber, u64)>, bool), StoreError> {
        let after = after.map_or(Ok(0), |number| stored_counter(number.get()))?;
        let found = self.database.read(|db| {
            rows(
                db,
                "SELECT number, created_at FROM item_version
                WHERE item_id = ?1 AND number > ?2 ORDER BY number LIMIT ?3",
                params![item.as_bytes(), after, one_more(limit)],
            )
        })?;
        page(found, limit, |[number, created_at]| {
            Ok((version_number(number)?, counter(created_at)?))
        })
    }

    /// Read up to `limit` records, either the deleted ones or the others, in the order of their
    /// identifiers from the first one after `after`, and say whether more follow. The caller keeps
    /// `limit` small: each record brings its sealed value of up to 1 MiB into memory.
    ///
    /// # Errors
    /// As [`Store::current`].
    pub fn list(
        &self,
        after: Option<ItemId>,
        limit: u32,
        deleted: bool,
    ) -> Result<(Vec<StoredVersion>, bool), StoreError> {
        let sql = format!(
            "SELECT {COLUMNS} FROM {CURRENT} WHERE item.id > ?1 AND item.deleted = ?2
            ORDER BY item.id LIMIT ?3"
        );
        // Every identifier comes after the empty one.
        let after: &[u8] = after.as_ref().map_or(&[], |item| item.as_bytes());
        let found = self
            .database
            .read(|db| rows(db, &sql, params![after, deleted, one_more(limit)]))?;
        page(found, limit, stored_version)
    }

    /// Move what a killed process left in the write-ahead log into the file. Only for a vault that
    /// is accepted as a whole, since a refused one stays as it is.
    pub(crate) fn empty_log(&self) {
        self.database.empty_log();
    }

    /// Close the database and move its write-ahead log into the file. A store that is dropped instead
    /// leaves both as they are, and the next open finds the same records.
    ///
    /// # Errors
    /// [`StoreError::Storage`] when the system refuses the last write.
    pub fn close(self) -> Result<(), StoreError> {
        self.database.close()
    }
}

/// The rows of `sqlite_schema` in a vault: the four values that ADR 0013 names. The number of the root
/// page is left out on purpose. A wrong number only makes a table read other pages of this file, and
/// whoever can change it could write any content into the right ones. Each row that is read is checked
/// for that reason.
fn expected_schema() -> [[Value; 4]; 10] {
    SCHEMA.map(|row| row.map(|text| Value::Text(text.to_owned())))
}

/// Why a database with other objects is refused: its first text names another schema version, or it
/// is damaged. Nothing else of such a file is read.
fn refusal(found: &[[Value; 4]]) -> StoreError {
    let version = |sql: &str| {
        let (start, _) = SCHEMA[0][3].split_once("schema_version = ")?;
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
/// [`Database::read`]. A text that is not UTF-8 becomes a floating-point number, which no field
/// accepts.
///
/// # Errors
/// The error of `rusqlite` when the query fails.
fn rows<const N: usize>(
    db: &Connection,
    sql: &str,
    params: &[&dyn ToSql],
) -> rusqlite::Result<Vec<[Value; N]>> {
    let mut statement = db.prepare(sql)?;
    let mut rows = statement.query(params)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        found.push(std::array::from_fn(|column| {
            row.get(column).unwrap_or(Value::Real(0.0))
        }));
    }
    Ok(found)
}

/// Save the row of a version.
///
/// # Errors
/// [`StoreError::Storage`] when its identifier or its number exists already, a field breaks a rule
/// of the table or the write fails, [`StoreError::Damaged`] when a page does.
fn insert_version(db: &Connection, row: &[&dyn ToSql]) -> Result<(), StoreError> {
    db.execute(
        "INSERT INTO item_version
            (version_id, item_id, number, created_at, key_epoch, origin, sealed)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        row,
    )
    .map_err(|e| failure(&e))?;
    Ok(())
}

/// Take the result of an update that has to change one record.
///
/// # Errors
/// [`StoreError::Conflict`] when it changed none, else the error of the update.
fn one_record(changed: rusqlite::Result<usize>) -> Result<(), StoreError> {
    match changed.map_err(|e| failure(&e))? {
        1 => Ok(()),
        _ => Err(StoreError::Conflict),
    }
}

/// The row limit that shows whether more rows follow than the caller asked for.
fn one_more(limit: u32) -> i64 {
    i64::from(limit).saturating_add(1)
}

/// Check the rows of a query with the limit of [`one_more`], and say whether more follow.
///
/// # Errors
/// The first error of `check`.
fn page<const N: usize, T>(
    found: Vec<[Value; N]>,
    limit: u32,
    check: impl Fn([Value; N]) -> Result<T, StoreError>,
) -> Result<(Vec<T>, bool), StoreError> {
    let limit = usize::try_from(limit).map_err(|_| StoreError::Storage)?;
    let more = found.len() > limit;
    let checked = found.into_iter().take(limit).map(check);
    Ok((checked.collect::<Result<_, _>>()?, more))
}

/// Check one row of [`COLUMNS`].
///
/// # Errors
/// [`StoreError::Damaged`] when a field is not valid.
fn stored_version(row: [Value; 12]) -> Result<StoredVersion, StoreError> {
    let [
        item_id,
        kind,
        name,
        created_by,
        place_host,
        deleted,
        version_id,
        number,
        created_at,
        key_epoch,
        origin,
        sealed,
    ] = row;
    let kind = u8::try_from(integer(kind)?).map_err(|_| StoreError::Damaged)?;
    let kind = RecordKind::from_number(kind).map_err(|_| StoreError::Damaged)?;
    let (Value::Text(name), Value::Blob(sealed)) = (name, sealed) else {
        return Err(StoreError::Damaged);
    };
    if !(1..=256).contains(&name.len()) || !(41..=1_048_617).contains(&sealed.len()) {
        return Err(StoreError::Damaged);
    }
    let place_host = match place_host {
        Value::Null => None,
        Value::Text(host) if kind == RecordKind::Login && (1..=253).contains(&host.len()) => {
            Some(host)
        }
        _ => return Err(StoreError::Damaged),
    };
    let deleted = match integer(deleted)? {
        0 => false,
        1 => true,
        _ => return Err(StoreError::Damaged),
    };
    Ok(StoredVersion {
        item_id: ItemId::from_bytes(id(item_id)?).map_err(|_| StoreError::Damaged)?,
        version_id: VersionId::from_bytes(id(version_id)?).map_err(|_| StoreError::Damaged)?,
        kind,
        name,
        place_host,
        deleted,
        number: version_number(number)?,
        created_at: counter(created_at)?,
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

/// Take the stored number of a version.
///
/// # Errors
/// [`StoreError::Damaged`] for zero, a negative number or a value of another type.
fn version_number(value: Value) -> Result<VersionNumber, StoreError> {
    VersionNumber::new(counter(value)?).map_err(|_| StoreError::Damaged)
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
pub(crate) mod tests;
