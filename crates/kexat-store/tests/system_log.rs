//! `kexat-store` leaves no line of SQLCipher in the system log of a Mac (ADR 0013, amendment of
//! 2026-12-31 "the checks at an open and the module `dbstat` accepted, and the log of SQLCipher is
//! switched off", point 3 of its part on the log).
#![cfg(test)]
#![cfg(target_os = "macos")]

use std::{
    env, fs,
    path::Path,
    process::{self, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use kexat_store::StoreError;
use kexat_types::MasterPassword;
use rusqlite::Connection;

const FOLDER: &str = "KEXAT_TEST_LOG_FOLDER";

/// What the system log holds of one process.
fn log_of(process: u32) -> String {
    let output = Command::new("/usr/bin/log")
        .args(["show", "--last", "10m", "--predicate"])
        .arg(format!("processIdentifier == {process}"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// A new database, an existing one, one with a wrong password and one with the key of another vault, in
/// a process of its own.
#[test]
fn the_opens_of_one_process() {
    let Ok(folder) = env::var(FOLDER) else {
        return;
    };
    let [first, second] = ["first", "second"].map(|name| Path::new(&folder).join(name));
    // Both are made up.
    let [password, wrong] = [&b"made-up master password"[..], b"another made-up password"]
        .map(|typed| MasterPassword::new(typed).unwrap());
    kexat_store::create(&first, &password).unwrap();
    kexat_store::create(&second, &password).unwrap();
    drop(kexat_store::open(&first, &password).unwrap());
    let refused = kexat_store::open(&first, &wrong).err();
    assert_eq!(refused, Some(StoreError::KeyNotOpened));
    fs::copy(second.join("vault.key"), first.join("vault.key")).unwrap();
    let refused = kexat_store::open(&first, &password).err();
    assert_eq!(refused, Some(StoreError::Damaged));
}

/// The line that this process makes SQLCipher write comes after all opens of the other one. When the
/// log shows it, it also shows what the other one wrote.
#[test]
fn an_open_writes_no_line_into_the_system_log() {
    let folder = fs::canonicalize(env::temp_dir()).unwrap();
    let folder = folder.join(format!("kexat-system-log-{}", process::id()));
    fs::create_dir(&folder).unwrap();
    let opens = Command::new(env::current_exe().unwrap())
        .args(["--exact", "the_opens_of_one_process"])
        .env(FOLDER, &folder)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let its_process = opens.id();
    let output = opens.wait_with_output().unwrap();
    // A wrong name would run no test and succeed.
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{output:?}"
    );

    assert!(kexat_sys::start_sqlite());
    let db = Connection::open(folder.join("second/vault.db")).unwrap();
    db.execute_batch("PRAGMA cipher_log = 'device'; PRAGMA cipher_log_level = WARN")
        .unwrap();
    db.key(None::<&str>, b"made-up wrong key", false).unwrap();
    let read = db.query_one("SELECT count(*) FROM sqlite_schema", (), |_| Ok(()));
    assert!(read.is_err());
    drop(db);
    fs::remove_dir_all(&folder).unwrap();

    // `log` itself can take longer than the limit, so one more look always follows it.
    let began = Instant::now();
    let mut is_last = false;
    while !log_of(process::id()).contains(" ERROR CORE ") {
        assert!(!is_last, "no control line");
        is_last = began.elapsed() > Duration::from_secs(120);
        thread::sleep(Duration::from_secs(1));
    }
    let log = log_of(its_process);
    for source in [" CORE ", " MEMORY ", " MUTEX ", " PROVIDER "] {
        assert!(!log.contains(source), "{log}");
    }
}
