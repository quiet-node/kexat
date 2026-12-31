//! Damaged input for the store: the encrypted file, and the rows and the schema inside it, where the
//! page checks of SQLCipher notice nothing.

use std::cell::Cell;

use super::*;

#[path = "../../../../damaged_input.rs"]
mod damaged_input;

use damaged_input::Damage;

/// The cases of a normal test run.
const CASES: u64 = 100;

/// Each table with its columns. The first one is the key.
const TABLES: [(&str, &[&str]); 3] = [
    (
        "vault",
        &["only_row", "vault_id", "schema_version", "key_epoch"],
    ),
    (
        "item",
        &[
            "id",
            "kind",
            "name",
            "created_by",
            "place_host",
            "deleted",
            "current_version_id",
        ],
    ),
    (
        "item_version",
        &[
            "version_id",
            "item_id",
            "number",
            "created_at",
            "key_epoch",
            "origin",
            "sealed",
        ],
    ),
];

/// Save two records, one of them with two versions, and close the store.
fn save_examples(place: &Place) {
    let mut store = place.create();
    store.add(&record(1)).unwrap();
    store
        .add(&NewRecord {
            kind: RecordKind::Login,
            place_host: Some("example.com"),
            ..record(2)
        })
        .unwrap();
    store.append(&next(1, 1, 3)).unwrap();
    store.close().unwrap();
}

/// Take away what keeps a value of a wrong type out, and the triggers.
fn loosen(place: &Place) {
    let database = open_loose(place);
    database
        .read(|db| {
            db.execute_batch(
                "UPDATE sqlite_schema
                SET sql = replace(replace(sql, ') STRICT, ', ') '), ') STRICT', ')')
                WHERE type = 'table';
                PRAGMA writable_schema = RESET;
                DROP TRIGGER item_no_replace;
                DROP TRIGGER item_no_change;
                DROP TRIGGER item_no_delete;
                DROP TRIGGER item_version_no_replace;
                DROP TRIGGER item_version_no_change;
                DROP TRIGGER item_version_no_delete",
            )
        })
        .unwrap();
    database.close().unwrap();
}

/// Put the texts of the schema back, as far as its tables are still there.
fn tighten(database: &Database) {
    for ((table, _), [.., sql]) in TABLES.iter().zip(SCHEMA) {
        let _ = database.read(|db| {
            db.execute(
                "UPDATE sqlite_schema SET sql = ?1 WHERE type = 'table' AND name = ?2",
                (sql, table),
            )
        });
    }
    for [.., trigger] in &SCHEMA[4..] {
        let _ = database.read(|db| db.execute_batch(trigger));
    }
}

/// An SQL value of any type, often one just outside a rule of the tables.
fn value(damage: &mut Damage, table: &str, column: &str) -> String {
    match damage.below(8) {
        0 => "NULL".to_owned(),
        1 | 2 => damage
            .one_of(&[
                "-9223372036854775808",
                "-1",
                "0",
                "1",
                "2",
                "3",
                "4",
                "255",
                "256",
                "4294967296",
                "9223372036854775807",
            ])
            .to_owned(),
        3 => damage.one_of(&["0.5", "-1e300", "9e999"]).to_owned(),
        4 => damage
            .one_of(&[
                "''",
                "'1'",
                "printf('%256c', 'a')",
                "printf('%257c', 'a')",
                "CAST(x'00' AS TEXT)",
                "CAST(x'ff' AS TEXT)",
                "CAST(zeroblob(2097152) AS TEXT)",
            ])
            .to_owned(),
        5 => {
            let length = *damage.one_of(&[&0, &1, &15, &16, &17, &40, &41, &1_048_617, &1_048_618]);
            format!("zeroblob({length})")
        }
        6 => "zeroblob(2097152)".to_owned(),
        _ => format!(
            "(SELECT {column} FROM {table} LIMIT 1 OFFSET {})",
            damage.below(3)
        ),
    }
}

/// SQL that changes one value, removes or adds a row, or changes the schema.
fn change(damage: &mut Damage) -> String {
    let (table, columns) = TABLES[damage.below(TABLES.len())];
    let key = columns[0];
    let row = format!(
        "{key} = (SELECT {key} FROM {table} LIMIT 1 OFFSET {})",
        damage.below(3)
    );
    let column = columns[damage.below(columns.len())];
    let value = value(damage, table, column);
    match damage.below(8) {
        0 => format!("DELETE FROM {table} WHERE {row}"),
        1 => {
            let copy = columns.join(", ").replacen(column, &value, 1);
            format!("INSERT INTO {table} SELECT {copy} FROM {table} WHERE {row}")
        }
        2 => damage
            .one_of(&[
                "DROP TABLE vault",
                "DROP TABLE item",
                "DROP TABLE item_version",
                "DROP INDEX item_version_number",
                "CREATE TABLE other (field)",
                "CREATE VIEW other AS SELECT * FROM item",
                "CREATE TABLE other (field, computed AS (field + 1))",
                "CREATE TABLE other (field CHECK (abs(field) > 1))",
                "CREATE INDEX other ON item (upper(name))",
                "CREATE TRIGGER other AFTER UPDATE ON item BEGIN DELETE FROM item_version; END",
                "DROP TABLE vault; CREATE VIEW vault AS
                    SELECT 1 AS only_row, zeroblob(16) AS vault_id, 2 AS schema_version, 1 AS key_epoch",
                "CREATE TABLE sqlite_stat1 (tbl, idx, field, stat AS (field || field))",
                "ALTER TABLE item RENAME TO other",
            ])
            .to_owned(),
        _ => format!("UPDATE {table} SET {column} = {value} WHERE {row}"),
    }
}

/// Check a record that the store gave.
fn check(record: &StoredVersion) {
    assert!((1..=256).contains(&record.name.len()));
    assert!((41..=1_048_617).contains(&record.sealed.len()));
    if let Some(host) = &record.place_host {
        assert!(record.kind == RecordKind::Login && (1..=253).contains(&host.len()));
    }
}

/// Read everything with every read of the store and give the errors.
fn read_all(store: &Store) -> Vec<StoreError> {
    let mut errors = vec![store.vault().err()];
    for n in 1..=3 {
        errors.push(
            store
                .current(item(n))
                .map(|r| r.iter().for_each(check))
                .err(),
        );
        errors.push(store.versions(item(n), None, 10).err());
        for version in 1..=3 {
            let found = store.version(item(n), number(version));
            errors.push(found.map(|r| r.iter().for_each(check)).err());
        }
    }
    for deleted in [false, true] {
        let found = store.list(None, 10, deleted);
        errors.push(found.map(|(r, _)| r.iter().for_each(check)).err());
    }
    errors.into_iter().flatten().collect()
}

/// Open the file and read everything. `None` stands for a file that does not open.
fn open_and_read(place: &Place) -> Option<Vec<StoreError>> {
    let store = Database::open(&place.0.join("test.db"), &key()).and_then(Store::open);
    let (opened, errors) = match &store {
        Ok(store) => (true, read_all(store)),
        Err(error) => (false, vec![*error]),
    };
    for error in &errors {
        assert!(matches!(
            error,
            StoreError::Damaged | StoreError::UnknownFormat | StoreError::Storage
        ));
    }
    opened.then_some(errors)
}

fn write_file(place: &Place, bytes: &[u8]) {
    for end in ["-wal", "-shm"] {
        let _ = fs::remove_file(place.0.join(format!("test.db{end}")));
    }
    fs::write(place.0.join("test.db"), bytes).unwrap();
}

#[test]
fn damaged_input_rows() {
    let place = Place::new();
    save_examples(&place);
    loosen(&place);
    let loose = fs::read(place.0.join("test.db")).unwrap();

    write_file(&place, &loose);
    let database = open_loose(&place);
    tighten(&database);
    database.close().unwrap();
    assert_eq!(open_and_read(&place), Some(vec![]));

    let (refused, damaged, whole) = (Cell::new(0), Cell::new(0), Cell::new(0));
    damaged_input::run(
        "rows",
        CASES,
        |damage| {
            write_file(&place, &loose);
            let database = open_loose(&place);
            for _ in 0..=damage.below(3) {
                let sql = change(damage);
                // SQLite refuses some changes; the next one is tried then.
                let _ = database.read(|db| db.execute_batch(&sql));
            }
            tighten(&database);
            let _ = database.close();
        },
        |()| {
            let count = match open_and_read(&place) {
                None => &refused,
                Some(errors) if errors.is_empty() => &whole,
                Some(_) => &damaged,
            };
            count.set(count.get() + 1);
        },
    );
    for count in [refused, damaged, whole] {
        assert!(count.get() > 0);
    }
}

#[test]
fn damaged_input_file() {
    let place = Place::new();
    save_examples(&place);
    let file = fs::read(place.0.join("test.db")).unwrap();
    let refused = Cell::new(0);
    damaged_input::run(
        "file",
        CASES,
        |damage| write_file(&place, &damage.bytes(&[&file])),
        |()| {
            if open_and_read(&place).is_none() {
                refused.set(refused.get() + 1);
            }
        },
    );
    assert!(refused.get() > 0);
}
