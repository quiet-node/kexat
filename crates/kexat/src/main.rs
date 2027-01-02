#![forbid(unsafe_code)]
//! `kexat` of version 0.0.1 and its six commands, `kexat setup`, `kexat add`, `kexat list`, `kexat get`,
//! `kexat change` and `kexat delete` (ADR 0059, amendment of 2026-12-31). It never opens the vault: it starts `kexatd` and asks it over the
//! socket in the folder of Kexat.

mod add;
mod client;
mod daemon;
mod edit;
mod get;
mod hidden;
mod list;
mod problem;
mod visible;

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::ExitCode;
use std::{env, fs};

use kexat_ipc::message::VaultState;
use kexat_ipc::place::{NoSocketPath, socket_path};
use kexat_ipc::stream::FRAME_TIME;
use kexat_sys::{belongs_to_me, forbid_core_dumps};

use crate::add::Add;
use crate::hidden::Entry;
use crate::problem::Problem;

/// What a person reads after a setup that is done.
const READY: &str = "Your vault is ready. Save made-up secrets only.";

/// What a person reads after a login that is saved.
const SAVED: &str = "The login is saved.";

/// What the words after `kexat` ask for.
#[derive(Debug, Eq, PartialEq)]
enum Command {
    /// Make the vault.
    Setup,
    /// Save a login.
    Add(Add),
    /// Show the saved logins.
    List,
    /// Show one login with its password.
    Get(get::Words),
    /// Replace the password of one login.
    Change(get::Words),
    /// Delete one login.
    Delete(get::Words),
}

/// Runs the command, and turns its result into a sentence and an exit code.
fn main() -> ExitCode {
    match run(env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            // Nobody is left to tell when this fails as well. The exit code still says it.
            let _ = writeln!(io::stderr(), "{}", problem.sentence());
            ExitCode::from(problem.exit_code())
        }
    }
}

/// Does what the words after `kexat` ask for, and tells the person so.
///
/// # Errors
///
/// The problem of the words or of the command.
fn run(words: impl Iterator<Item = OsString>) -> Result<(), Problem> {
    let done = match command(words)? {
        Command::Setup => setup().map(|()| READY),
        Command::Add(what) => add::add(what).map(|()| SAVED),
        Command::List => return list::list(),
        Command::Get(words) => return get::get(&words),
        Command::Change(words) => return edit::change(&words),
        Command::Delete(words) => return edit::delete(&words),
    }?;
    // What was asked for is done also when nobody can read this, so the exit code stays 0.
    let _ = writeln!(io::stdout(), "{done}");
    Ok(())
}

/// Reads the words after `kexat`.
///
/// # Errors
///
/// [`Problem::Usage`] for words that are no command.
fn command(mut words: impl Iterator<Item = OsString>) -> Result<Command, Problem> {
    match words.next().as_deref().and_then(OsStr::to_str) {
        Some("setup") if words.next().is_none() => Ok(Command::Setup),
        Some("list") if words.next().is_none() => Ok(Command::List),
        Some("add") => add::options(words).map(Command::Add),
        Some("get") => get::Words::read(words).map(Command::Get),
        Some("change") => get::Words::read(words).map(Command::Change),
        Some("delete") => get::Words::read(words).map(Command::Delete),
        _ => Err(Problem::Usage),
    }
}

/// Makes the vault. Whatever keeps it from being made is found before a person types anything, as far as it
/// can be known by then (ADR 0060, amendment "the master password in the messages of 0.0.1", point 9).
///
/// # Errors
///
/// The reason why no vault was made, and [`Problem::AnswerLost`] and [`Problem::Unknown`].
fn setup() -> Result<(), Problem> {
    let terminal = hidden::terminal()?;
    forbid_core_dumps().map_err(|_| Problem::SystemRefused)?;
    let (home, socket) = place()?;
    let stream = match daemon::reach(&home, &socket)? {
        (stream, VaultState::Uninitialized) => stream,
        (_, VaultState::Locked) => return Err(Problem::VaultExists),
        (_, VaultState::Degraded(fault)) => return Err(Problem::of(fault)),
    };
    match ask_and_set_up(stream, &terminal) {
        // No `kexatd` is started any more (ADR 0045, amendment of 2027-01-01 on the input of a password,
        // point 2). The next command starts one and shows the state.
        Err(Problem::NoAnswer) => {
            let state = client::connect(&socket, FRAME_TIME)
                .and_then(|answer| answer.map(|(_, state)| state).ok_or(Problem::NoAnswer));
            Err(after_lost_answer(state))
        }
        result => result,
    }
}

/// Asks for the master password of the new vault and has the vault made. Both entries are wiped when this
/// returns.
///
/// # Errors
///
/// Those of [`Entry::ask_twice`], [`Entry::password`] and [`client::setup`].
fn ask_and_set_up(stream: UnixStream, terminal: &File) -> Result<(), Problem> {
    let [first, again] = Entry::ask_twice(terminal)?;
    client::setup(stream, FRAME_TIME, &first.password()?, &again.password()?)
}

/// Gets this process ready for a secret and returns a connection to a `kexatd` that has a vault. It comes
/// before the first byte of a password, so that a `kexatd` that is started here can inherit none (ADR 0045,
/// amendment of 2027-01-01, points 1 and 2). The connection stays open while a password is read, so `kexatd`
/// is never started afterwards.
///
/// # Errors
///
/// [`Problem::SystemRefused`] if core dumps cannot be forbidden, those of [`place`] and [`daemon::reach`],
/// and the reason why no vault can be opened.
fn ready_vault() -> Result<UnixStream, Problem> {
    forbid_core_dumps().map_err(|_| Problem::SystemRefused)?;
    let (home, socket) = place()?;
    match daemon::reach(&home, &socket)? {
        (stream, VaultState::Locked) => Ok(stream),
        (_, VaultState::Uninitialized) => Err(Problem::NoVault),
        (_, VaultState::Degraded(fault)) => Err(Problem::of(fault)),
    }
}

/// The home folder and the path of the socket.
///
/// # Errors
///
/// Those of [`home`]. [`Problem::NoPlace`] and [`Problem::LongPath`] if there can be no socket.
fn place() -> Result<(PathBuf, PathBuf), Problem> {
    let home = home(env::var_os("HOME"))?;
    let socket = socket_path(&home).map_err(|error| match error {
        NoSocketPath::NoFolder => Problem::NoPlace,
        NoSocketPath::TooLong => Problem::LongPath,
    })?;
    Ok((home, socket))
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
        Ok(VaultState::Locked) => Problem::AnswerLost,
        Ok(VaultState::Uninitialized) => Problem::NotReady,
        Ok(VaultState::Degraded(fault)) => Problem::of(fault),
        Err(_) => Problem::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use kexat_ipc::message::Fault;

    use super::*;

    /// The command of these words.
    fn read(words: &[&str]) -> Result<Command, Problem> {
        command(words.iter().map(OsString::from))
    }

    #[test]
    fn only_the_six_words_are_commands() {
        assert_eq!(read(&["setup"]), Ok(Command::Setup));
        assert!(matches!(read(&["add"]), Ok(Command::Add(_))));
        assert_eq!(read(&["list"]), Ok(Command::List));
        assert!(matches!(read(&["get", "made up"]), Ok(Command::Get(_))));
        assert!(matches!(
            read(&["change", "made up", ""]),
            Ok(Command::Change(_))
        ));
        assert!(matches!(
            read(&["delete", "made up"]),
            Ok(Command::Delete(_))
        ));
        let others: [&[&str]; 19] = [
            &["change"],
            &["change", "made up", "me", "me"],
            &["delete"],
            &["delete", "made up", "me", "--force"],
            &["get"],
            &["get", "made up", "me", "me"],
            &[],
            &[""],
            &["Setup"],
            &["setup "],
            &["--help"],
            &["setup", ""],
            &["setup", "setup"],
            &["start"],
            &["add", "setup"],
            &["setup", "add"],
            &["List"],
            &["list", ""],
            &["list", "--json"],
        ];
        for words in others {
            assert_eq!(read(words), Err(Problem::Usage), "{words:?}");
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
            (Ok(VaultState::Locked), Problem::AnswerLost),
            (Ok(VaultState::Uninitialized), Problem::NotReady),
            (Ok(VaultState::Degraded(fault)), Problem::Damaged),
            (Err(Problem::Folder), Problem::Unknown),
        ] {
            assert_eq!(after_lost_answer(state), problem);
        }
    }
}
