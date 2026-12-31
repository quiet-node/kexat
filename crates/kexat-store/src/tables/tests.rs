//! Every value here is made up: no key, name or sealed value belongs to anything real.

use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use kexat_sys::SecretBuf;

use super::*;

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
        let database = Database::create(&self.0.join("test.db"), &key()).unwrap();
        Store::create(database, vault_row()).unwrap()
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

fn item(n: u8) -> ItemId {
    ItemId::from_bytes([n; 16]).unwrap()
}

/// A valid new record whose two identifiers are made of the byte `n`.
fn record(n: u8) -> NewVersion<'static> {
    NewVersion {
        item_id: item(n),
        version_id: VersionId::from_bytes([n; 16]).unwrap(),
        kind: RecordKind::ApiKey,
        name: "made-up name",
        created_by: CreatedBy::Agent,
        origin: Origin::AgentTyped,
        key_epoch: KeyEpoch::FIRST,
        sealed: &[0x11; 41],
    }
}

fn assert_stored(store: &Store, new: &NewVersion<'_>) {
    let stored = store.current(new.item_id).unwrap().unwrap();
    assert_eq!(stored.item_id, new.item_id);
    assert_eq!(stored.version_id, new.version_id);
    assert_eq!(stored.kind, new.kind);
    assert_eq!(stored.name, new.name);
    assert_eq!(stored.number, VersionNumber::FIRST);
    assert_eq!(stored.key_epoch, new.key_epoch);
    assert_eq!(stored.created_by, new.created_by);
    assert_eq!(stored.origin, new.origin);
    assert!(stored.sealed == new.sealed);
}

/// The first bytes of the identifiers that `list` gives, and whether more follow.
fn listed(store: &Store, after: Option<ItemId>, limit: u32) -> (Vec<u8>, bool) {
    let (records, more) = store.list(after, limit).unwrap();
    let ids = records.iter().map(|record| record.item_id.as_bytes()[0]);
    (ids.collect(), more)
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

/// Run a `PRAGMA` outside a transaction, where all of them take effect.
fn set(store: &Store, pragma: &str) {
    store.database.read(|db| db.execute_batch(pragma)).unwrap();
}

/// Let direct SQL save rows that break the rules of the tables.
fn allow_wrong_rows(store: &Store) {
    set(
        store,
        "PRAGMA ignore_check_constraints = ON; PRAGMA foreign_keys = OFF",
    );
}

/// An SQL value of `length` bytes `n`.
fn blob(n: u8, length: usize) -> String {
    format!("x'{}'", format!("{n:02x}").repeat(length))
}

/// SQL that saves a record whose identifiers are made of the byte `n`, with one field replaced.
fn insert(n: u8, field: &str, value: &str) -> String {
    let pick = |name: &str, usual: &str| if name == field { value } else { usual }.to_owned();
    let id = pick("id", &blob(n, 16));
    let version_id = pick("version_id", &blob(n, 16));
    let kind = pick("kind", "1");
    let name = pick("name", "'made-up name'");
    let created_by = pick("created_by", "2");
    let number = pick("number", "1");
    let key_epoch = pick("key_epoch", "1");
    let origin = pick("origin", "2");
    let sealed = pick("sealed", &blob(0x11, 41));
    format!(
        "INSERT INTO item VALUES ({id}, {kind}, {name}, {created_by}, {version_id});
        INSERT INTO item_version
        VALUES ({version_id}, {id}, {number}, {key_epoch}, {origin}, {sealed})"
    )
}

#[test]
fn a_saved_record_is_the_same_after_a_new_open() {
    let place = Place::new();
    let mut store = place.create();
    let longest_name = "n".repeat(256);
    let longest_value = vec![0x22; 1_048_617];
    let mut records = [record(1), record(2), record(3), record(4)];
    records[0].kind = RecordKind::Login;
    records[0].created_by = CreatedBy::Owner;
    records[0].origin = Origin::Owner;
    records[1].name = &longest_name;
    records[1].sealed = &longest_value;
    records[2].created_by = CreatedBy::Import;
    records[2].origin = Origin::Import;
    records[3].origin = Origin::VaultGenerated;
    records[3].key_epoch = KeyEpoch::new(i64::MAX.unsigned_abs()).unwrap();
    for new in &records {
        store.add(new).unwrap();
        assert_stored(&store, new);
    }
    store.close().unwrap();

    let store = place.open().unwrap();
    assert_eq!(store.vault(), Ok(vault_row()));
    for new in &records {
        assert_stored(&store, new);
    }
    assert!(store.current(item(5)).unwrap().is_none());
}

#[test]
fn the_stored_numbers_are_those_of_the_record() {
    let created_by = [CreatedBy::Owner, CreatedBy::Agent, CreatedBy::Import];
    for (value, number) in created_by.into_iter().zip(1..) {
        assert_eq!(value.number(), number);
        assert_eq!(CreatedBy::from_number(number), Ok(value));
    }
    let origins = [
        Origin::Owner,
        Origin::AgentTyped,
        Origin::VaultGenerated,
        Origin::Import,
    ];
    for (value, number) in origins.into_iter().zip(1..) {
        assert_eq!(value.number(), number);
        assert_eq!(Origin::from_number(number), Ok(value));
    }
    for number in [i64::MIN, -1, 0, 4, 5, i64::MAX] {
        assert_eq!(CreatedBy::from_number(number), Err(StoreError::Damaged));
    }
    for number in [i64::MIN, -1, 0, 5, 6, i64::MAX] {
        assert_eq!(Origin::from_number(number), Err(StoreError::Damaged));
    }
}

#[test]
fn a_list_comes_in_pages_in_the_order_of_the_identifiers() {
    let place = Place::new();
    let mut store = place.create();
    assert_eq!(listed(&store, None, 2), (vec![], false));
    for n in [0xff, 3, 1, 0x80, 2] {
        store.add(&record(n)).unwrap();
    }
    assert_eq!(listed(&store, None, 2), (vec![1, 2], true));
    assert_eq!(listed(&store, Some(item(2)), 2), (vec![3, 0x80], true));
    assert_eq!(listed(&store, Some(item(0x80)), 2), (vec![0xff], false));
    assert_eq!(listed(&store, Some(item(0xff)), 2), (vec![], false));
    assert_eq!(listed(&store, Some(item(4)), 1), (vec![0x80], true));
    assert_eq!(listed(&store, None, 5), (vec![1, 2, 3, 0x80, 0xff], false));
    assert_eq!(listed(&store, None, 0), (vec![], true));
    assert_eq!(listed(&store, None, u32::MAX).0.len(), 5);
}

#[test]
fn a_refused_record_leaves_nothing() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    let long_name = "n".repeat(257);
    let long_value = vec![0x22; 1_048_618];
    let refused = [
        NewVersion {
            version_id: record(1).version_id,
            ..record(2)
        },
        NewVersion {
            item_id: item(1),
            ..record(2)
        },
        NewVersion {
            name: "",
            ..record(2)
        },
        NewVersion {
            name: &long_name,
            ..record(2)
        },
        NewVersion {
            sealed: &[0x22; 40],
            ..record(2)
        },
        NewVersion {
            sealed: &long_value,
            ..record(2)
        },
        NewVersion {
            key_epoch: KeyEpoch::new(i64::MAX.unsigned_abs().wrapping_add(1)).unwrap(),
            ..record(2)
        },
    ];
    for new in &refused {
        assert_eq!(store.add(new), Err(StoreError::Storage));
    }
    store.close().unwrap();

    let mut store = place.open().unwrap();
    assert_eq!(listed(&store, None, 9), (vec![1], false));
    assert_stored(&store, &record(1));
    store.add(&record(2)).unwrap();
}

#[test]
fn a_failed_commit_is_an_error_and_leaves_the_old_state() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    let id = blob(2, 16);
    let without_version = format!("INSERT INTO item VALUES ({id}, 1, 'made-up name', 2, {id})");
    // An empty message: the statement itself passed.
    assert_eq!(run(&mut store, &without_version), Err(String::new()));
    drop(store);
    let store = place.open().unwrap();
    assert_eq!(listed(&store, None, 9), (vec![1], false));
    assert_stored(&store, &record(1));
}

#[test]
fn a_write_without_room_is_an_error_and_leaves_the_old_state() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    // SQLite raises the limit to the pages that the file has.
    set(&store, "PRAGMA max_page_count = 1");
    let value = vec![0x22; 1_048_617];
    let large = NewVersion {
        sealed: &value,
        ..record(2)
    };
    assert_eq!(store.add(&large), Err(StoreError::Storage));
    drop(store);
    let mut store = place.open().unwrap();
    assert_eq!(listed(&store, None, 9), (vec![1], false));
    assert_stored(&store, &record(1));
    store.add(&large).unwrap();
}

#[test]
fn the_tables_accept_the_last_valid_values() {
    let place = Place::new();
    let mut store = place.create();
    let accepted = [
        ("kind", "1".to_owned()),
        ("kind", "3".to_owned()),
        ("name", "'n'".to_owned()),
        ("name", format!("'{}'", "\u{e9}".repeat(128))),
        ("created_by", "1".to_owned()),
        ("created_by", "3".to_owned()),
        ("number", "1".to_owned()),
        ("key_epoch", "1".to_owned()),
        ("origin", "1".to_owned()),
        ("origin", "4".to_owned()),
        ("sealed", blob(0x11, 41)),
        ("sealed", "zeroblob(1048617)".to_owned()),
    ];
    for ((field, value), n) in accepted.iter().zip(1..) {
        assert_eq!(run(&mut store, &insert(n, field, value)), Ok(()), "{field}");
        assert!(store.current(item(n)).unwrap().is_some(), "{field}");
    }
}

#[test]
fn the_tables_refuse_every_value_outside_its_rule() {
    let place = Place::new();
    let mut store = place.create();
    let name_rule = "CHECK constraint failed: length(CAST(name AS BLOB)) BETWEEN 1 AND 256";
    let sealed_rule = "CHECK constraint failed: length(sealed) BETWEEN 41 AND 1048617";
    let refused = [
        (
            "id",
            blob(1, 15),
            "CHECK constraint failed: length(id) = 16",
        ),
        (
            "id",
            blob(1, 17),
            "CHECK constraint failed: length(id) = 16",
        ),
        (
            "version_id",
            blob(1, 15),
            "CHECK constraint failed: length(current_version_id) = 16",
        ),
        (
            "version_id",
            blob(1, 17),
            "CHECK constraint failed: length(current_version_id) = 16",
        ),
        (
            "kind",
            "0".to_owned(),
            "CHECK constraint failed: kind IN (1, 3)",
        ),
        (
            "kind",
            "2".to_owned(),
            "CHECK constraint failed: kind IN (1, 3)",
        ),
        (
            "kind",
            "4".to_owned(),
            "CHECK constraint failed: kind IN (1, 3)",
        ),
        (
            "kind",
            "'one'".to_owned(),
            "cannot store TEXT value in INTEGER column item.kind",
        ),
        (
            "kind",
            "NULL".to_owned(),
            "NOT NULL constraint failed: item.kind",
        ),
        ("name", "''".to_owned(), name_rule),
        ("name", format!("'{}'", "n".repeat(257)), name_rule),
        // 129 characters of two bytes each.
        ("name", format!("'{}'", "\u{e9}".repeat(129)), name_rule),
        (
            "created_by",
            "0".to_owned(),
            "CHECK constraint failed: created_by IN (1, 2, 3)",
        ),
        (
            "created_by",
            "4".to_owned(),
            "CHECK constraint failed: created_by IN (1, 2, 3)",
        ),
        (
            "number",
            "0".to_owned(),
            "CHECK constraint failed: number >= 1",
        ),
        (
            "number",
            "-1".to_owned(),
            "CHECK constraint failed: number >= 1",
        ),
        (
            "key_epoch",
            "0".to_owned(),
            "CHECK constraint failed: key_epoch >= 1",
        ),
        (
            "origin",
            "0".to_owned(),
            "CHECK constraint failed: origin IN (1, 2, 3, 4)",
        ),
        (
            "origin",
            "5".to_owned(),
            "CHECK constraint failed: origin IN (1, 2, 3, 4)",
        ),
        ("sealed", blob(0x11, 40), sealed_rule),
        ("sealed", "zeroblob(1048618)".to_owned(), sealed_rule),
    ];
    for (field, value, reason) in &refused {
        assert_eq!(
            run(&mut store, &insert(1, field, value)),
            Err((*reason).to_owned()),
            "{field}"
        );
    }
    // The table of the versions checks the lengths of its identifiers itself.
    for (version_id, item_id, reason) in [
        (blob(1, 15), blob(1, 16), "length(version_id) = 16"),
        (blob(1, 17), blob(1, 16), "length(version_id) = 16"),
        (blob(1, 16), blob(1, 15), "length(item_id) = 16"),
        (blob(1, 16), blob(1, 17), "length(item_id) = 16"),
    ] {
        let sealed = blob(0x11, 41);
        let sql =
            format!("INSERT INTO item_version VALUES ({version_id}, {item_id}, 1, 1, 1, {sealed})");
        assert_eq!(
            run(&mut store, &sql),
            Err(format!("CHECK constraint failed: {reason}"))
        );
    }
    assert_eq!(listed(&store, None, 9), (vec![], false));
}

#[test]
fn a_version_needs_its_record() {
    let place = Place::new();
    let mut store = place.create();
    let (id, sealed) = (blob(1, 16), blob(0x11, 41));
    let sql = format!("INSERT INTO item_version VALUES ({id}, {id}, 1, 1, 1, {sealed})");
    assert_eq!(
        run(&mut store, &sql),
        Err("FOREIGN KEY constraint failed".to_owned())
    );
}

#[test]
fn a_stored_row_cannot_be_replaced_changed_or_deleted() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    let (one, two, sealed) = (blob(1, 16), blob(2, 16), blob(0x22, 41));
    let version = |start: &str, version_id: &str, number: u8, end: &str| {
        format!(
            "{start} INTO item_version
            VALUES ({version_id}, {one}, {number}, 1, 1, {sealed}) {end}"
        )
    };
    let refused = [
        (
            format!("INSERT INTO item VALUES ({one}, 3, 'other', 1, {one})"),
            "item exists",
        ),
        (
            format!("INSERT OR REPLACE INTO item VALUES ({one}, 3, 'other', 1, {one})"),
            "item exists",
        ),
        (
            format!("INSERT OR IGNORE INTO item VALUES ({one}, 3, 'other', 1, {one})"),
            "item exists",
        ),
        (format!("UPDATE item SET id = {two}"), "item is fixed"),
        ("UPDATE item SET kind = 3".to_owned(), "item is fixed"),
        (
            "UPDATE OR REPLACE item SET kind = 3".to_owned(),
            "item is fixed",
        ),
        ("DELETE FROM item".to_owned(), "item stays"),
        (version("INSERT", &one, 2, ""), "version exists"),
        (version("INSERT", &two, 1, ""), "version exists"),
        (version("INSERT OR REPLACE", &one, 2, ""), "version exists"),
        (version("INSERT OR REPLACE", &two, 1, ""), "version exists"),
        (
            version(
                "INSERT",
                &one,
                2,
                "ON CONFLICT (version_id) DO UPDATE SET sealed = excluded.sealed",
            ),
            "version exists",
        ),
        (
            format!("UPDATE item_version SET sealed = {sealed}"),
            "version is fixed",
        ),
        (
            "UPDATE OR REPLACE item_version SET number = 2".to_owned(),
            "version is fixed",
        ),
        ("DELETE FROM item_version".to_owned(), "version stays"),
    ];
    for (sql, reason) in &refused {
        assert_eq!(run(&mut store, sql), Err((*reason).to_owned()), "{sql}");
    }
    assert_eq!(listed(&store, None, 9), (vec![1], false));
    assert_stored(&store, &record(1));
    // The same statement with a new identifier and the next number passes.
    assert_eq!(run(&mut store, &version("INSERT", &two, 2, "")), Ok(()));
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
            "UPDATE vault SET schema_version = 2".to_owned(),
            "CHECK constraint failed: schema_version = 1",
        ),
        (
            "UPDATE vault SET key_epoch = 0".to_owned(),
            "CHECK constraint failed: key_epoch >= 1",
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

#[test]
fn a_wrong_record_is_damage() {
    let place = Place::new();
    let mut store = place.create();
    allow_wrong_rows(&store);
    let wrong = [
        ("version_id", blob(1, 15)),
        ("version_id", blob(1, 17)),
        ("version_id", blob(0, 16)),
        ("kind", "0".to_owned()),
        ("kind", "2".to_owned()),
        ("kind", "4".to_owned()),
        ("kind", "-1".to_owned()),
        // Its last byte alone would be a valid kind.
        ("kind", "257".to_owned()),
        ("name", "''".to_owned()),
        ("name", format!("'{}'", "n".repeat(257))),
        ("name", "CAST(x'ff' AS TEXT)".to_owned()),
        ("created_by", "0".to_owned()),
        ("created_by", "4".to_owned()),
        ("number", "0".to_owned()),
        ("number", "-1".to_owned()),
        ("key_epoch", "0".to_owned()),
        ("key_epoch", "-1".to_owned()),
        ("origin", "0".to_owned()),
        ("origin", "5".to_owned()),
        ("sealed", blob(0x11, 40)),
        ("sealed", "zeroblob(1048618)".to_owned()),
    ];
    for ((field, value), n) in wrong.iter().zip(1..) {
        assert_eq!(run(&mut store, &insert(n, field, value)), Ok(()), "{field}");
        assert_eq!(
            store.current(item(n)).err(),
            Some(StoreError::Damaged),
            "{field}"
        );
    }
    assert_eq!(store.list(None, 1).err(), Some(StoreError::Damaged));
}

#[test]
fn a_wrong_record_identifier_is_damage() {
    for id in [blob(0, 16), blob(1, 15), blob(1, 17)] {
        let place = Place::new();
        let mut store = place.create();
        allow_wrong_rows(&store);
        assert_eq!(run(&mut store, &insert(1, "id", &id)), Ok(()));
        assert_eq!(store.list(None, 1).err(), Some(StoreError::Damaged), "{id}");
    }
}

#[test]
fn a_record_without_its_own_current_version_is_damage() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    // The version of another record: the tables accept it, the read does not.
    let id = blob(2, 16);
    let foreign = format!(
        "INSERT INTO item VALUES ({id}, 1, 'made-up name', 2, {})",
        blob(1, 16)
    );
    assert_eq!(run(&mut store, &foreign), Ok(()));
    assert_eq!(store.current(item(2)).err(), Some(StoreError::Damaged));

    allow_wrong_rows(&store);
    let id = blob(3, 16);
    let missing = format!("INSERT INTO item VALUES ({id}, 1, 'made-up name', 2, {id})");
    assert_eq!(run(&mut store, &missing), Ok(()));
    assert_eq!(store.current(item(3)).err(), Some(StoreError::Damaged));
    assert_eq!(store.list(None, 9).err(), Some(StoreError::Damaged));
    assert_stored(&store, &record(1));
}

#[test]
fn a_new_database_holds_exactly_the_objects_of_the_schema() {
    let place = Place::new();
    let store = place.create();
    let found: Vec<[Value; 1]> = store
        .database
        .read(|db| rows(db, "SELECT sql FROM sqlite_schema ORDER BY rowid", ()))
        .unwrap();
    assert_eq!(found, SCHEMA.map(|sql| [Value::Text(sql.to_owned())]));
}

#[test]
fn another_schema_is_damage() {
    for sql in [
        "CREATE TABLE extra (made_up INTEGER)",
        "CREATE VIEW extra AS SELECT name FROM item",
        "CREATE INDEX extra ON item (name)",
        "ALTER TABLE item ADD COLUMN extra INTEGER",
        "DROP TRIGGER item_version_no_delete",
        "DROP INDEX item_version_number",
    ] {
        let place = Place::new();
        let mut store = place.create();
        assert_eq!(run(&mut store, sql), Ok(()), "{sql}");
        store.close().unwrap();
        assert_eq!(place.open().err(), Some(StoreError::Damaged), "{sql}");
    }
}

#[test]
fn a_database_without_tables_is_damage() {
    let place = Place::new();
    // One object, because SQLCipher writes nothing for an empty database.
    let mut database = Database::create(&place.0.join("test.db"), &key()).unwrap();
    database
        .write(|db| {
            db.execute_batch("CREATE TABLE extra (made_up INTEGER)")
                .map_err(|e| failure(&e))
        })
        .unwrap();
    database.close().unwrap();
    assert_eq!(place.open().err(), Some(StoreError::Damaged));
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
