//! Every value here is made up: no key, name or sealed value belongs to anything real.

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
fn record(n: u8) -> NewRecord<'static> {
    NewRecord {
        item_id: item(n),
        version_id: VersionId::from_bytes([n; 16]).unwrap(),
        kind: RecordKind::ApiKey,
        name: "made-up name",
        created_by: CreatedBy::Agent,
        place_host: None,
        created_at: 1_800_000_000,
        origin: Origin::AgentTyped,
        key_epoch: KeyEpoch::FIRST,
        sealed: &[0x11; 41],
    }
}

/// A valid next version of the record `n` after the version `expected`. The identifier of the
/// version is made of the byte `version`.
fn next(n: u8, expected: u64, version: u8) -> NextVersion<'static> {
    NextVersion {
        item_id: item(n),
        expected: number(expected),
        version_id: VersionId::from_bytes([version; 16]).unwrap(),
        name: "another made-up name",
        created_at: 1_800_000_100,
        origin: Origin::VaultGenerated,
        key_epoch: KeyEpoch::FIRST,
        sealed: &[0x33; 42],
    }
}

fn number(n: u64) -> VersionNumber {
    VersionNumber::new(n).unwrap()
}

fn assert_stored(store: &Store, new: &NewRecord<'_>) {
    let stored = store.current(new.item_id).unwrap().unwrap();
    assert_eq!(stored.item_id, new.item_id);
    assert_eq!(stored.version_id, new.version_id);
    assert_eq!(stored.kind, new.kind);
    assert_eq!(stored.name, new.name);
    assert_eq!(stored.number, VersionNumber::FIRST);
    assert_eq!(stored.key_epoch, new.key_epoch);
    assert_eq!(stored.created_by, new.created_by);
    assert_eq!(stored.place_host.as_deref(), new.place_host);
    assert!(!stored.deleted);
    assert_eq!(stored.created_at, new.created_at);
    assert_eq!(stored.origin, new.origin);
    assert!(stored.sealed == new.sealed);
}

/// The first bytes of the identifiers that `list` gives, and whether more follow.
fn listed(store: &Store, after: Option<ItemId>, limit: u32) -> (Vec<u8>, bool) {
    let (records, more) = store.list(after, limit, false).unwrap();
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

/// Saves a record without the step that empties the log, as when the process is killed between the
/// two.
pub(crate) fn save_in_log(store: &Store, n: u8, name: &str) {
    let record = insert(n, "name", &format!("'{name}'"));
    set(store, &format!("BEGIN; {record}; COMMIT"));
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
    let place_host = pick("place_host", "NULL");
    let deleted = pick("deleted", "0");
    let number = pick("number", "1");
    let created_at = pick("created_at", "1800000000");
    let key_epoch = pick("key_epoch", "1");
    let origin = pick("origin", "2");
    let sealed = pick("sealed", &blob(0x11, 41));
    format!(
        "INSERT INTO item
        VALUES ({id}, {kind}, {name}, {created_by}, {place_host}, {deleted}, {version_id});
        INSERT INTO item_version
        VALUES ({version_id}, {id}, {number}, {created_at}, {key_epoch}, {origin}, {sealed})"
    )
}

#[test]
fn a_saved_record_is_the_same_after_a_new_open() {
    let place = Place::new();
    let mut store = place.create();
    let longest_name = "n".repeat(256);
    let longest_value = vec![0x22; 1_048_617];
    let longest_host = "h".repeat(253);
    let mut records = [record(1), record(2), record(3), record(4)];
    records[0].kind = RecordKind::Login;
    records[0].place_host = Some(&longest_host);
    records[1].created_at = i64::MAX.unsigned_abs();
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
fn a_change_adds_a_version_and_keeps_the_earlier_ones() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    store.add(&record(2)).unwrap();
    assert_eq!(store.append(&next(1, 1, 11)), Ok(number(2)));
    store.close().unwrap();

    let store = place.open().unwrap();
    let current = store.current(item(1)).unwrap().unwrap();
    assert_eq!(current.number, number(2));
    assert_eq!(current.name, "another made-up name");
    assert_eq!(current.created_at, 1_800_000_100);
    assert_eq!(current.origin, Origin::VaultGenerated);
    assert_eq!(current.created_by, CreatedBy::Agent);
    assert!(current.sealed == [0x33; 42]);
    // The first version has its value and its time, and the name is that of the record.
    let first = store.version(item(1), number(1)).unwrap().unwrap();
    assert_eq!(first.version_id, record(1).version_id);
    assert_eq!(first.name, "another made-up name");
    assert_eq!(first.created_at, record(1).created_at);
    assert!(first.sealed == record(1).sealed);
    assert!(store.version(item(1), number(3)).unwrap().is_none());
    assert!(store.version(item(3), number(1)).unwrap().is_none());
    assert_stored(&store, &record(2));
}

#[test]
fn the_versions_come_in_pages_in_rising_order() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    store.add(&record(2)).unwrap();
    for n in 1..=3 {
        let version = u8::try_from(n).unwrap() | 0x10;
        store.append(&next(1, n, version)).unwrap();
    }
    let (first, later) = (1_800_000_000, 1_800_000_100);
    assert_eq!(
        store.versions(item(1), None, 2),
        Ok((vec![(number(1), first), (number(2), later)], true))
    );
    assert_eq!(
        store.versions(item(1), Some(number(2)), 2),
        Ok((vec![(number(3), later), (number(4), later)], false))
    );
    assert_eq!(
        store.versions(item(1), Some(number(4)), 2),
        Ok((vec![], false))
    );
    assert_eq!(store.versions(item(3), None, 2), Ok((vec![], false)));
}

#[test]
fn a_deleted_record_keeps_its_versions_and_comes_back() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    store.add(&record(2)).unwrap();
    assert_eq!(store.delete(item(1), number(1)), Ok(()));
    store.close().unwrap();

    let mut store = place.open().unwrap();
    assert_eq!(listed(&store, None, 9), (vec![2], false));
    let (deleted, more) = store.list(None, 9, true).unwrap();
    assert!(!more && deleted.len() == 1);
    assert_eq!(deleted[0].item_id, item(1));
    let current = store.current(item(1)).unwrap().unwrap();
    assert!(current.deleted && current.sealed == record(1).sealed);
    assert_eq!(store.append(&next(1, 1, 11)), Ok(number(2)));
    assert_eq!(listed(&store, None, 9), (vec![1, 2], false));
    assert!(!store.current(item(1)).unwrap().unwrap().deleted);
    assert!(store.version(item(1), number(1)).unwrap().is_some());
}

#[test]
fn a_change_with_another_number_saves_nothing() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    store.append(&next(1, 1, 11)).unwrap();
    for (n, expected) in [(1, 1), (1, 3), (2, 1)] {
        let refused = store.append(&next(n, expected, 12));
        assert_eq!(refused, Err(StoreError::Conflict));
        let refused = store.delete(item(n), number(expected));
        assert_eq!(refused, Err(StoreError::Conflict));
    }
    // The change of the record is taken back when the version is refused.
    let taken = store.append(&next(1, 2, 11));
    assert_eq!(taken, Err(StoreError::Storage));
    let (versions, _) = store.versions(item(1), None, 9).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(store.current(item(1)).unwrap().unwrap().number, number(2));

    store.delete(item(1), number(2)).unwrap();
    let again = store.delete(item(1), number(2));
    assert_eq!(again, Err(StoreError::Conflict));
}

#[test]
fn a_refused_record_leaves_nothing() {
    let place = Place::new();
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    let long_name = "n".repeat(257);
    let long_value = vec![0x22; 1_048_618];
    let refused = [
        NewRecord {
            version_id: record(1).version_id,
            ..record(2)
        },
        NewRecord {
            item_id: item(1),
            ..record(2)
        },
        NewRecord {
            name: "",
            ..record(2)
        },
        NewRecord {
            name: &long_name,
            ..record(2)
        },
        NewRecord {
            sealed: &[0x22; 40],
            ..record(2)
        },
        NewRecord {
            sealed: &long_value,
            ..record(2)
        },
        NewRecord {
            key_epoch: KeyEpoch::new(i64::MAX.unsigned_abs().wrapping_add(1)).unwrap(),
            ..record(2)
        },
        NewRecord {
            created_at: u64::MAX,
            ..record(2)
        },
        // Only a login has a website.
        NewRecord {
            place_host: Some("made-up.example"),
            ..record(2)
        },
        NewRecord {
            kind: RecordKind::Login,
            place_host: Some(""),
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
    store.add(&record(1)).unwrap();
    let id = blob(2, 16);
    let without_version =
        format!("INSERT INTO item VALUES ({id}, 1, 'made-up name', 2, NULL, 0, {id})");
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
    let large = NewRecord {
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
        ("deleted", "1".to_owned()),
        ("number", "1".to_owned()),
        ("created_at", "0".to_owned()),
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
    let place_rule = "CHECK constraint failed: place_host IS NULL\n        OR (kind = 3 AND length(CAST(place_host AS BLOB)) BETWEEN 1 AND 253)";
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
        ("place_host", "'made-up.example'".to_owned(), place_rule),
        (
            "deleted",
            "2".to_owned(),
            "CHECK constraint failed: deleted IN (0, 1)",
        ),
        (
            "created_at",
            "-1".to_owned(),
            "CHECK constraint failed: created_at >= 0",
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
        let sql = format!(
            "INSERT INTO item_version VALUES ({version_id}, {item_id}, 1, 0, 1, 1, {sealed})"
        );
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
    let sql = format!("INSERT INTO item_version VALUES ({id}, {id}, 1, 0, 1, 1, {sealed})");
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
            VALUES ({version_id}, {one}, {number}, 0, 1, 1, {sealed}) {end}"
        )
    };
    let refused = [
        (
            format!("INSERT INTO item VALUES ({one}, 3, 'other', 1, NULL, 0, {one})"),
            "item exists",
        ),
        (
            format!("INSERT OR REPLACE INTO item VALUES ({one}, 3, 'other', 1, NULL, 0, {one})"),
            "item exists",
        ),
        (
            format!("INSERT OR IGNORE INTO item VALUES ({one}, 3, 'other', 1, NULL, 0, {one})"),
            "item exists",
        ),
        (format!("UPDATE item SET id = {two}"), "item is fixed"),
        ("UPDATE item SET kind = 3".to_owned(), "item is fixed"),
        (
            "UPDATE OR REPLACE item SET kind = 3".to_owned(),
            "item is fixed",
        ),
        ("UPDATE item SET created_by = 1".to_owned(), "item is fixed"),
        (
            "UPDATE item SET place_host = NULL".to_owned(),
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
        ("place_host", "'made-up.example'".to_owned()),
        ("deleted", "2".to_owned()),
        ("deleted", "-1".to_owned()),
        ("created_at", "-1".to_owned()),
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
    assert_eq!(store.list(None, 1, false).err(), Some(StoreError::Damaged));
}

#[test]
fn a_wrong_record_identifier_is_damage() {
    for id in [blob(0, 16), blob(1, 15), blob(1, 17)] {
        let place = Place::new();
        let mut store = place.create();
        allow_wrong_rows(&store);
        assert_eq!(run(&mut store, &insert(1, "id", &id)), Ok(()));
        assert_eq!(
            store.list(None, 1, false).err(),
            Some(StoreError::Damaged),
            "{id}"
        );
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
        "INSERT INTO item VALUES ({id}, 1, 'made-up name', 2, NULL, 0, {})",
        blob(1, 16)
    );
    assert_eq!(run(&mut store, &foreign), Ok(()));
    assert_eq!(store.current(item(2)).err(), Some(StoreError::Damaged));

    allow_wrong_rows(&store);
    let id = blob(3, 16);
    let missing = format!("INSERT INTO item VALUES ({id}, 1, 'made-up name', 2, NULL, 0, {id})");
    assert_eq!(run(&mut store, &missing), Ok(()));
    assert_eq!(store.current(item(3)).err(), Some(StoreError::Damaged));
    assert_eq!(store.list(None, 9, false).err(), Some(StoreError::Damaged));
    assert_stored(&store, &record(1));
}

/// The build takes 16 columns at most, and 12 is what Kexat needs (ADR 0013, the amendment on the two
/// limits). A wider table or query needs a new decision there before it comes near the limit.
#[test]
fn no_table_and_no_query_is_wider_than_the_measured_need() {
    let place = Place::new();
    let store = place.create();
    let selected = [
        format!("{COLUMNS} FROM {CURRENT}"),
        "* FROM vault".to_owned(),
        "* FROM item".to_owned(),
        "* FROM item_version".to_owned(),
    ];
    for from in selected {
        let count = store.database.read(|db| {
            let statement = db.prepare(&format!("SELECT {from}"))?;
            Ok(statement.column_count())
        });
        assert!(count.unwrap() <= 12, "{from}");
    }
}

#[test]
fn a_new_database_holds_exactly_the_objects_of_the_schema() {
    let place = Place::new();
    let store = place.create();
    let all = "SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY rowid";
    let found: Vec<[Value; 4]> = store.database.read(|db| rows(db, all, &[])).unwrap();
    assert_eq!(found, expected_schema());
}

/// Open the file so that SQL can write rows and a schema that Kexat never writes.
fn open_loose(place: &Place) -> Database {
    let database = Database::open(&place.0.join("test.db"), &key()).unwrap();
    database
        .read(|db| {
            db.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, false)?;
            db.execute_batch(
                "PRAGMA ignore_check_constraints = ON;
                PRAGMA foreign_keys = OFF;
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
        "CREATE VIEW extra AS SELECT name FROM item",
        "CREATE INDEX extra ON item (name)",
        "CREATE INDEX extra ON item (upper(name))",
        "CREATE TRIGGER extra AFTER UPDATE ON item BEGIN DELETE FROM item_version; END",
        "ALTER TABLE item ADD COLUMN extra INTEGER",
        "DROP TRIGGER item_version_no_delete",
        "DROP INDEX item_version_number",
        "DROP TABLE vault; CREATE TABLE vault (schema_version); INSERT INTO vault VALUES (2)",
    ] {
        let place = Place::new();
        let mut store = place.create();
        assert_eq!(run(&mut store, sql), Ok(()), "{sql}");
        store.close().unwrap();
        assert_eq!(place.open().err(), Some(StoreError::Damaged), "{sql}");
    }
}

/// Each table that Kexat queries is a view here whose rows cannot be computed. A statement before the
/// comparison of the schema would end with the error of that view.
#[test]
fn nothing_is_queried_before_the_comparison_of_the_schema() {
    for table in ["vault", "item", "item_version"] {
        let database = open_changed(&format!(
            "DROP TABLE {table};
            CREATE VIEW {table} AS SELECT abs(-9223372036854775807 - 1) AS schema_version"
        ))
        .unwrap();
        let query = format!("SELECT * FROM {table}");
        let failed = database.read(|db| rows::<1>(db, &query, &[])).err();
        assert_eq!(failed, Some(StoreError::Storage), "{table}");
        assert_eq!(
            Store::open(database).err(),
            Some(StoreError::Damaged),
            "{table}"
        );
    }
}

/// SQLite itself refuses a row whose type, name or table differs from its text, except in the case of
/// the letters. So only the case differs here, and the refusal comes from the comparison.
#[test]
fn each_column_of_the_schema_is_compared() {
    for change in [
        "type = 'TRIGGER'",
        "name = 'ITEM_NO_DELETE'",
        "tbl_name = 'ITEM'",
    ] {
        let sql = format!("UPDATE sqlite_schema SET {change} WHERE name = 'item_no_delete'");
        let refused = Store::open(open_changed(&sql).unwrap()).err();
        assert_eq!(refused, Some(StoreError::Damaged), "{change}");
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
    let mut shown: Vec<[Value; 4]> = database.read(|db| rows(db, &plain, &[])).unwrap();
    let mut expected = expected_schema().to_vec();
    let text = |row: &[Value; 4]| format!("{row:?}");
    shown.sort_by_key(text);
    expected.sort_by_key(text);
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
fn a_wrong_website_of_a_login_is_damage() {
    let place = Place::new();
    let mut store = place.create();
    allow_wrong_rows(&store);
    let hosts = [
        "''".to_owned(),
        format!("'{}'", "h".repeat(254)),
        "CAST(x'ff' AS TEXT)".to_owned(),
    ];
    for (host, n) in hosts.iter().zip(1..) {
        let sql = insert(n, "place_host", host).replacen(", 1, ", ", 3, ", 1);
        assert_eq!(run(&mut store, &sql), Ok(()), "{host}");
        assert_eq!(store.current(item(n)).err(), Some(StoreError::Damaged));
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
