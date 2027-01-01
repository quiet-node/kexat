#![forbid(unsafe_code)]
//! `kexat` of version 0.0.1 and its one command, `kexat setup` (ADR 0059, amendment of 2026-12-31). It
//! never opens the vault: it starts `kexatd` and asks it over the socket in the folder of Kexat.

mod client;
mod daemon;
mod problem;

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::{env, fs};

use kexat_ipc::message::VaultState;
use kexat_ipc::place::{PathTooLong, socket_path};
use kexat_ipc::stream::FRAME_TIME;
// Nothing of this crate is used here. It is linked for its check at compile time, which every program of
// Kexat has to pass (ADR 0045, amendment of 2026-12-27, item 7, rule 1).
use kexat_types as _;

use crate::problem::Problem;

/// What a person reads after a setup that is done.
const READY: &str = "Your vault is ready. Save made-up secrets only.";

/// Runs the command, and turns a problem into its sentence and its exit code.
fn main() -> ExitCode {
    let result = if is_setup(env::args_os().skip(1)) {
        setup()
    } else {
        Err(Problem::Usage)
    };
    match result {
        Ok(()) => {
            announce(&mut io::stdout(), &mut io::stderr());
            ExitCode::SUCCESS
        }
        Err(problem) => {
            // Nobody is left to tell when this fails as well. The exit code still says it.
            let _ = writeln!(io::stderr(), "{}", problem.sentence());
            ExitCode::from(problem.exit_code())
        }
    }
}

/// Whether the words after `kexat` are the one command, with nothing after it.
fn is_setup(words: impl Iterator<Item = OsString>) -> bool {
    words.eq(["setup"])
}

/// Says that the vault is ready. If `output` is closed or full, the same sentence goes to `errors`, and
/// the exit code stays 0 in every case: it tells whether there is a vault, and a script that read a
/// failure here would take a vault that is there for a missing one.
fn announce(output: &mut impl Write, errors: &mut impl Write) {
    if writeln!(output, "{READY}")
        .and_then(|()| output.flush())
        .is_err()
    {
        let _ = writeln!(errors, "{READY}");
    }
}

/// Makes the vault.
fn setup() -> Result<(), Problem> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let home = home
        .filter(|home| home.is_absolute())
        .ok_or(Problem::NoHome)?;
    // `kexatd` resolves links in the same way, so both name the same socket.
    let home = fs::canonicalize(home).map_err(|_| Problem::NoHome)?;
    let socket = socket_path(&home).map_err(|PathTooLong| Problem::LongHome)?;
    let (stream, _) = daemon::reach(&home, &socket)?;
    match client::setup(stream, FRAME_TIME) {
        Err(Problem::NoAnswer) => {
            let state = daemon::reach(&home, &socket).map(|(_, state)| state);
            Err(after_lost_answer(state))
        }
        result => result,
    }
}

/// What can be said after the answer to setup was lost, from the state that `kexatd` gives on a new
/// connection. It is never a success: nobody knows whether the vault comes from this setup.
fn after_lost_answer(state: Result<VaultState, Problem>) -> Problem {
    match state {
        Ok(VaultState::Unlocked) => Problem::AnswerLost,
        Ok(VaultState::Uninitialized) => Problem::NotReady,
        Ok(VaultState::Degraded(fault)) => Problem::of(fault),
        Err(_) => Problem::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use kexat_ipc::message::Fault;

    use super::*;

    /// Whether these words are the command.
    fn read(words: &[&str]) -> bool {
        is_setup(words.iter().map(OsString::from))
    }

    #[test]
    fn only_the_one_word_is_the_command() {
        assert!(read(&["setup"]));
        let others: [&[&str]; 8] = [
            &[],
            &[""],
            &["Setup"],
            &["setup "],
            &["--help"],
            &["setup", ""],
            &["setup", "setup"],
            &["start"],
        ];
        for words in others {
            assert!(!read(words), "{words:?}");
        }
    }

    /// An output that takes nothing.
    struct Full;

    impl Write for Full {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::StorageFull.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_done_setup_is_said_once_and_without_a_false_alarm() {
        let expected = b"Your vault is ready. Save made-up secrets only.\n";
        let (mut output, mut errors) = (Vec::new(), Vec::new());
        announce(&mut output, &mut errors);
        assert_eq!((&output[..], &errors[..]), (&expected[..], &[][..]));
        announce(&mut Full, &mut errors);
        assert_eq!(errors, expected);
        announce(&mut Full, &mut Full);
    }

    #[test]
    fn a_lost_answer_is_never_a_success() {
        let fault = Fault::new(5, 0).unwrap();
        for (state, problem) in [
            (Ok(VaultState::Unlocked), Problem::AnswerLost),
            (Ok(VaultState::Uninitialized), Problem::NotReady),
            (Ok(VaultState::Degraded(fault)), Problem::Damaged),
            (Err(Problem::NoAnswer), Problem::Unknown),
            (Err(Problem::Folder), Problem::Unknown),
        ] {
            assert_eq!(after_lost_answer(state), problem);
        }
    }
}
