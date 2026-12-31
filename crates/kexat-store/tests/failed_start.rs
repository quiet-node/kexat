//! A failed start of SQLCipher is final for the process (ADR 0013, amendment of 2026-12-26).
#![cfg(test)]

use std::{env, fs, path::Path, process::Command, thread};

use kexat_store::{StoreError, VaultRow};
use kexat_sys::{SecretBuf, sqlite_seam as seam};
use kexat_types::{KeyEpoch, VaultId};

const CASE: &str = "KEXAT_TEST_START_RESULT";

/// Never runs, because the start comes before any key.
fn derive(_: &SecretBuf, _: VaultId) -> Result<SecretBuf, StoreError> {
    panic!("a key was in use before SQLCipher had started")
}

fn request(folder: &Path) -> [Option<StoreError>; 2] {
    let vault = VaultRow {
        vault_id: VaultId::from_bytes([0x11; 16]).unwrap(),
        key_epoch: KeyEpoch::FIRST,
    };
    let key = SecretBuf::new(32).unwrap();
    [
        kexat_store::open(folder, derive).err(),
        kexat_store::create(folder, vault, &key, derive).err(),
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
            assert_eq!(request.join().unwrap(), [Some(StoreError::NotStarted); 2]);
        }
    });
    assert_eq!(request(&folder), [Some(StoreError::NotStarted); 2]);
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
        assert!(output.status.success(), "result {result}: {output:?}");
    }
}
