//! A failed start of SQLCipher is final for the process (ADR 0013, amendment "a failed first start
//! of SQLCipher is final").
#![cfg(test)]

use std::{env, fs, path::Path, process::Command, thread};

use kexat_store::StoreError;
use kexat_sys::sqlite_seam as seam;
use kexat_types::MasterPassword;

const CASE: &str = "KEXAT_TEST_START_RESULT";

/// Look at the folder, which is no vault, open it, and make a new vault in it. None of them looks at the
/// folder or puts anything into it before SQLCipher has started.
fn request(folder: &Path) -> [Option<StoreError>; 3] {
    // It is made up.
    let password = MasterPassword::new(b"made-up master password").unwrap();
    [
        kexat_store::look(folder).err(),
        kexat_store::open(folder, &password).err(),
        kexat_store::create(&folder.join("vault"), &password).err(),
    ]
}

/// One start in a process of its own: several threads ask while the one call runs, and later ones
/// ask again.
#[test]
fn one_failed_start() {
    let Ok(result) = env::var(CASE) else {
        return;
    };
    seam::set_result(result.parse().unwrap());
    seam::hold();
    let folder = env::temp_dir().join(format!("kexat-start-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    thread::scope(|scope| {
        let requests: Vec<_> = (0..4).map(|_| scope.spawn(|| request(&folder))).collect();
        seam::wait_for_call();
        seam::release();
        for request in requests {
            assert_eq!(request.join().unwrap(), [Some(StoreError::NotStarted); 3]);
        }
    });
    assert_eq!(request(&folder), [Some(StoreError::NotStarted); 3]);
    assert_eq!(seam::calls(), 1);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    fs::remove_dir(&folder).unwrap();
}

/// Every primary error code of SQLite, the two codes of a step that count as no start either, and
/// a number that SQLite does not define.
#[test]
fn every_result_but_ok_is_a_failed_start() {
    for result in (1..=28).chain([100, 101, 12_345]) {
        let output = Command::new(env::current_exe().unwrap())
            .args(["--exact", "one_failed_start"])
            .env(CASE, result.to_string())
            .output()
            .unwrap();
        // A wrong name would run no test and succeed.
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && text.contains("1 passed"),
            "result {result}: {output:?}"
        );
    }
}
