//! The known answer of ADR 0013 (amendment "conditions and checks for the SQLCipher pin", item 9, as
//! point 4 of the amendment of 2026-12-25 corrects it): the build of Kexat reads a database that another
//! build of SQLCipher made with another crypto provider. `Vectors/known-answers/sqlcipher/README.md`
//! says how it was made.

use super::*;

const FILE: &[u8] = include_bytes!("../../../../../Vectors/known-answers/sqlcipher/other-build.db");

// Made-up values, as `other_build.sh` beside the file has them.
const KEY: [u8; KEY_LENGTH] = [
    0xff, 0xee, 0xdd, 0xcc, 0xbb, 0xaa, 0x99, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, 0x00,
    0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
];
const ROWS: [(i64, &str); 3] = [
    (1, "made-up row one"),
    (2, "made-up row two"),
    (3, "made-up row three"),
];

/// The layout that the records fix: pages of 4096 bytes, each of which ends with the initialization
/// vector of 16 bytes and the authentication code of 64. The file has two pages, and these are places
/// in the second one.
const PAGE: usize = 4096;
const CODE: usize = 2 * PAGE - 64;
const VECTOR: usize = CODE - 16;
/// SQLite fills a page with rows from its end, so this byte belongs to the first row.
const ROW: usize = VECTOR - 1;
const _: () = assert!(FILE.len() == 2 * PAGE);

/// The other settings that the records fix (point 4, and point 5 of the amendment "a read counts only
/// after the page checks of SQLCipher have passed"). They are only asked for and never set here.
const FIXED: [(&str, &str); 9] = [
    (
        "PRAGMA cipher",
        // Each provider has its own spelling.
        if cfg!(target_os = "macos") {
            "aes-256-cbc"
        } else {
            "AES-256-CBC"
        },
    ),
    ("PRAGMA cipher_page_size", "4096"),
    ("PRAGMA cipher_use_hmac", "1"),
    ("PRAGMA cipher_hmac_algorithm", "HMAC_SHA512"),
    ("PRAGMA cipher_kdf_algorithm", "PBKDF2_HMAC_SHA512"),
    ("PRAGMA cipher_plaintext_header_size", "0"),
    ("PRAGMA fast_kdf_iter", "2"),
    ("PRAGMA cipher_hmac_salt_mask", "3a"),
    ("PRAGMA cipher_hmac_pgno", "le"),
];

/// A copy of the file in a folder of its own, because two of the tests change a byte of it.
fn copy(test: &str) -> Place {
    let place = Place::new(test);
    fs::write(place.file(), FILE).unwrap();
    place
}

/// The other build left the file in rollback mode, for which [`Database::open`] refuses it whatever the
/// key and the pages are. So this takes the step of that function that gives the key and reads the
/// first page.
fn connect(place: &Place, key: &[u8; KEY_LENGTH]) -> Result<Database, StoreError> {
    Database::connect(&place.file(), &secret(key))
}

/// Reads the table and keeps each row in `seen` as it comes, so that a row before an error is noticed.
fn read_rows(database: &Database, seen: &mut Vec<(i64, String)>) -> Result<(), StoreError> {
    database.read(|db| {
        let mut statement = db.prepare("SELECT id, value FROM known ORDER BY id")?;
        let mut rows = statement.query(())?;
        while let Some(row) = rows.next()? {
            seen.push((row.get(0)?, row.get(1)?));
        }
        Ok(())
    })
}

#[test]
fn a_file_of_another_build_is_read() {
    let place = copy("other-build");
    let database = connect(&place, &KEY).unwrap();
    for (ask, answer) in FIXED {
        let holds = database.read(|db| answers(db, ask, answer));
        assert_eq!(holds, Ok(true), "{ask}");
    }
    let mut seen = Vec::new();
    assert_eq!(read_rows(&database, &mut seen), Ok(()));
    assert_eq!(seen, ROWS.map(|(id, value)| (id, value.to_owned())));
}

#[test]
fn a_file_of_another_build_is_refused_with_a_wrong_key() {
    let mut key = KEY;
    key[0] ^= 1;
    let place = copy("other-build-key");
    assert_eq!(connect(&place, &key).err(), Some(StoreError::Damaged));
}

/// The root of the table is the second of two pages, so that page holds the whole table: it is a leaf and
/// no overflow page.
#[test]
fn a_changed_byte_in_a_page_with_rows_gives_no_row() {
    for (part, position) in [("row", ROW), ("vector", VECTOR), ("code", CODE)] {
        let place = copy(&format!("other-build-{part}"));
        place.change_byte(position);
        // `connect` reads the first page only, and the read below is the first one of the second page.
        let database = connect(&place, &KEY).unwrap();
        let root = database.read(|db| {
            answers(
                db,
                "SELECT rootpage FROM sqlite_schema WHERE name = 'known'",
                "2",
            )
        });
        assert_eq!(root, Ok(true), "{part}");
        let mut seen = Vec::new();
        let result = read_rows(&database, &mut seen);
        assert_eq!(result, Err(StoreError::Damaged), "{part}");
        assert!(seen.is_empty(), "{part}");
    }
}

/// The first 16 bytes of the file are the salt, from which the key of the authentication codes comes.
#[test]
fn a_changed_salt_is_refused() {
    let place = copy("other-build-salt");
    place.change_byte(0);
    assert_eq!(connect(&place, &KEY).err(), Some(StoreError::Damaged));
}
