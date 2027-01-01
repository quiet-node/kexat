//! The start of `kexatd` in the background (ADR 0059, amendment of 2026-12-31, item 3).

use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use std::{env, io, thread};

use kexat_ipc::message::VaultState;
use kexat_ipc::place::{EXIT_FOLDER, EXIT_RUNNING};
use kexat_ipc::stream::FRAME_TIME;
use kexat_sys::monotonic_now;

use crate::client::connect;
use crate::problem::Problem;

/// The pause between two tries.
const PAUSE: Duration = Duration::from_millis(50);

/// Returns a connection to `kexatd` after its hello, with the state of the vault. It starts `kexatd` if
/// nobody listens. One limit covers the start, every try and the hello.
///
/// # Errors
///
/// The reason why there is no connection. A `kexatd` that this call started is ended then, so that none
/// stays behind that holds the folder and does not answer.
pub(crate) fn reach(home: &Path, socket: &Path) -> Result<(UnixStream, VaultState), Problem> {
    let mut child = None;
    let answer = first_answer(home, socket, &mut child);
    if let (Err(_), Some(child)) = (&answer, &mut child) {
        // Both calls fail only for a process that is gone already.
        let _ = child.kill();
        let _ = child.wait();
    }
    answer
}

/// Tries to connect until an answer comes, the started `kexatd` ends or the time is over. The process
/// that it started last is left in `child`.
///
/// A connection without an answer is tried again: a `kexatd` that is ending, or that has as many
/// connections as it takes, closes a new one without a byte, and nothing was asked of it yet.
fn first_answer(
    home: &Path,
    socket: &Path,
    child: &mut Option<Child>,
) -> Result<(UnixStream, VaultState), Problem> {
    // An error of the clock ends the wait, as `monotonic_now` asks.
    let now = || monotonic_now().map_err(|_| Problem::NoAnswer);
    let end = now()?.checked_add(FRAME_TIME).ok_or(Problem::NoAnswer)?;
    loop {
        let left = end.checked_sub(now()?).ok_or(Problem::NoAnswer)?;
        match connect(socket, left) {
            Ok(Some(answer)) => return Ok(answer),
            Ok(None) if child.is_none() => *child = Some(start(home)?),
            Ok(None) | Err(Problem::NoAnswer) => {}
            Err(problem) => return Err(problem),
        }
        thread::sleep(PAUSE);
        if let Some(process) = child
            && let Some(status) = process.try_wait().map_err(|_| Problem::NotStarted)?
        {
            after_end(status.code())?;
            // Another `kexatd` has the folder. If that one is ending, the next round starts a new one.
            *child = None;
        }
    }
}

/// What the exit code of a `kexatd` that ended before its first answer means: `Ok` if another one has
/// the folder, which is the one to ask then.
fn after_end(code: Option<i32>) -> Result<(), Problem> {
    match code.and_then(|code| u8::try_from(code).ok()) {
        Some(EXIT_RUNNING) => Ok(()),
        Some(EXIT_FOLDER) => Err(Problem::Folder),
        _ => Err(Problem::NotStarted),
    }
}

/// Starts the `kexatd` that lies beside this program.
fn start(home: &Path) -> Result<Child, Problem> {
    let program = env::current_exe().and_then(|own| beside(&own));
    spawn(&program.map_err(|_| Problem::NotStarted)?, home)
}

/// The path of `kexatd` in the folder of the program file `own`, never in that of a link to it and never
/// one that `PATH` names.
fn beside(own: &Path) -> io::Result<PathBuf> {
    Ok(own.canonicalize()?.with_file_name("kexatd"))
}

/// Starts `program`, an absolute path, with `HOME` as its whole environment and with no input or output.
/// A process group of its own keeps Ctrl-C in the terminal away from it.
///
/// For these settings the standard library of Rust 1.100.1 calls `posix_spawnp` on macOS and does not
/// fork (`library/std/src/sys/process/unix/unix.rs`, read on 2027-01-01). This program never holds a
/// secret buffer, so the process that it starts could not inherit one in any case (ADR 0045, amendment
/// of 2026-12-31 on the limits of the secret buffer, point 1).
fn spawn(program: &Path, home: &Path) -> Result<Child, Problem> {
    Command::new(program)
        .env_clear()
        .env("HOME", home)
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => Problem::NoProgram,
            _ => Problem::NotStarted,
        })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::{fs, process};

    use super::*;

    /// An end by a signal has no code.
    #[test]
    fn the_exit_code_tells_what_to_do_next() {
        assert_eq!(after_end(Some(3)), Ok(()));
        assert_eq!(after_end(Some(4)), Err(Problem::Folder));
        for code in [Some(0), Some(1), Some(2), Some(101), Some(259), None] {
            assert_eq!(after_end(code), Err(Problem::NotStarted), "{code:?}");
        }
    }

    #[test]
    fn the_program_is_the_one_beside_the_file_and_not_beside_a_link() {
        let folder = env::temp_dir().join(format!("kexat-beside-{}", process::id()));
        let (real, other) = (folder.join("real"), folder.join("other"));
        fs::create_dir_all(&real).unwrap();
        fs::create_dir_all(&other).unwrap();
        fs::write(real.join("kexat"), "").unwrap();
        fs::write(other.join("kexatd"), "").unwrap();
        symlink(real.join("kexat"), other.join("kexat")).unwrap();
        let found = beside(&other.join("kexat")).unwrap();
        let expected = real.canonicalize().unwrap().join("kexatd");
        // `kexatd` itself is missing there, and no other one takes its place.
        let missing = spawn(&found, &folder).unwrap_err();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found, expected);
        assert_eq!(missing, Problem::NoProgram);
    }
}
