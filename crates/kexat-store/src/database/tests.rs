use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    os::unix::fs::symlink,
    path::PathBuf,
    process::{self, Command},
    thread,
    time::Instant,
};

use super::*;

mod known_answer;

// Made-up values.
const KEY: [u8; KEY_LENGTH] = *b"made-up database key for a test!";
const MARKER: &str = "made-up marker that no file may hold in the clear";

/// A build that the library is not.
pub(crate) const OTHER_PROVIDER: Build = Build {
    provider: "libtomcrypt",
    ..BUILD
};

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

    /// Every file of the folder with its content.
    fn content(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let paths = fs::read_dir(&self.0).unwrap().map(|entry| entry.unwrap());
        paths
            .map(|entry| (entry.path(), fs::read(entry.path()).unwrap()))
            .collect()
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

/// Saves a value without the step that empties the log, as when the process is killed between the two.
fn save_in_log(database: &Database, value: &str) {
    database
        .read(|db| db.execute("INSERT INTO made_up VALUES (?1)", [value]))
        .unwrap();
}

/// The length of the log, or 0 when there is none.
fn log_length(place: &Place) -> u64 {
    fs::metadata(place.0.join("vault.db-wal")).map_or(0, |log| log.len())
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
    limited("", test, body);
}

/// As [`alone`], after the shell has run `limits` for that process.
fn limited(limits: &str, test: &str, body: impl FnOnce()) {
    const CHILD: &str = "KEXAT_TEST_ALONE";
    if env::var_os(CHILD).is_some() {
        return body();
    }
    let output = limited_child(limits, test)
        .env(CHILD, "1")
        .output()
        .unwrap();
    // A wrong name would run no test and succeed.
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{output:?}"
    );
}

/// This program again, as a child that runs one test, after the shell has run `limits` for it.
pub(crate) fn limited_child(limits: &str, test: &str) -> Command {
    let mut command = Command::new("/bin/bash");
    command
        .args(["-c", &format!("{limits} exec \"$0\" \"$@\"")])
        .arg(env::current_exe().unwrap())
        .args(["--exact", test]);
    command
}

fn provider(db: &Connection) -> rusqlite::Result<String> {
    db.query_one("PRAGMA cipher_provider", (), |row| row.get(0))
}

#[test]
fn the_library_is_the_expected_build() {
    assert_eq!(start(), Ok(()));
    let db = Connection::open_in_memory().unwrap();
    let options = strings(&db, "PRAGMA compile_options").unwrap();
    assert!(options_are_expected(&options, &BUILD), "{options:?}");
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
            let text = key_text(&wrong).unwrap();
            db.key(None::<&str>, text.expose(), false).unwrap();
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
    assert!(options_are_expected(&good, &BUILD));
    for missing in 1..good.len() {
        let mut options = good.to_vec();
        options.remove(missing);
        assert!(!options_are_expected(&options, &BUILD), "{options:?}");
    }
    // A longer number that starts with the expected one.
    for other in ["MAX_COLUMN=160", "MAX_EXPR_DEPTH=160"] {
        let options = good.clone().map(|option| {
            if other.starts_with(&option) {
                other.to_owned()
            } else {
                option
            }
        });
        assert!(!options_are_expected(&options, &BUILD), "{other}");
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
        assert!(!options_are_expected(&options, &BUILD), "{more}");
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
            assert_eq!(give_key(&db, &secret(&KEY), &BUILD), Ok(()));
            assert_eq!(guard(&db, "PRAGMA cipher_memory_security", "1"), Ok(()));
            // Several that open at the same time have it as well.
            thread::scope(|scope| {
                for _ in 0..4 {
                    scope.spawn(|| {
                        assert_eq!(start(), Ok(()));
                        let db = Connection::open_in_memory().unwrap();
                        assert_eq!(give_key(&db, &secret(&KEY), &BUILD), Ok(()));
                        assert_eq!(guard(&db, "PRAGMA cipher_memory_security", "1"), Ok(()));
                    });
                }
            });
        },
    );
}

#[test]
fn another_answer_is_refused_before_the_key() {
    alone(
        "database::tests::another_answer_is_refused_before_the_key",
        || {
            let log_level = Build {
                log_level: "WARN",
                ..BUILD
            };
            let memory_security = Build {
                memory_security: "0",
                ..BUILD
            };
            let version = Build {
                version: "4.22.0 community",
                ..BUILD
            };
            let option = Build {
                options: &["MADE_UP"],
                ..BUILD
            };
            assert!(kexat_sys::start_sqlite());
            let db = Connection::open_in_memory().unwrap();
            for other in [log_level, memory_security, version, option] {
                assert_eq!(first_connection(&other), Err(StoreError::Guard));
                assert_eq!(give_key(&db, &secret(&KEY), &other), Err(StoreError::Guard));
                assert_eq!(provider(&db), Err(rusqlite::Error::QueryReturnedNoRows));
            }
            assert_eq!(give_key(&db, &secret(&KEY), &BUILD), Ok(()));
            assert_eq!(provider(&db).as_deref(), Ok(BUILD.provider));
        },
    );
}

/// The refusal is not kept: the next attempt of the same process looks at the build again.
#[test]
fn another_provider_or_function_is_refused_at_the_first_connection() {
    alone(
        "database::tests::another_provider_or_function_is_refused_at_the_first_connection",
        || {
            let function = Build {
                function: "made_up",
                ..BUILD
            };
            for other in [OTHER_PROVIDER, function] {
                assert_eq!(start_as(&other), Err(StoreError::Guard));
            }
            assert_eq!(start_as(&BUILD), Ok(()));
        },
    );
}

/// The version and the provider of a Mac stand here once more, as ADR 0013 writes them.
#[test]
fn only_the_exact_answer_passes_the_guard() {
    start().unwrap();
    let db = Connection::open_in_memory().unwrap();
    for answer in [
        "'4.20.0 community'",
        "'4.21.1 community'",
        "'4.22.0 community'",
        "'4.21.0'",
        "'4.21.0 community '",
        "'openssl'",
        "'libtomcrypt'",
        "''",
        "NULL",
        "x'342E32312E3020636F6D6D756E697479'",
        "'made up' WHERE false",
        "no_such_column",
    ] {
        for expected in ["4.21.0 community", "commoncrypto"] {
            assert_eq!(
                guard(&db, &format!("SELECT {answer}"), expected),
                Err(StoreError::Guard),
                "{answer}"
            );
        }
    }
    for expected in ["4.21.0 community", "commoncrypto"] {
        let same = guard(&db, &format!("SELECT '{expected}'"), expected);
        assert_eq!(same, Ok(()));
    }
}

/// The expected values stand here once more, so that a setting that the code loses is missed. Some of
/// them are what SQLite does by itself, so each is turned around first.
#[test]
fn every_setting_holds_on_an_open_database() {
    let place = Place::new("settings");
    let database = place.create().0.into_inner().unwrap();
    let no_checkpoint = DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE;
    assert_eq!(database.db_config(no_checkpoint), Ok(true));

    let switches = [
        (DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true),
        (DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false),
        (DbConfig::SQLITE_DBCONFIG_DQS_DML, false),
        (DbConfig::SQLITE_DBCONFIG_DQS_DDL, false),
    ];
    for (switch, on) in switches {
        assert_eq!(database.set_db_config(switch, !on), Ok(!on));
    }
    database
        .execute_batch(
            "PRAGMA synchronous = OFF; PRAGMA fullfsync = OFF; PRAGMA secure_delete = OFF;
            PRAGMA foreign_keys = OFF",
        )
        .unwrap();
    configure(&database).unwrap();
    for (switch, on) in switches {
        assert_eq!(database.db_config(switch), Ok(on));
    }
    for (ask, answer) in [
        ("PRAGMA hard_heap_limit", "67108864"),
        ("PRAGMA synchronous", "2"),
        ("PRAGMA fullfsync", "1"),
        ("PRAGMA secure_delete", "1"),
        ("PRAGMA foreign_keys", "1"),
        ("PRAGMA journal_mode", "wal"),
        ("PRAGMA auto_vacuum", "0"),
    ] {
        assert_eq!(answers(&database, ask, answer), Ok(true), "{ask}");
    }
}

/// The check connection needs a buffer for its key before anything can be wrong with the build.
#[test]
fn no_memory_for_the_check_says_nothing_about_the_build() {
    limited(
        "ulimit -l 0;",
        "database::tests::no_memory_for_the_check_says_nothing_about_the_build",
        || assert_eq!(start(), Err(StoreError::Storage)),
    );
}

/// The one setting that the file was made with is refused, and no open changes the file.
#[test]
fn a_database_of_another_encoding_or_with_auto_vacuum_is_damage() {
    start().unwrap();
    for (setting, refused) in [
        ("encoding = 'UTF-8'", None),
        ("encoding = 'UTF-16le'", Some(StoreError::Damaged)),
        ("encoding = 'UTF-16be'", Some(StoreError::Damaged)),
        ("auto_vacuum = FULL", Some(StoreError::Damaged)),
        ("auto_vacuum = INCREMENTAL", Some(StoreError::Damaged)),
    ] {
        let place = Place::new("file-setting");
        let db = Connection::open(place.file()).unwrap();
        give_key(&db, &secret(&KEY), &BUILD).unwrap();
        db.execute_batch(&format!(
            "PRAGMA {setting}; CREATE TABLE made_up (value TEXT) STRICT;
            PRAGMA journal_mode = WAL"
        ))
        .unwrap();
        db.close().unwrap();
        let before = fs::read(place.file()).unwrap();
        let wrong_key = Database::open(&place.file(), &secret(&[7; KEY_LENGTH]));
        assert_eq!(wrong_key.err(), Some(StoreError::Damaged), "{setting}");
        assert_eq!(place.open().err(), refused, "{setting}");
        assert!(fs::read(place.file()).unwrap() == before, "{setting}");
        assert_eq!(log_length(&place), 0, "{setting}");
    }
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

/// The files that this process has open, by their numbers.
fn open_files() -> Vec<OsString> {
    let entries = fs::read_dir("/dev/fd").unwrap();
    let mut numbers: Vec<_> = entries.map(|entry| entry.unwrap().file_name()).collect();
    numbers.sort();
    numbers
}

/// 4 MB of temporary data, with room for 10 pages of it in memory (F5/SP-1). SQLite deletes a temporary
/// file as soon as it has opened it, so only the open files of the process show one. A build of
/// SQLite that takes the setting opens one for the table and one more for the sort.
#[test]
fn temporary_data_goes_into_no_file_when_a_statement_asks_for_one() {
    alone(
        "database::tests::temporary_data_goes_into_no_file_when_a_statement_asks_for_one",
        || {
            start().unwrap();
            let db = Connection::open_in_memory().unwrap();
            give_key(&db, &secret(&KEY), &BUILD).unwrap();
            db.execute_batch("PRAGMA temp_store = FILE; PRAGMA temp.cache_size = 10")
                .unwrap();
            let before = open_files();
            // The look does see an open file.
            let control = fs::File::open(env::current_exe().unwrap()).unwrap();
            assert_ne!(open_files(), before);
            drop(control);

            db.execute_batch(
                "CREATE TEMP TABLE made_up AS
                WITH RECURSIVE numbers(n) AS
                    (SELECT 1 UNION ALL SELECT n + 1 FROM numbers WHERE n < 4000)
                SELECT randomblob(1000) AS value FROM numbers",
            )
            .unwrap();
            assert_eq!(open_files(), before, "the table");
            let mut sorted = db
                .prepare("SELECT value FROM made_up ORDER BY value")
                .unwrap();
            let mut rows = sorted.query(()).unwrap();
            assert!(rows.next().unwrap().is_some());
            assert_eq!(open_files(), before, "the sort");
        },
    );
}

/// The saved value repeats itself, and the file does not (F5/SP-1): each of the 256 values of a byte
/// is there about equally often. Without the key, SQLite finds no database in it.
#[test]
fn a_file_without_its_key_reads_as_random_data() {
    let place = Place::new("random");
    let mut database = place.create();
    save(&mut database, &"made-up long value ".repeat(5000));
    database.close().unwrap();

    let mut bytes = fs::read(place.file()).unwrap();
    bytes.sort_unstable();
    let counts: Vec<_> = bytes.chunk_by(|a, b| a == b).map(<[u8]>::len).collect();
    assert_eq!(counts.len(), 256);
    let (half, double) = (bytes.len() / 512, bytes.len() / 128);
    assert!(counts.iter().all(|count| (half..=double).contains(count)));

    let db = Connection::open(place.file()).unwrap();
    let read = db.query_one("SELECT count(*) FROM sqlite_schema", (), |_| Ok(()));
    let code = read.unwrap_err().sqlite_error_code();
    assert_eq!(code, Some(ErrorCode::NotADatabase));
}

#[test]
fn a_saved_value_is_there_after_a_new_open() {
    let place = Place::new("saved");
    let mut database = place.create();
    save(&mut database, MARKER);
    database.close().unwrap();
    assert_eq!(fs::read_dir(&place.0).unwrap().count(), 1);
    assert_eq!(saved(&place.open().unwrap()).unwrap(), [MARKER]);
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
fn a_missing_file_is_an_error_and_no_new_database() {
    let place = Place::new("missing");
    assert_eq!(place.open().err(), Some(StoreError::Storage));
    // SQLite itself creates no file either.
    let connected = Database::connect(&place.file(), &secret(&KEY));
    assert_eq!(connected.err(), Some(StoreError::Storage));
    assert_eq!(fs::read_dir(&place.0).unwrap().count(), 0);
}

/// SQLite deletes the log beside a file of one byte, which it takes for a new database.
#[test]
fn a_refused_open_leaves_the_log_of_a_killed_process() {
    let place = Place::new("killed");
    let mut database = place.create();
    save(&mut database, "first");
    save_in_log(&database, "second");
    // The files as a kill would leave them.
    let log = place.0.join("vault.db-wal");
    let (file, content) = (fs::read(place.file()).unwrap(), fs::read(&log).unwrap());
    database.close().unwrap();
    fs::write(place.file(), &file).unwrap();
    fs::write(&log, &content).unwrap();

    for length in [0, 1, 4095] {
        fs::write(place.file(), &file[..length]).unwrap();
        let before = place.content();
        assert_eq!(before.len(), 2);
        assert_eq!(place.open().err(), Some(StoreError::Damaged), "{length}");
        assert!(place.content() == before, "{length}");
    }
    fs::write(place.file(), &file).unwrap();

    let mut other_key = KEY;
    other_key[0] ^= 1;
    let result = Database::open(&place.file(), &secret(&other_key)).err();
    assert_eq!(result, Some(StoreError::Damaged));
    assert_eq!(fs::read(place.file()).unwrap(), file);
    assert_eq!(fs::read(&log).unwrap(), content);
    assert_eq!(saved(&place.open().unwrap()).unwrap(), ["first", "second"]);
}

/// A closed database with one long row, and the value in it. The row fills more than 20 overflow
/// pages, and the last one is the last page of the file.
fn with_long_row(test: &str) -> (Place, String) {
    let place = Place::new(test);
    let value = "made-up long value ".repeat(5000);
    let mut database = place.create();
    save(&mut database, &value);
    database.close().unwrap();
    (place, value)
}

/// A place in the file, counted from its end.
fn from_the_end(place: &Place, distance: usize) -> usize {
    let content = fs::read(place.file()).unwrap();
    content.len().checked_sub(distance).unwrap()
}

/// The damage to a long row that ADR 0013 names (amendment "a read counts only after the page checks
/// of SQLCipher have passed", point 6), beside the changed byte in the last page that the next two
/// tests use. The authentication code is the last 64 bytes of a page.
#[test]
fn a_long_row_with_a_damaged_page_is_never_an_answer() {
    let (place, value) = with_long_row("long-row");
    let good = fs::read(place.file()).unwrap();
    assert_eq!(saved(&place.open().unwrap()).unwrap(), [value]);
    let [mut middle, mut code, mut zeros] = [good.clone(), good.clone(), good];
    let half = middle.len() / 2;
    middle[half] ^= 1;
    code[from_the_end(&place, 30)] ^= 1;
    zeros[from_the_end(&place, 4096)..].fill(0);
    for (damage, content) in [
        ("a middle page", middle),
        ("the authentication code", code),
        ("a page of zero bytes", zeros),
    ] {
        fs::write(place.file(), content).unwrap();
        let database = place.open().unwrap();
        assert_eq!(saved(&database), Err(StoreError::Damaged), "{damage}");
    }
}

/// For a damaged last page SQLCipher gives zeros, which SQLite takes for the end of the value. So
/// the search finds no row and ends without an error.
#[test]
fn damage_that_the_query_does_not_see_is_an_error_of_the_read() {
    let (place, value) = with_long_row("unseen");
    let find = |db: &Connection| {
        let sql = "SELECT count(*) FROM made_up WHERE value = ?1";
        db.query_one(sql, [&value], |row| row.get::<_, u32>(0))
    };
    assert_eq!(place.open().unwrap().read(find), Ok(1));
    place.change_byte(from_the_end(&place, 2000));

    let mut found = None;
    let read = place.open().unwrap().read(|db| {
        found = Some(find(db)?);
        Ok(())
    });
    assert_eq!(found, Some(0));
    assert_eq!(read, Err(StoreError::Damaged));
}

#[test]
fn a_damaged_later_page_is_never_half_an_answer() {
    let (place, _) = with_long_row("later-page");
    place.change_byte(from_the_end(&place, 2000));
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

    // Code that takes no notice of the error gets no result either.
    let content = fs::read(place.file()).unwrap();
    let query = |db: &Connection| {
        db.query_one("SELECT value FROM made_up", (), |row| {
            row.get::<_, String>(0)
        })
        .is_ok()
    };
    let read = place.open().unwrap().read(|db| Ok(query(db)));
    assert_eq!(read, Err(StoreError::Damaged));
    let written = place.open().unwrap().write(|db| Ok(query(db)));
    assert_eq!(written, Err(StoreError::Damaged));
    // Nor does a refusal that rests on such a read come out.
    let refused: Result<(), _> = place.open().unwrap().write(|db| {
        query(db);
        Err(StoreError::LoginExists)
    });
    assert_eq!(refused, Err(StoreError::Damaged));
    assert!(fs::read(place.file()).unwrap() == content);
}

/// A page is damaged in the log while the database is open. The older one in the file is good and has
/// to stay. The next open goes back to it and says nothing, also about the later save, which is why
/// the log is emptied after each save.
#[test]
fn a_page_that_is_damaged_in_the_log_never_replaces_the_good_one() {
    let place = Place::new("log-page");
    let mut database = place.create();
    save(&mut database, "first");
    save_in_log(&database, "second");
    save_in_log(&database, "third");
    let file = fs::read(place.file()).unwrap();
    let log = place.0.join("vault.db-wal");
    let mut content = fs::read(&log).unwrap();
    // The log starts with 32 bytes and each page in it with 24. Each save has written one page.
    assert_eq!(content.len(), 32 + 2 * (24 + 4096));
    for page in content[32..].chunks_mut(24 + 4096) {
        page[24 + 2000] ^= 1;
    }
    // In place, so that SQLite sees it.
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

/// Whatever happens to the log after a save, the save is in the file.
#[test]
fn a_save_does_not_need_the_log() {
    let place = Place::new("without-log");
    let mut database = place.create();
    let log = place.0.join("vault.db-wal");
    let mut values = Vec::new();
    for value in ["first", "second", "third"] {
        save(&mut database, value);
        values.push(value);
        assert_eq!(log_length(&place), 0);
        // As the disk is after a loss of power at this moment.
        let copy = Place::new(&format!("without-log-{value}"));
        fs::copy(place.file(), copy.file()).unwrap();
        assert_eq!(saved(&copy.open().unwrap()).unwrap(), values);
    }
    drop(database);
    fs::write(&log, b"made-up damage").unwrap();
    assert_eq!(saved(&place.open().unwrap()).unwrap(), values);
}

#[test]
fn a_save_in_the_log_goes_into_the_file_later() {
    let place = Place::new("later");
    let mut database = place.create();
    save(&mut database, "first");
    save_in_log(&database, "second");
    drop(database);
    let mut database = place.open().unwrap();
    assert!(log_length(&place) > 0);
    save(&mut database, "third");
    assert_eq!(log_length(&place), 0);
    save_in_log(&database, "fourth");
    // A close moves it as well.
    database.close().unwrap();
    assert!(!place.0.join("vault.db-wal").exists());
    let values = ["first", "second", "third", "fourth"];
    assert_eq!(saved(&place.open().unwrap()).unwrap(), values);
}

/// Another program that reads the file keeps SQLite from emptying the log. The save does not wait for
/// the end of that.
#[test]
fn a_save_counts_when_the_log_cannot_be_emptied() {
    let place = Place::new("blocked");
    let mut database = place.create();
    save(&mut database, "first");
    let reader = place.open().unwrap();
    reader.read(|db| db.execute_batch("BEGIN")).unwrap();
    assert_eq!(saved(&reader).unwrap(), ["first"]);
    let start = Instant::now();
    save(&mut database, "second");
    assert!(start.elapsed() < Duration::from_secs(3));
    assert!(log_length(&place) > 0);
    drop(database);
    drop(reader);
    assert_eq!(saved(&place.open().unwrap()).unwrap(), ["first", "second"]);
}

/// The process is killed after each page that it copies from the log into the file.
#[test]
fn a_kill_while_the_log_is_emptied_loses_nothing() {
    let place = Place::new("killed-copy");
    let mut database = place.create();
    save(&mut database, "first");
    let long = "made-up long value ".repeat(2000);
    save_in_log(&database, &long);
    let before = fs::read(place.file()).unwrap();
    let log = place.0.join("vault.db-wal");
    let content = fs::read(&log).unwrap();
    database.close().unwrap();
    let after = fs::read(place.file()).unwrap();
    assert!(after.len().saturating_sub(before.len()) > 5 * 4096);
    for copied in 0..=after.len() / 4096 {
        let mut file = before.clone();
        let end = copied.saturating_mul(4096);
        file.resize(before.len().max(end), 0);
        file[..end].copy_from_slice(&after[..end]);
        let _ = fs::remove_file(place.0.join("vault.db-shm"));
        fs::write(place.file(), file).unwrap();
        fs::write(&log, &content).unwrap();
        let values = saved(&place.open().unwrap()).unwrap();
        assert_eq!(values, ["first", &long], "{copied}");
    }
}

/// In a process that may write 64 or 128 KiB into one file, by the shell, the database reaches that
/// limit and its log does not, as when the disk is full at that moment.
#[test]
fn a_save_counts_when_the_file_cannot_grow() {
    limited(
        "trap '' XFSZ; ulimit -f 128;",
        "database::tests::a_save_counts_when_the_file_cannot_grow",
        || {
            let place = Place::new("small-files");
            let mut database = place.create();
            let mut values = Vec::new();
            while log_length(&place) == 0 {
                assert!(values.len() < 100, "the limit has no effect");
                values.push(format!("{:4000}", values.len()));
                save(&mut database, values.last().unwrap());
            }
            drop(database);
            assert_eq!(saved(&place.open().unwrap()).unwrap(), values);
        },
    );
}

/// SQLite writes a full-text index only at the commit. Kexat has no such index; here one has a damaged
/// list of its parts, so the insert succeeds and the commit gives the code for a damaged database.
#[test]
fn a_commit_that_meets_damage_is_a_storage_error() {
    let place = Place::new("commit-damage");
    let mut database = place.create();
    database
        .read(|db| {
            // With this switch on, SQLite refuses a direct write to the tables of an index.
            db.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, false)?;
            db.execute_batch(
                "CREATE VIRTUAL TABLE made_up USING fts3(value);
                INSERT INTO made_up_segdir VALUES (0, 15, 0, 1, 1, NULL)",
            )
        })
        .unwrap();
    let insert = "INSERT INTO made_up VALUES ('made up')";
    let code = database.read(|db| {
        db.execute_batch("BEGIN IMMEDIATE")?;
        db.execute_batch(insert)?;
        Ok(db.execute_batch("COMMIT").unwrap_err().sqlite_error_code())
    });
    assert_eq!(code, Ok(Some(ErrorCode::DatabaseCorrupt)));

    let result = database.write(|db| db.execute_batch(insert).map_err(|e| failure(&e)));
    assert_eq!(result, Err(StoreError::Storage));
}

/// Each path leads to a good database, which SQLite itself would open.
#[test]
fn only_an_absolute_path_without_a_link_is_opened() {
    let place = Place::new("path");
    place.create().close().unwrap();
    let file = place.file();
    let file = file.to_str().unwrap();
    let relative = format!("{}{file}", "../".repeat(50));
    assert!(Path::new(&relative).exists());
    let link = format!("{file}.link");
    symlink(file, &link).unwrap();
    for path in [format!("file:{file}"), relative, link] {
        let result = Database::connect(Path::new(&path), &secret(&KEY)).err();
        assert_eq!(result, Some(StoreError::Storage), "{path}");
    }
    assert!(place.open().is_ok());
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
        let result = key_text(&secret(&vec![7; length])).err();
        assert_eq!(result, Some(StoreError::Storage), "{length}");
    }
    let text = key_text(&secret(&KEY)).unwrap();
    let digits: String = KEY.iter().map(|byte| format!("{byte:02x}")).collect();
    assert!(text.expose() == format!("x'{digits}'").as_bytes());
}
