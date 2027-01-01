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
use kexat_ipc::place::{NoSocketPath, socket_path};
use kexat_ipc::stream::FRAME_TIME;
use kexat_sys::belongs_to_me;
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
            // The vault is there also when nobody can read this, so the exit code stays 0.
            let _ = writeln!(io::stdout(), "{READY}");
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

/// Makes the vault.
fn setup() -> Result<(), Problem> {
    let home = home(env::var_os("HOME"))?;
    let socket = socket_path(&home).map_err(|error| match error {
        NoSocketPath::NoFolder => Problem::NoPlace,
        NoSocketPath::TooLong => Problem::LongPath,
    })?;
    let (stream, _) = daemon::reach(&home, &socket)?;
    match client::setup(stream, FRAME_TIME) {
        Err(Problem::NoAnswer) => {
            let state = daemon::reach(&home, &socket).map(|(_, state)| state);
            Err(after_lost_answer(state))
        }
        result => result,
    }
}

/// The home folder. A link in its path stays here: `kexatd` gets the same path, and both follow the links
/// with `kexat_ipc::place::folder`.
///
/// # Errors
///
/// [`Problem::NoHome`] when `variable` names no folder by an absolute path. [`Problem::OthersHome`] when
/// the folder belongs to another user: `sudo` of macOS keeps `HOME`, and the vault in the folder of a
/// person would then belong to root.
fn home(variable: Option<OsString>) -> Result<PathBuf, Problem> {
    let home = variable
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or(Problem::NoHome)?;
    let found = fs::metadata(&home).map_err(|_| Problem::NoHome)?;
    if belongs_to_me(&found) {
        Ok(home)
    } else {
        Err(Problem::OthersHome)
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

    /// The root folder belongs to root, and no test runs as root.
    #[test]
    fn only_an_own_folder_is_the_home_folder() {
        let own = fs::canonicalize(env::current_dir().unwrap()).unwrap();
        assert_eq!(home(Some(own.clone().into())), Ok(own));
        assert_eq!(home(Some("/".into())), Err(Problem::OthersHome));
        for no_home in [
            None,
            Some("".into()),
            Some("src".into()),
            Some("/none".into()),
        ] {
            assert_eq!(home(no_home), Err(Problem::NoHome));
        }
    }

    #[test]
    fn a_lost_answer_is_never_a_success() {
        let fault = Fault::new(5, 0).unwrap();
        for (state, problem) in [
            (Ok(VaultState::Unlocked), Problem::AnswerLost),
            (Ok(VaultState::Uninitialized), Problem::NotReady),
            (Ok(VaultState::Degraded(fault)), Problem::Damaged),
            (Err(Problem::Folder), Problem::Unknown),
        ] {
            assert_eq!(after_lost_answer(state), problem);
        }
    }
}
