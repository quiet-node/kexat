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
use crate::vault::Held;

/// The exit code for every other reason not to start.
const EXIT_OTHER: u8 = 1;

fn main() -> ExitCode {
    // First of all, so that a panic ends the process at once and prints nothing (ADR 0055, item 9).
    panic::set_hook(Box::new(|_| process::abort()));
    match start() {
        Ok(never) => match never {},
        Err(code) => ExitCode::from(code),
    }
}

/// Opens the vault, serves it, and never returns once it does. The connection that asks for the end
/// ends the process.
fn start() -> Result<std::convert::Infallible, u8> {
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
    let listener = run_folder.listen().map_err(|_| EXIT_FOLDER)?;
    let vault = Held::open(&folder);
    let (jobs, inbox) = sync_channel(MOST_CONNECTIONS);
    let accept = move || listener.accept_all(&jobs);
    thread::Builder::new()
        .spawn(accept)
        .map_err(|_| EXIT_OTHER)?;
    vault::run(&folder, vault, &inbox);
    // The vault is closed. The connection that asked for it still sends its answer and then ends the
    // process. The lock is held until then.
    loop {
        thread::park();
    }
}
