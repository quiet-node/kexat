//! The first start of SQLCipher holds every other request back until it is done (ADR 0013, item 2 of
//! the conditions for the pin, and the amendment "a failed first start of SQLCipher is final"). This
//! is a program of its own, because a process starts SQLCipher once.
#![cfg(test)]

use std::{env, fs, path::Path, thread, time::Duration};

use kexat_sys::sqlite_seam as seam;
use kexat_types::MasterPassword;

/// Make a vault, open it, and look for the function of SQL that only a complete start adds, on a
/// connection of this thread.
fn use_sqlcipher(vault: &Path) {
    // It is made up.
    let password = MasterPassword::new(b"made-up master password").unwrap();
    kexat_store::create(vault, &password).unwrap();
    let opened = kexat_store::open(vault, &password).unwrap();
    opened.store.vault().unwrap();
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    let is_there: bool = connection
        .query_one(
            "SELECT count(*) > 0 FROM pragma_function_list WHERE name = 'sqlcipher_export'",
            (),
            |row| row.get(0),
        )
        .unwrap();
    assert!(is_there);
}

/// Several threads ask while the one call is held back. None gets anything before it has returned,
/// and all work after it.
#[test]
fn every_request_waits_for_the_one_start() {
    let folder = fs::canonicalize(env::temp_dir()).unwrap();
    let folder = folder.join(format!("kexat-held-start-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    seam::hold();
    thread::scope(|scope| {
        let requests: Vec<_> = (0..4)
            .map(|number| folder.join(format!("vault-{number}")))
            .map(|vault| scope.spawn(move || use_sqlcipher(&vault)))
            .collect();
        seam::wait_for_call();
        // Time for a request that does not wait to start SQLite by itself.
        thread::sleep(Duration::from_millis(500));
        let is_early = requests.iter().any(|request| request.is_finished());
        let entries = fs::read_dir(&folder).unwrap().count();
        // Before the checks, because a held thread would keep a failed test from its end.
        seam::release();
        assert!(!is_early);
        assert_eq!(entries, 0);
        for request in requests {
            request.join().unwrap();
        }
    });
    use_sqlcipher(&folder.join("later"));
    assert_eq!(seam::calls(), 1);
    fs::remove_dir_all(&folder).unwrap();
}
