//! The start of `kexatd` in the background.

use std::env;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use kexat_ipc::{Deadline, EXIT_FOLDER, EXIT_RUNNING, FRAME_TIME};

use crate::client::Client;
use crate::problem::Problem;

/// The pause between two looks at a `kexatd` that is starting.
const PAUSE: Duration = Duration::from_millis(50);

/// Starts the `kexatd` that lies beside this program and waits until it answers. When it does not, its
/// process is ended.
///
/// # Errors
///
/// The reason why it does not answer.
pub(crate) fn start(home: &Path, folder: &Path) -> Result<Client, Problem> {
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
                Some(EXIT_FOLDER) => Problem::FolderNotUsable,
                _ => Problem::NotStarted,
            });
        }
        thread::sleep(PAUSE);
    }
    Err(Problem::NotStarted)
}
