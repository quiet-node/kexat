//! `kexatd` of version 0.0.1: the one program that opens the vault (ADR 0059, amendment of
//! 2026-12-31). `kexat` starts it in the background and talks to it over one Unix socket. It takes no
//! argument, prints nothing and writes only inside the trial folder.
//!
//! The first thread owns the vault. One thread accepts connections, and each connection has a thread
//! of its own (ADR 0055).

#![forbid(unsafe_code)]

mod connection;
mod run_folder;
mod vault;

use std::process::ExitCode;
use std::sync::mpsc::sync_channel;
use std::{env, fs, panic, process, thread};

use kexat_ipc::{EXIT_FOLDER, EXIT_RUNNING, FOLDER};

use crate::run_folder::{MOST_CONNECTIONS, RunFolder, StartError};
use crate::vault::{Ended, Held};

/// The exit code for every other reason not to start.
const EXIT_OTHER: u8 = 1;

fn main() -> ExitCode {
    abort_on_panic();
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => ExitCode::from(code),
    }
}

/// Makes a panic in any thread end the whole process at once (ADR 0055, item 9). Nothing is printed,
/// since the text of a panic could hold something that must not be printed.
fn abort_on_panic() {
    panic::set_hook(Box::new(|_| process::abort()));
}

/// Opens the vault and serves it. It returns when nobody can reach the socket any more, with the vault
/// closed. The connection that asks for the end ends the process itself.
fn start() -> Result<(), u8> {
    // A memory image on the disk would hold the keys.
    kexat_sys::forbid_core_dumps().map_err(|_| EXIT_OTHER)?;
    let home = env::var_os("HOME").ok_or(EXIT_OTHER)?;
    // Links in the path are followed once, so that the lock, the socket and the vault stay in the same
    // folder when a link changes.
    let home = fs::canonicalize(home).map_err(|_| EXIT_FOLDER)?;
    let folder = home.join(FOLDER);
    let run_folder = RunFolder::open(&folder).map_err(|error| match error {
        StartError::Running => EXIT_RUNNING,
        StartError::Other => EXIT_FOLDER,
    })?;
    // First the socket, since this checks that the folder belongs to the user of this process. A
    // peer that connects now waits until the vault is open.
    let (listener, place) = run_folder.listen().map_err(|_| EXIT_FOLDER)?;
    let vault = Held::open(&folder);
    let (jobs, inbox) = sync_channel(MOST_CONNECTIONS);
    let accept = move || listener.accept_all(&jobs);
    thread::Builder::new()
        .spawn(accept)
        .map_err(|_| EXIT_OTHER)?;
    if vault::run(&folder, vault, &inbox, &place) == Ended::Unreachable {
        return Ok(());
    }
    // The vault is closed. The connection that asked for it still sends its answer and then ends the
    // process. The lock is held until then.
    loop {
        thread::park();
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;

    use super::*;

    /// Tells a copy of this test program to panic.
    const PANIC: &str = "KEXATD_TEST_PANIC";

    #[test]
    fn a_panic_in_a_second_thread_ends_the_process() {
        if env::var_os(PANIC).is_some() {
            abort_on_panic();
            let second = thread::spawn(|| panic!("made-up value"));
            assert!(second.join().is_err());
            // Not reached: the process is gone, this thread included.
            process::exit(0);
        }
        let ended = Command::new(env::current_exe().unwrap())
            .arg("--exact")
            .arg("tests::a_panic_in_a_second_thread_ends_the_process")
            .arg("--nocapture")
            .env(PANIC, "1")
            .output()
            .unwrap();
        assert_eq!(ended.status.signal(), Some(6));
        let printed = [ended.stdout, ended.stderr].concat();
        assert!(!String::from_utf8_lossy(&printed).contains("made-up"));
    }
}
