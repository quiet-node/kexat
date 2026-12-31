//! The start of `kexatd` in the background.

use std::env;
use std::fs::{self, TryLockError};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;

use kexat_ipc::{Deadline, EXIT_FOLDER, EXIT_RUNNING, FRAME_TIME, RUN_FOLDER, SOCKET, lock_folder};
use kexat_sys::{NotPrivate, PrivateKind, open_private};

use crate::client::{Client, PAUSE};
use crate::problem::Problem;

/// Starts the `kexatd` that lies beside this program and waits until it answers. Another one that is
/// ending holds the lock a moment longer, so this tries again for a while.
///
/// # Errors
///
/// The reason why it does not answer.
pub(crate) fn start(home: &Path, folder: &Path) -> Result<Client, Problem> {
    let deadline = Deadline::after(FRAME_TIME);
    loop {
        match start_once(home, folder) {
            Err(Problem::Held) if deadline.left().is_ok() => thread::sleep(PAUSE),
            other => return other,
        }
    }
}

/// Ends the `kexatd` that uses the trial folder, whether it answers or not. Returns whether there was
/// one.
///
/// # Errors
///
/// The problem of the folder, and [`Problem::NotEnded`] if the process holds its lock for too long.
pub(crate) fn stop(folder: &Path) -> Result<bool, Problem> {
    let asked = match Client::connect(folder) {
        Ok(client) => client.stop().is_ok(),
        Err(problem @ (Problem::NoFolder | Problem::OpenFolder)) => return Err(problem),
        Err(_) => false,
    };
    let mut was_there = asked;
    let deadline = Deadline::after(FRAME_TIME);
    loop {
        // The lock tells the truth where the socket is gone or does not answer.
        match lock_folder(folder) {
            Ok(_) => return Ok(was_there),
            Err(TryLockError::WouldBlock) if deadline.left().is_ok() => {}
            Err(TryLockError::WouldBlock) => return Err(Problem::NotEnded),
            Err(TryLockError::Error(_)) => return Err(Problem::OpenFolder),
        }
        was_there = true;
        if !asked {
            // A `kexatd` whose socket is gone closes its vault and ends. It may be gone already.
            let _ = fs::remove_file(folder.join(RUN_FOLDER).join(SOCKET));
        }
        thread::sleep(PAUSE);
    }
}

/// Starts one process. When it does not answer, it is ended.
fn start_once(home: &Path, folder: &Path) -> Result<Client, Problem> {
    let program = env::current_exe().and_then(|own| own.canonicalize());
    let program = program.map_err(|_| Problem::NotStarted)?;
    // A process group of its own keeps Ctrl-C and the end of the terminal away from it.
    let process = Command::new(program.with_file_name("kexatd"))
        .env_clear()
        .env("HOME", home)
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    let mut process = process.map_err(|_| Problem::NotStarted)?;
    let answer = first_answer(&mut process, folder);
    if answer.is_err() {
        // Both fail only for a process that is gone already.
        let _ = process.kill();
        let _ = process.wait();
    }
    answer
}

/// Waits for the first answer or the end of the process.
fn first_answer(process: &mut Child, folder: &Path) -> Result<Client, Problem> {
    let deadline = Deadline::after(FRAME_TIME);
    while deadline.left().is_ok() {
        match Client::connect(folder) {
            Err(Problem::NotRunning) => {}
            other => return other,
        }
        if let Some(status) = process.try_wait().map_err(|_| Problem::NotStarted)? {
            let code = status.code().and_then(|code| u8::try_from(code).ok());
            return Err(match code {
                Some(EXIT_RUNNING) => Problem::Held,
                Some(EXIT_FOLDER) => {
                    match open_private(&folder.join(RUN_FOLDER), PrivateKind::Folder) {
                        Ok(_) | Err(NotPrivate::Missing) => Problem::FolderNotUsable,
                        Err(_) => Problem::OpenRunFolder,
                    }
                }
                _ => Problem::NotStarted,
            });
        }
        thread::sleep(PAUSE);
    }
    Err(Problem::NotStarted)
}
