#![cfg(test)]
//! Throwaway proof: one open of SQLCipher with a made-up key. Every answer is printed before the first one that differs stops the test.

use std::{env, fs, path::Path, process};

use rusqlite::{Connection, OpenFlags, config::DbConfig, types::ValueRef};

/// Made up, protects nothing.
const KEY: &str = "PRAGMA key = \"x'00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff'\"";
/// Made up, the wrong key.
const OTHER: &str = "PRAGMA key = \"x'ff112233445566778899aabbccddeeff00112233445566778899aabbccddeeff'\"";
const MARKER: &str = "made-up-marker-5d1f0c";
#[cfg(target_os = "macos")]
const PROVIDER: &str = "commoncrypto";
#[cfg(not(target_os = "macos"))]
const PROVIDER: &str = "openssl";

fn ask(db: &Connection, sql: &str) -> String {
    let answer = db.query_one(sql, (), |row| {
        Ok(match row.get_ref(0)? {
            ValueRef::Integer(number) => number.to_string(),
            ValueRef::Text(text) => String::from_utf8_lossy(text).into_owned(),
            other => format!("{other:?}"),
        })
    });
    answer.unwrap_or_else(|error| format!("error: {error:?}"))
}

fn list(db: &Connection, sql: &str) -> Vec<String> {
    let mut statement = db.prepare(sql).unwrap();
    statement.query_map((), |row| row.get(0)).unwrap().map(Result::unwrap).collect()
}

#[derive(Default)]
struct Answers(Vec<String>);

impl Answers {
    fn note(&mut self, what: &str, got: &str, want: &str) {
        let good = got == want;
        eprintln!("{} {what}: {got}", if good { "same     " } else { "DIFFERENT" });
        if !good {
            self.0.push(format!("{what}: got {got}, expected {want}"));
        }
    }
}

fn open(path: &Path, key: Option<&str>, create: bool, answers: &mut Answers) -> Connection {
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let db = Connection::open_with_flags(path, flags).unwrap();
    db.execute_batch("PRAGMA cipher_memory_security = ON").unwrap();
    answers.note("cipher_memory_security", &ask(&db, "PRAGMA cipher_memory_security"), "1");
    answers.note("cipher_version", &ask(&db, "PRAGMA cipher_version"), "4.21.0 community");
    if let Some(key) = key {
        db.execute_batch(key).unwrap();
        answers.note("cipher_provider", &ask(&db, "PRAGMA cipher_provider"), PROVIDER);
        eprintln!("          cipher_provider_version: {}", ask(&db, "PRAGMA cipher_provider_version"));
    }
    db
}

fn settings(db: &Connection, answers: &mut Answers) {
    for (option, on) in [
        (DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true),
        (DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false),
        (DbConfig::SQLITE_DBCONFIG_DQS_DML, false),
        (DbConfig::SQLITE_DBCONFIG_DQS_DDL, false),
    ] {
        let _ = db.set_db_config(option, on);
        answers.note(&format!("{option:?}"), &format!("{:?}", db.db_config(option)), &format!("Ok({on})"));
    }
    for (name, value, want) in [("synchronous", "FULL", "2"), ("fullfsync", "ON", "1"), ("secure_delete", "ON", "1"), ("foreign_keys", "ON", "1"), ("journal_mode", "WAL", "wal")] {
        let _ = db.execute_batch(&format!("PRAGMA {name} = {value}"));
        answers.note(name, &ask(db, &format!("PRAGMA {name}")), want);
    }
}

fn holds_marker(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().any(|entry| {
        let bytes = fs::read(entry.unwrap().path()).unwrap();
        bytes.windows(MARKER.len()).any(|window| window == MARKER.as_bytes())
    })
}

fn save(db: &mut Connection, answers: &mut Answers) {
    let change = db.transaction().unwrap();
    change.execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, body TEXT NOT NULL) STRICT").unwrap();
    change.execute("INSERT INTO t (body) VALUES (?1)", (MARKER,)).unwrap();
    change.commit().unwrap();
    answers.note("the marker read back", &ask(db, "SELECT body FROM t"), MARKER);
}

#[test]
fn first_open() {
    let mut answers = Answers::default();
    let root = fs::canonicalize(env::temp_dir()).unwrap().join(format!("first-open-{}", process::id()));
    let (sealed, plain) = (root.join("sealed"), root.join("plain"));
    fs::create_dir_all(&sealed).unwrap();
    fs::create_dir_all(&plain).unwrap();
    let path = sealed.join("vault.db");

    let mut db = open(&path, Some(KEY), true, &mut answers);
    eprintln!("          sqlite_version: {}", ask(&db, "SELECT sqlite_version()"));
    let options = list(&db, "PRAGMA compile_options");
    eprintln!("          compile_options: {}", options.join(" "));
    for wanted in ["OMIT_LOAD_EXTENSION", "TEMP_STORE=3", "EXTRA_INIT=sqlcipher_extra_init", "EXTRA_INIT_MUTEXED=sqlcipher_extra_init", "HAS_CODEC", "THREADSAFE=1"] {
        answers.note(&format!("option {wanted}"), &options.iter().any(|option| option == wanted).to_string(), "true");
    }
    let modules = list(&db, "SELECT name FROM pragma_module_list ORDER BY name");
    eprintln!("          modules: {}", modules.join(" "));
    let functions = list(&db, "SELECT DISTINCT name FROM pragma_function_list ORDER BY name");
    for left_out in ["LOAD_EXTENSION", "FTS", "RTREE", "GEOPOLY", "DBSTAT"] {
        let found: Vec<_> = options.iter().filter(|option| option.contains(left_out) && !option.starts_with("OMIT_")).collect();
        answers.note(&format!("options with {left_out}"), &format!("{found:?}"), "[]");
        let small = left_out.to_lowercase();
        let found: Vec<_> = modules.iter().chain(&functions).filter(|name| name.contains(&small)).collect();
        answers.note(&format!("modules and functions with {left_out}"), &format!("{found:?}"), "[]");
    }
    answers.note("sqlcipher_export", &functions.iter().any(|name| name == "sqlcipher_export").to_string(), "true");

    settings(&db, &mut answers);
    answers.note("first read", &ask(&db, "SELECT count(*) FROM sqlite_schema"), "0");
    answers.note("cipher_status", &ask(&db, "PRAGMA cipher_status"), "1");
    save(&mut db, &mut answers);
    answers.note("marker in the files while open", &holds_marker(&sealed).to_string(), "false");
    db.close().unwrap();
    answers.note("marker in the files after the close", &holds_marker(&sealed).to_string(), "false");

    let db = open(&path, Some(KEY), false, &mut answers);
    settings(&db, &mut answers);
    answers.note("marker after a new open", &ask(&db, "SELECT body FROM t"), MARKER);
    answers.note("cipher_status after a new open", &ask(&db, "PRAGMA cipher_status"), "1");
    db.close().unwrap();

    // The control: the same steps without a key leave the marker readable.
    let mut db = open(&plain.join("control.db"), None, true, &mut answers);
    save(&mut db, &mut answers);
    db.close().unwrap();
    answers.note("marker in the control", &holds_marker(&plain).to_string(), "true");

    let good = fs::read(&path).unwrap();
    let mut changed = good.clone();
    changed[200] ^= 1;
    for (what, bytes, key) in [("the wrong key", &good, OTHER), ("one changed byte", &changed, KEY), ("no database", &vec![7_u8; 8192], KEY), ("an unencrypted file", &fs::read(plain.join("control.db")).unwrap(), KEY)] {
        let bad = root.join("bad.db");
        fs::write(&bad, bytes).unwrap();
        let db = open(&bad, Some(key), false, &mut answers);
        let read = ask(&db, "SELECT count(*) FROM sqlite_schema");
        eprintln!("          {what}: {read}; cipher_status {}", ask(&db, "PRAGMA cipher_status"));
        answers.note(&format!("{what} is refused"), &read.starts_with("error").to_string(), "true");
        drop(db);
        answers.note(&format!("{what} leaves the file as it was"), &(&fs::read(&bad).unwrap() == bytes).to_string(), "true");
        fs::remove_file(&bad).unwrap();
    }
    // An empty file is a new database for SQLite: this line only records what the status says.
    let empty = root.join("empty.db");
    fs::write(&empty, b"").unwrap();
    let db = open(&empty, Some(KEY), false, &mut answers);
    eprintln!("          an empty file: {}; cipher_status {}", ask(&db, "SELECT count(*) FROM sqlite_schema"), ask(&db, "PRAGMA cipher_status"));
    drop(db);
    fs::remove_dir_all(&root).unwrap();
    assert!(answers.0.is_empty(), "{:#?}", answers.0);
}
