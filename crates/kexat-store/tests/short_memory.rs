//! The first start of the real SQLCipher with each of its memory requests refused in turn (ADR 0013,
//! amendment "a failed first start of SQLCipher is final", point 5). Each start has a process of its
//! own, because a failure is final for the process.
#![cfg(test)]

use std::{
    env, fs,
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
};

use kexat_store::StoreError;
use kexat_sys::{kexat_sqlite_test_allocator as allocator, start_sqlite};
use kexat_types::MasterPassword;

/// The number of the refused request, only set for a process that a test here has started.
const REFUSED: &str = "KEXAT_TEST_REFUSED_REQUEST";
/// The folder of that process.
const FOLDER: &str = "KEXAT_TEST_FOLDER";
/// The signal of `abort`, with which the layer ends the process at a request after a failed start.
const SIGABRT: i32 = 6;

/// In a process that a test here has started, put the layer on the allocator of
/// SQLite, before anything here uses SQLite, and give the folder. Else nothing.
fn set_up() -> Option<PathBuf> {
    let refused = env::var(REFUSED).ok()?;
    assert!(allocator::install(refused.parse().unwrap()));
    Some(env::var_os(FOLDER).unwrap().into())
}

/// Run one of the cases below in a process of its own.
fn run(case: &str, refused: usize, folder: &Path) -> Output {
    Command::new(env::current_exe().unwrap())
        .args(["--exact", case])
        .env(REFUSED, refused.to_string())
        .env(FOLDER, folder)
        .output()
        .unwrap()
}

/// Run a case that has to succeed, and give back its report. A wrong name would leave none.
fn report(case: &str, refused: usize, folder: &Path) -> String {
    fs::create_dir(folder).unwrap();
    let output = run(case, refused, folder);
    assert!(output.status.success(), "request {refused}: {output:?}");
    fs::read_to_string(folder.join("report")).unwrap()
}

/// Case: how many requests an undisturbed start makes.
#[test]
fn case_undisturbed() {
    let Some(folder) = set_up() else {
        return;
    };
    assert!(start_sqlite());
    fs::write(folder.join("report"), allocator::requests().to_string()).unwrap();
}

/// Case: make a vault and open it, and after a refusal again from several threads. After a failed
/// start every answer is that failure, and the layer ends the process at any further request.
/// After a start that SQLCipher reports as good, the check of `sqlcipher_export()` decides: the vault
/// works, or no request ever gets one.
#[test]
fn case_one_refused() {
    let Some(folder) = set_up() else {
        return;
    };
    let vault = folder.join("vault");
    // It is made up.
    let typed = b"made-up master password";
    let first = kexat_store::create(&vault, &MasterPassword::new(typed).unwrap()).err();
    let is_mask = allocator::refused_the_shield_mask();
    let ask = || {
        let password = MasterPassword::new(typed).unwrap();
        [
            kexat_store::create(&vault, &password).err(),
            kexat_store::open(&vault, &password).err(),
        ]
    };
    let expected = match first {
        None => [Some(StoreError::Exists), None],
        Some(StoreError::NotStarted | StoreError::Guard) => [first; 2],
        Some(other) => panic!("{other:?}"),
    };
    assert_eq!(ask(), expected);
    // Several programs on one good vault are the matter of other tests.
    let threads = if first.is_some() { 4 } else { 0 };
    thread::scope(|scope| {
        let others: Vec<_> = (0..threads).map(|_| scope.spawn(ask)).collect();
        for other in others {
            assert_eq!(other.join().unwrap(), expected);
        }
    });
    assert_eq!(vault.exists(), first.is_none());
    fs::write(folder.join("report"), format!("{first:?} {is_mask}")).unwrap();
}

/// Case: start SQLite a second time after a failure, which no code of Kexat does.
#[test]
fn case_second_start() {
    if set_up().is_some() {
        assert!(!start_sqlite());
        let _ = start_sqlite();
    }
}

#[test]
fn every_refused_request_ends_in_a_refusal_or_a_whole_start() {
    let folder = fs::canonicalize(env::temp_dir()).unwrap();
    let folder = folder.join(format!("kexat-short-memory-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();

    let requests = report("case_undisturbed", 0, &folder.join("undisturbed"));
    let requests: usize = requests.parse().unwrap();
    let reports: Vec<_> = (1..=requests)
        .map(|n| report("case_one_refused", n, &folder.join(n.to_string())))
        .collect();
    // A smaller private heap is enough, and without the registration of its function a start that
    // SQLCipher calls good does not count.
    for outcome in ["None false", "Some(Guard) false"] {
        assert!(
            reports.iter().any(|report| report == outcome),
            "{reports:?}"
        );
    }
    // The failure that leaves a freed record behind was among them.
    let (mask, _) = (1..)
        .zip(&reports)
        .find(|(_, report)| *report == "Some(NotStarted) true")
        .unwrap();

    // The layer notices a second start, so the runs above show that there was none.
    let output = run("case_second_start", mask, &folder);
    assert_eq!(output.status.signal(), Some(SIGABRT), "{output:?}");
    fs::remove_dir_all(&folder).unwrap();
}
