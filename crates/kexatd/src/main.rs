//! `kexatd`, the one program that opens the vault (ADR 0059, amendment of 2026-12-31, item 3). `kexat`
//! starts it in the background and talks to it over one local socket. It takes no argument, prints
//! nothing, writes no log, and says only by its exit code why it did not start.
//!
//! The first thread owns the vault. A second one accepts connections, and each connection has a thread
//! of its own (ADR 0055).

#![forbid(unsafe_code)]

mod connection;
mod run_folder;
mod vault;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::sync_channel;
use std::{env, fs, panic, process, thread};

use kexat_ipc::place::{EXIT_FOLDER, FOLDER};

use crate::connection::{MOST_CONNECTIONS, accept_all};
use crate::vault::VAULT_FOLDER;

/// The exit code of a start that failed for a reason without a code of its own.
const EXIT_OTHER: u8 = 1;

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => ExitCode::from(code),
    }
}

/// Makes the socket, opens the vault and serves it until the process is ended from outside.
///
/// # Errors
///
/// The exit code of a start that failed.
fn start() -> Result<(), u8> {
    // First of all, and before the abort on a panic, which would write one: a core dump on the disk would
    // hold the keys.
    kexat_sys::forbid_core_dumps().map_err(|_| EXIT_OTHER)?;
    abort_on_panic();
    let home = home(env::var_os("HOME"))?;
    // The lock has to last as long as the process, so it stays in this function.
    let (listener, _lock) = run_folder::open(&home)?;
    let (jobs, inbox) = sync_channel(MOST_CONNECTIONS);
    thread::Builder::new()
        .spawn(move || accept_all(&listener, &jobs))
        .map_err(|_| EXIT_OTHER)?;
    // A peer that connects before the vault is open waits for its answer.
    vault::run(&home.join(FOLDER).join(VAULT_FOLDER), &inbox);
    Ok(())
}

/// Ends the whole process at a panic in any thread (ADR 0055, item 9), in every build and without a word:
/// the text of a panic can hold what must not be printed.
fn abort_on_panic() {
    panic::set_hook(Box::new(|_| process::abort()));
}

/// The home folder without a link in its path. The links are followed once, so that the lock, the socket
/// and the vault stay in one folder when a link changes.
///
/// # Errors
///
/// [`EXIT_OTHER`] when `HOME` is missing or not absolute: a folder that depends on where the process was
/// started is not taken. [`EXIT_FOLDER`] when there is no such folder.
fn home(variable: Option<OsString>) -> Result<PathBuf, u8> {
    let path = variable
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    fs::canonicalize(path.ok_or(EXIT_OTHER)?).map_err(|_| EXIT_FOLDER)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;

    use super::*;
    use crate::run_folder::tests::Home;

    /// Tells a copy of this test program to panic.
    const PANIC: &str = "KEXATD_TEST_PANIC";

    #[test]
    fn a_panic_in_a_second_thread_ends_the_process_without_its_text() {
        if env::var_os(PANIC).is_some() {
            abort_on_panic();
            let _ = thread::spawn(|| panic!("made-up value")).join();
            // Not reached, since the whole process is gone.
            process::exit(0);
        }
        let ended = Command::new(env::current_exe().unwrap())
            .arg("--exact")
            .arg("tests::a_panic_in_a_second_thread_ends_the_process_without_its_text")
            .arg("--nocapture")
            .env(PANIC, "1")
            .output()
            .unwrap();
        // The number of SIGABRT.
        assert_eq!(ended.status.signal(), Some(6));
        let printed = [ended.stdout, ended.stderr].concat();
        assert!(!String::from_utf8_lossy(&printed).contains("made-up"));
    }

    #[test]
    fn the_home_folder_is_absolute_and_has_no_link_in_its_path() {
        for path in [None, Some(""), Some("."), Some("home")] {
            assert_eq!(home(path.map(OsString::from)), Err(EXIT_OTHER), "{path:?}");
        }
        let place = Home::new("home");
        let link = place.0.join("link");
        assert_eq!(home(Some(link.clone().into())), Err(EXIT_FOLDER));
        symlink(place.folder().parent().unwrap(), &link).unwrap();
        let found = home(Some(link.into()));
        assert_eq!(found.as_deref(), Ok(place.folder().parent().unwrap()));
    }
}
