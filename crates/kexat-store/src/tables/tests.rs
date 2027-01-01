//! Every value here is made up: no key and no identifier belongs to anything real.

use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use kexat_sys::SecretBuf;
use rusqlite::config::DbConfig;

use super::*;
use crate::database::tests::alone;

mod damaged;

/// A new temporary folder with the file of one database. It is removed at the end of the test.
struct Place(PathBuf);

impl Place {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = fs::canonicalize(env::temp_dir())
            .unwrap()
            .join(format!("kexat-tables-{}-{count}", process::id()));
        fs::create_dir(&folder).unwrap();
        Self(folder)
    }

    fn create(&self) -> Store {
        self.create_with(vault_row())
    }

    fn create_with(&self, vault: VaultRow) -> Store {
        let database = Database::create(&self.0.join("test.db"), &key()).unwrap();
        Store::create(database, vault).unwrap()
    }

    fn open(&self) -> Result<Store, StoreError> {
        Store::open(Database::open(&self.0.join("test.db"), &key()).unwrap())
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The made-up key of every test database.
fn key() -> SecretBuf {
    let mut key = SecretBuf::new(32).unwrap();
    key.expose_mut().fill(0x5a);
    key
}

fn vault_row() -> VaultRow {
    VaultRow {
        vault_id: VaultId::from_bytes([0xaa; 16]).unwrap(),
        key_epoch: KeyEpoch::new(7).unwrap(),
    }
}

/// Run SQL in one write. The error is the message of SQLite, or empty when the commit failed.
fn run(store: &mut Store, sql: &str) -> Result<(), String> {
    let mut message = String::new();
    let result = store.database.write(|db| {
        db.execute_batch(sql).map_err(|e| {
            message = e.to_string();
            failure(&e)
        })
    });
    result.map_err(|_| message)
}

/// Saves another number of the key generation without the step that empties the log, as when the
/// process is killed between the two.
pub(crate) fn save_in_log(store: &Store, key_epoch: u64) {
    set(
        store,
        &format!("BEGIN; UPDATE vault SET key_epoch = {key_epoch}; COMMIT"),
    );
}

/// Run SQL outside [`Database::write`], where every `PRAGMA` takes effect.
fn set(store: &Store, sql: &str) {
    store.database.read(|db| db.execute_batch(sql)).unwrap();
}

/// Let direct SQL save a row that breaks the rules of the table.
fn allow_wrong_rows(store: &Store) {
    set(store, "PRAGMA ignore_check_constraints = ON");
}

/// An SQL value of `length` bytes `n`.
fn blob(n: u8, length: usize) -> String {
    format!("x'{}'", format!("{n:02x}").repeat(length))
}

#[test]
fn the_row_about_the_vault_is_the_same_after_a_new_open() {
    let largest = KeyEpoch::new(i64::MAX.unsigned_abs()).unwrap();
    for key_epoch in [KeyEpoch::FIRST, vault_row().key_epoch, largest] {
        let vault = VaultRow {
            key_epoch,
            ..vault_row()
        };
        let place = Place::new();
        let store = place.create_with(vault);
        assert_eq!(store.vault(), Ok(vault));
        store.close().unwrap();
        assert_eq!(place.open().unwrap().vault(), Ok(vault));
    }
}

/// The schema of another build, or one that nobody knows, whose log holds changes, as after a kill.
#[test]
fn a_refused_schema_leaves_the_file_and_the_log_as_they_are() {
    for (change, reason) in [
        (
            "UPDATE sqlite_schema
            SET sql = replace(sql, 'schema_version = 1', 'schema_version = 2')
            WHERE name = 'vault'",
            StoreError::UnknownFormat,
        ),
        ("CREATE TABLE another (value)", StoreError::Damaged),
    ] {
        let place = Place::new();
        place.create().close().unwrap();
        let database = open_loose(&place);
        database.read(|db| db.execute_batch(change)).unwrap();
        drop(database);
        let files = ["test.db", "test.db-wal"].map(|name| place.0.join(name));
        let before = files.each_ref().map(|file| fs::read(file).unwrap());
        assert!(before.iter().all(|content| !content.is_empty()));
        assert_eq!(place.open().err(), Some(reason));
        assert!(before == files.map(|file| fs::read(file).unwrap()));
    }
}

#[test]
fn a_failed_commit_is_an_error_and_leaves_the_old_state() {
    let place = Place::new();
    let mut store = place.create();
    // The link to a row that is not there is checked at the commit.
    let broken_link = "UPDATE vault SET key_epoch = 8;
        CREATE TABLE made_up (
            link INTEGER REFERENCES vault (only_row) DEFERRABLE INITIALLY DEFERRED
        );
        INSERT INTO made_up VALUES (2)";
    // An empty message: the statements themselves passed.
    assert_eq!(run(&mut store, broken_link), Err(String::new()));
    drop(store);
    assert_eq!(place.open().unwrap().vault(), Ok(vault_row()));
}

#[test]
fn a_write_without_room_is_an_error_and_leaves_the_old_state() {
    let place = Place::new();
    let mut store = place.create();
    // SQLite raises the limit to the pages that the file has.
    set(&store, "PRAGMA max_page_count = 1");
    let large = "UPDATE vault SET key_epoch = 8;
        CREATE TABLE made_up AS SELECT randomblob(100000) AS value";
    assert_eq!(
        run(&mut store, large),
        Err("database or disk is full".to_owned())
    );
    drop(store);
    let mut store = place.open().unwrap();
    assert_eq!(store.vault(), Ok(vault_row()));
    assert_eq!(run(&mut store, large), Ok(()));
}

#[test]
fn there_is_one_row_about_the_vault() {
    let place = Place::new();
    let mut store = place.create();
    let id = blob(1, 16);
    for (sql, reason) in [
        (
            format!("INSERT INTO vault VALUES (2, {id}, 1, 1)"),
            "CHECK constraint failed: only_row = 1",
        ),
        (
            format!("INSERT INTO vault VALUES (1, {id}, 1, 1)"),
            "UNIQUE constraint failed: vault.only_row",
        ),
        (
            format!("UPDATE vault SET vault_id = {}", blob(1, 15)),
            "CHECK constraint failed: length(vault_id) = 16",
        ),
        (
            format!("UPDATE vault SET vault_id = {}", blob(1, 17)),
            "CHECK constraint failed: length(vault_id) = 16",
        ),
        (
            "UPDATE vault SET vault_id = 'made-up text 16b'".to_owned(),
            "cannot store TEXT value in BLOB column vault.vault_id",
        ),
        (
            "UPDATE vault SET schema_version = 2".to_owned(),
            "CHECK constraint failed: schema_version = 1",
        ),
        (
            "UPDATE vault SET key_epoch = 0".to_owned(),
            "CHECK constraint failed: key_epoch >= 1",
        ),
        (
            "UPDATE vault SET key_epoch = -1".to_owned(),
            "CHECK constraint failed: key_epoch >= 1",
        ),
        (
            "UPDATE vault SET key_epoch = 'one'".to_owned(),
            "cannot store TEXT value in INTEGER column vault.key_epoch",
        ),
        (
            "UPDATE vault SET key_epoch = NULL".to_owned(),
            "NOT NULL constraint failed: vault.key_epoch",
        ),
    ] {
        assert_eq!(run(&mut store, &sql), Err(reason.to_owned()));
    }
    assert_eq!(store.vault(), Ok(vault_row()));
}

#[test]
fn a_wrong_row_about_the_vault_is_damage() {
    let id = blob(1, 16);
    for sql in [
        "DELETE FROM vault".to_owned(),
        format!("INSERT INTO vault VALUES (2, {id}, 1, 1)"),
        format!("UPDATE vault SET vault_id = {}", blob(0, 16)),
        format!("UPDATE vault SET vault_id = {}", blob(1, 15)),
        format!("UPDATE vault SET vault_id = {}", blob(1, 17)),
        "UPDATE vault SET schema_version = 2".to_owned(),
        "UPDATE vault SET key_epoch = 0".to_owned(),
        "UPDATE vault SET key_epoch = -1".to_owned(),
    ] {
        let place = Place::new();
        let mut store = place.create();
        allow_wrong_rows(&store);
        assert_eq!(run(&mut store, &sql), Ok(()), "{sql}");
        assert_eq!(store.vault(), Err(StoreError::Damaged), "{sql}");
        store.close().unwrap();
        assert_eq!(place.open().err(), Some(StoreError::Damaged), "{sql}");
    }
}

/// The build takes 16 columns at most, and 12 is what Kexat needs (ADR 0013, the amendment on the two
/// limits). A wider table or query needs a new decision there before it comes near the limit.
#[test]
fn a_new_database_holds_exactly_the_objects_of_the_schema() {
    let place = Place::new();
    let store = place.create();
    let all = "SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY rowid";
    let found: Vec<[Value; 4]> = store.database.read(|db| rows(db, all)).unwrap();
    assert_eq!(found, expected_schema());
    for table in ["SELECT * FROM vault", "SELECT * FROM login"] {
        let columns = store
            .database
            .read(|db| Ok(db.prepare(table)?.column_count()));
        assert!(columns.unwrap() <= 12, "{table}");
    }
}

/// Open the file so that SQL can write rows and a schema that Kexat never writes.
fn open_loose(place: &Place) -> Database {
    let database = Database::open(&place.0.join("test.db"), &key()).unwrap();
    database
        .read(|db| {
            db.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, false)?;
            db.execute_batch(
                "PRAGMA ignore_check_constraints = ON;
                PRAGMA writable_schema = ON",
            )
        })
        .unwrap();
    database
}

#[test]
fn another_schema_is_damage() {
    for sql in [
        "CREATE TABLE extra (made_up INTEGER)",
        "CREATE TABLE extra (made_up INTEGER, computed AS (made_up + 1))",
        "CREATE TABLE extra (made_up INTEGER CHECK (abs(made_up) > 1))",
        "CREATE VIEW extra AS SELECT key_epoch FROM vault",
        "CREATE INDEX extra ON vault (key_epoch)",
        "CREATE INDEX extra ON vault (abs(key_epoch))",
        "CREATE TRIGGER extra AFTER UPDATE ON vault BEGIN DELETE FROM vault; END",
        "ALTER TABLE vault ADD COLUMN extra INTEGER",
        "DROP TABLE vault",
        "DROP TABLE vault; CREATE TABLE vault (schema_version); INSERT INTO vault VALUES (2)",
        "CREATE VIEW extra AS SELECT sealed FROM login",
        "CREATE INDEX extra ON login (version_id)",
        "CREATE TRIGGER extra AFTER INSERT ON login BEGIN DELETE FROM login; END",
        "ALTER TABLE login ADD COLUMN extra INTEGER",
        "DROP TABLE login",
        "DROP TABLE login; CREATE TABLE login (item_id, version_id, sealed)",
        "ALTER TABLE login RENAME TO other",
    ] {
        let place = Place::new();
        let mut store = place.create();
        assert_eq!(run(&mut store, sql), Ok(()), "{sql}");
        store.close().unwrap();
        assert_eq!(place.open().err(), Some(StoreError::Damaged), "{sql}");
    }
}

/// The table that Kexat queries is a view here whose row cannot be computed. A statement before the
/// comparison of the schema would end with the error of that view.
#[test]
fn nothing_is_queried_before_the_comparison_of_the_schema() {
    let database = open_changed(
        "DROP TABLE vault;
        CREATE VIEW vault AS SELECT abs(-9223372036854775807 - 1) AS schema_version",
    )
    .unwrap();
    let failed = database.read(|db| rows::<1>(db, "SELECT * FROM vault"));
    assert_eq!(failed.err(), Some(StoreError::Storage));
    assert_eq!(Store::open(database).err(), Some(StoreError::Damaged));
}

/// SQLite itself refuses a row whose type, name or table differs from its text, except in the case of
/// the letters. So only the case differs here, and the refusal comes from the comparison.
#[test]
fn each_column_of_the_schema_is_compared() {
    for change in [
        "type = 'TABLE'",
        "name = 'VAULT'",
        "tbl_name = 'VAULT'",
        "sql = replace(sql, 'CREATE', 'create')",
        // A text that is not UTF-8.
        "sql = replace(sql, 'TABLE', 'TABLE /*' || CAST(x'ff' AS TEXT) || '*/')",
    ] {
        for table in ["vault", "login"] {
            let change = change.replace("VAULT", &table.to_uppercase());
            let sql = format!("UPDATE sqlite_schema SET {change} WHERE name = '{table}'");
            let refused = Store::open(open_changed(&sql).unwrap()).err();
            assert_eq!(refused, Some(StoreError::Damaged), "{table}, {change}");
        }
    }
}

/// The file brings an index on `sqlite_schema` with exactly the expected rows. A plain read of the
/// four columns uses it and shows no sign of the view (ADR 0013, amendment of 2026-12-30, point 5).
#[test]
fn an_index_of_the_file_cannot_hide_an_object() {
    let columns = "type, name, tbl_name, sql";
    let database = open_changed(&format!(
        "CREATE TABLE donor ({columns});
        INSERT INTO donor SELECT {columns} FROM sqlite_schema WHERE name <> 'donor';
        CREATE VIEW hidden AS SELECT 1;
        CREATE INDEX hide ON donor ({columns});
        UPDATE sqlite_schema SET tbl_name = 'sqlite_master',
            sql = 'CREATE INDEX hide ON sqlite_master ({columns})'
        WHERE name = 'hide'"
    ))
    .unwrap();
    let plain = format!("SELECT {columns} FROM main.sqlite_schema");
    let shown: Vec<[Value; 4]> = database.read(|db| rows(db, &plain)).unwrap();
    // The index has the rows in the order of their names.
    let mut expected = expected_schema();
    expected.reverse();
    assert_eq!(shown, expected);
    assert_eq!(Store::open(database).err(), Some(StoreError::Damaged));
}

/// Change the schema of a new vault by SQL that Kexat never runs, and open the file.
fn open_changed(sql: &str) -> Result<Database, StoreError> {
    let place = Place::new();
    place.create().close().unwrap();
    let database = open_loose(&place);
    database.read(|db| db.execute_batch(sql)).unwrap();
    database.close().unwrap();
    Database::open(&place.0.join("test.db"), &key())
}

#[test]
fn a_database_of_another_format_is_told_apart_from_damage() {
    for (version, reason) in [
        ("2", StoreError::UnknownFormat),
        ("11", StoreError::UnknownFormat),
        ("''2''", StoreError::Damaged),
        ("1 + 1", StoreError::Damaged),
        // The number of this build with another text.
        ("01", StoreError::Damaged),
    ] {
        let database = open_changed(&format!(
            "UPDATE sqlite_schema
            SET sql = replace(sql, 'schema_version = 1', 'schema_version = {version}')
            WHERE name = 'vault'"
        ));
        assert_eq!(
            Store::open(database.unwrap()).err(),
            Some(reason),
            "{version}"
        );
    }
}

/// A table of statistics whose columns are each computed from the one before, and the last one is
/// read by SQLite while it loads the schema. `nest` wraps an expression once more.
fn chain(columns: usize, depth: usize, nest: &dyn Fn(String) -> String) -> String {
    let computed = |from: usize| (1..depth).fold(format!("c{from}"), |inner, _| nest(inner));
    // Four columns are no link: `tbl`, `idx`, `c0` and `stat`.
    let last = columns.checked_sub(4).unwrap();
    let links: String = (0..last)
        .zip(1..)
        .map(|(from, n)| format!(", c{n} AS ({})", computed(from)))
        .collect();
    format!(
        "CREATE TABLE other (field);
        UPDATE sqlite_schema SET name = 'sqlite_stat1', tbl_name = 'sqlite_stat1',
            sql = 'CREATE TABLE sqlite_stat1 (tbl, idx, c0{links}, stat AS ({}))'
        WHERE name = 'other'",
        computed(last)
    )
}

/// SQLite reads the statistics before anything can compare the schema (ADR 0013, amendment of
/// 2026-12-30). The build caps the columns of a table and the depth of an expression, so that a
/// chain of computed columns cannot use up the stack.
#[test]
fn a_long_chain_of_computed_columns_is_refused() {
    alone(
        "tables::tests::a_long_chain_of_computed_columns_is_refused",
        || {
            let call: fn(String) -> String = |inner| format!("abs({inner})");
            let between: fn(String) -> String = |inner| format!("({inner} BETWEEN 0 AND 1)");
            for nest in [call, between] {
                for (columns, depth) in [(20, 300), (400, 100), (17, 2), (5, 17)] {
                    let refused = open_changed(&chain(columns, depth, &nest)).err();
                    assert_eq!(refused, Some(StoreError::Damaged), "{columns} {depth}");
                }
                // The longest chain that SQLite takes. It is loaded, and then the schema is
                // another one.
                let database = open_changed(&chain(16, 16, &nest)).unwrap();
                assert_eq!(Store::open(database).err(), Some(StoreError::Damaged));
            }
        },
    );
}

#[test]
fn a_vault_is_created_once_and_with_a_number_that_sqlite_holds() {
    let place = Place::new();
    let store = place.create();
    let again = Store::create(store.database, vault_row());
    assert_eq!(again.err(), Some(StoreError::Storage));
    assert_eq!(place.open().unwrap().vault(), Ok(vault_row()));

    let place = Place::new();
    let database = Database::create(&place.0.join("test.db"), &key()).unwrap();
    let vault = VaultRow {
        key_epoch: KeyEpoch::new(u64::MAX).unwrap(),
        ..vault_row()
    };
    assert_eq!(
        Store::create(database, vault).err(),
        Some(StoreError::Storage)
    );
}
