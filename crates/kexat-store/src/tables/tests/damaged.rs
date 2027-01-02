//! Damaged input for the store: the encrypted file, and the row and the schema inside it, where the
//! page checks of SQLCipher notice nothing. Every run takes the same cases. The store has ten seconds to
//! read a file or to refuse it with one of its errors, and a panic is a failure.

use std::time::{Duration, Instant};

use super::*;

/// The number of cases of each test.
const CASES: u64 = 100;

/// The columns of the table `vault`.
const COLUMNS: [&str; 4] = ["only_row", "vault_id", "schema_version", "key_epoch"];

/// SQL values of every type, many of them just outside a rule of the table.
const VALUES: [&str; 26] = [
    "NULL",
    "-9223372036854775808",
    "-1",
    "0",
    "1",
    "2",
    "3",
    "255",
    "4294967296",
    "9223372036854775807",
    "0.5",
    "-1e300",
    "9e999",
    "''",
    "'1'",
    "'made-up text 16b'",
    "CAST(x'00' AS TEXT)",
    "CAST(x'ff' AS TEXT)",
    "CAST(zeroblob(2097152) AS TEXT)",
    "x'0102030405060708090a0b0c0d0e0f10'",
    "zeroblob(0)",
    "zeroblob(15)",
    "zeroblob(16)",
    "zeroblob(17)",
    "zeroblob(1048618)",
    "zeroblob(2097152)",
];

/// Changes of the schema.
const SCHEMAS: [&str; 11] = [
    "DROP TABLE vault",
    "ALTER TABLE vault RENAME TO other",
    "CREATE TABLE other (field)",
    "CREATE TABLE other (field, computed AS (field + 1))",
    "CREATE TABLE other (field CHECK (abs(field) > 1))",
    "CREATE VIEW other AS SELECT * FROM vault",
    "CREATE INDEX other ON vault (abs(key_epoch))",
    "CREATE TRIGGER other AFTER UPDATE ON vault BEGIN DELETE FROM vault; END",
    "DROP TABLE vault; CREATE VIEW vault AS
        SELECT 1 AS only_row, zeroblob(16) AS vault_id, 2 AS schema_version, 1 AS key_epoch",
    "DROP TABLE vault; CREATE VIEW vault AS
        SELECT 1 AS only_row, x'01' AS vault_id, 1 AS schema_version, 1 AS key_epoch",
    "CREATE TABLE sqlite_stat1 (tbl, idx, field, stat AS (field || field))",
];

/// The numbers that one case is made of: SplitMix64, which is quick and not for cryptography.
struct Damage(u64);

impl Damage {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// A number from 0 up to and without `end`, or 0 when `end` is 0.
    fn below(&mut self, end: usize) -> usize {
        let end = u64::try_from(end).unwrap().max(1);
        usize::try_from(self.draw().checked_rem(end).unwrap()).unwrap()
    }

    fn one_of(&mut self, examples: &[&'static str]) -> &'static str {
        examples[self.below(examples.len())]
    }

    /// SQL that changes one value, removes or adds a row, or changes the schema.
    fn sql(&mut self) -> String {
        let column = self.one_of(&COLUMNS);
        let value = self.one_of(&VALUES);
        match self.below(8) {
            0 => "DELETE FROM vault".to_owned(),
            1 => {
                let copy = COLUMNS.join(", ").replacen(column, value, 1);
                format!("INSERT INTO vault SELECT {copy} FROM vault")
            }
            2 => self.one_of(&SCHEMAS).to_owned(),
            _ => format!("UPDATE vault SET {column} = {value}"),
        }
    }

    /// Change one bit, one byte or eight bytes, or remove, repeat or cut off a part.
    fn change(&mut self, bytes: &mut Vec<u8>) {
        let at = self.below(bytes.len());
        let to = self.below(bytes.len().saturating_add(1)).max(at);
        match self.below(6) {
            0 if at < bytes.len() => bytes[at] ^= 1 << self.below(8),
            1 if at < bytes.len() => bytes[at] = self.draw().to_le_bytes()[0],
            2 => {
                let new = self.draw().to_le_bytes();
                for (byte, new) in bytes.iter_mut().skip(at).zip(new) {
                    *byte = new;
                }
            }
            3 => bytes.truncate(at),
            4 => drop(bytes.drain(at..to)),
            _ => bytes.extend_from_within(at..to),
        }
    }
}

/// Take away what keeps a value of a wrong type out of the table.
fn loosen(place: &Place) {
    let database = open_loose(place);
    database
        .read(|db| {
            db.execute_batch(
                "UPDATE sqlite_schema SET sql = replace(sql, ') STRICT', ')') WHERE name = 'vault';
                PRAGMA writable_schema = RESET",
            )
        })
        .unwrap();
    database.close().unwrap();
}

/// Put the text of the table back, where the table is still there.
fn tighten(database: &Database) {
    let _ = database.read(|db| {
        db.execute(
            "UPDATE sqlite_schema SET sql = ?1 WHERE type = 'table' AND name = 'vault'",
            [VAULT_TABLE],
        )
    });
}

/// Open the file in time and read the row about the vault.
fn read(place: &Place) -> Result<VaultRow, StoreError> {
    let began = Instant::now();
    let store = Database::open(&place.0.join("test.db"), &key()).and_then(Store::open);
    let found = store.and_then(|store| store.vault());
    assert!(began.elapsed() < Duration::from_secs(10));
    assert!(matches!(
        found,
        Ok(_) | Err(StoreError::Damaged | StoreError::UnknownFormat | StoreError::Storage)
    ));
    found
}

fn write_file(place: &Place, bytes: &[u8]) {
    for end in ["-wal", "-shm"] {
        let _ = fs::remove_file(place.0.join(format!("test.db{end}")));
    }
    fs::write(place.0.join("test.db"), bytes).unwrap();
}

#[test]
fn damaged_input_rows() {
    alone("tables::tests::damaged::damaged_input_rows", || {
        let place = Place::new();
        place.create().close().unwrap();
        loosen(&place);
        let loose = fs::read(place.0.join("test.db")).unwrap();

        let database = open_loose(&place);
        tighten(&database);
        database.close().unwrap();
        assert_eq!(read(&place), Ok(vault_row()));

        let (mut refused, mut whole) = (false, false);
        for case in 0..CASES {
            let mut damage = Damage(case);
            write_file(&place, &loose);
            let database = open_loose(&place);
            for _ in 0..=damage.below(3) {
                let sql = damage.sql();
                // SQLite refuses some changes; the next one is tried then.
                let _ = database.read(|db| db.execute_batch(&sql));
            }
            tighten(&database);
            let _ = database.close();
            match read(&place) {
                Ok(_) => whole = true,
                Err(_) => refused = true,
            }
        }
        assert!(refused && whole);
    });
}

#[test]
fn damaged_input_file() {
    let place = Place::new();
    place.create().close().unwrap();
    let file = fs::read(place.0.join("test.db")).unwrap();
    let mut refused = false;
    for case in 0..CASES {
        let mut damage = Damage(case);
        let mut bytes = file.clone();
        for _ in 0..=damage.below(4) {
            damage.change(&mut bytes);
        }
        write_file(&place, &bytes);
        match read(&place) {
            // Only bytes that SQLite does not read here can differ: those of the table `login` and
            // those after the last page.
            Ok(vault) => assert_eq!(vault, vault_row()),
            Err(_) => refused = true,
        }
    }
    assert!(refused);
}
