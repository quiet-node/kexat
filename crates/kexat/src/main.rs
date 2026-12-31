//! `kexat` of version 0.0.1: the commands for the terminal (ADR 0059, amendment of 2026-12-31). It
//! never opens the vault. It starts `kexatd` and asks it over the socket in the trial folder.

#![forbid(unsafe_code)]

mod client;
mod daemon;
mod password;
mod problem;

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{self, DirBuilder};
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, panic};

use kexat_ipc::{Call, FOLDER, Kind, Reply, Row, Text, VAULT_FOLDER};
use kexat_types::{BorrowedSecret, ItemId};

use crate::client::Client;
use crate::problem::Problem;

/// One command with its words.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    /// `setup`
    Setup,
    /// `start`
    Start,
    /// `add NAME [--username NAME]`
    Add {
        /// The name of the login.
        name: Text,
        /// The username, which can be empty.
        username: Text,
    },
    /// `list`
    List,
    /// `get NAME-or-ID`
    Get(String),
    /// `stop`
    Stop,
}

fn main() -> ExitCode {
    // The text of a panic could hold something that must not be printed.
    panic::set_hook(Box::new(|_| {}));
    let words = env::args_os().skip(1).collect();
    match kexat_sys::forbid_core_dumps()
        .map_err(|_| Problem::System)
        .and_then(|()| run(parse(words)?))
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            // Nobody is left to tell when this fails as well.
            let _ = writeln!(io::stderr(), "{problem}");
            ExitCode::from(problem.exit_code())
        }
    }
}

/// Reads the words after `kexat`.
fn parse(words: Vec<OsString>) -> Result<Command, Problem> {
    let words: Result<Vec<_>, _> = words.into_iter().map(OsString::into_string).collect();
    let words = words.map_err(|_| Problem::BadText)?;
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let text = |word: &str| Text::new(word.into()).map_err(|_| Problem::BadText);
    match *words.as_slice() {
        ["setup"] => Ok(Command::Setup),
        ["start"] => Ok(Command::Start),
        ["list"] => Ok(Command::List),
        ["stop"] => Ok(Command::Stop),
        ["get", login] => Ok(Command::Get(login.to_owned())),
        ["add", "", ..] => Err(Problem::BadText),
        // A misspelled option must not become a name.
        ["add", name, ..] if name.starts_with('-') => Err(Problem::Usage),
        ["add", name] => Ok(Command::Add {
            name: text(name)?,
            username: text("")?,
        }),
        ["add", name, "--username", username] => Ok(Command::Add {
            name: text(name)?,
            username: text(username)?,
        }),
        _ => Err(Problem::Usage),
    }
}

/// Runs one command.
fn run(command: Command) -> Result<(), Problem> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let home = home
        .filter(|home| home.is_absolute())
        .ok_or(Problem::NoHome)?;
    let folder = home.join(FOLDER);
    match command {
        Command::Setup => setup(&home, &folder),
        Command::Start => start(&home, &folder),
        Command::Add { name, username } => add(&folder, &name, &username),
        Command::List => list(&folder),
        Command::Get(login) => get(&folder, &login),
        Command::Stop => match Client::connect(&folder) {
            Err(Problem::NotRunning | Problem::NoVault) => say("kexatd is not running."),
            client => {
                client?.stop()?;
                say("kexatd has ended.")
            }
        },
    }
}

/// Makes the trial folder, unless it is there, and asks `kexatd` for a new vault in it. It removes
/// nothing, so a setup that was cut off can be repeated.
fn setup(home: &Path, folder: &Path) -> Result<(), Problem> {
    match DirBuilder::new().mode(0o700).create(folder) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
            return Err(Problem::FolderNotMade);
        }
        _ => {}
    }
    // Before `kexatd` starts, which would open the vault. `kexatd` refuses as well.
    if fs::symlink_metadata(folder.join(VAULT_FOLDER)).is_ok() {
        return Err(Problem::VaultExists);
    }
    let mut client = match Client::connect(folder) {
        Err(Problem::NotRunning) => daemon::start(home, folder),
        client => client,
    }?;
    let made = client.exchange(Kind::Setup, &Call::Setup);
    made.map_err(|problem| match problem {
        // Another setup was faster.
        Problem::Rejected | Problem::NoVault => Problem::VaultExists,
        Problem::Storage => Problem::SetupFailed,
        problem => problem,
    })?;
    say(
        "The vault is ready in ~/kexat-demo. Save made-up passwords only: every program that runs under your account can copy the vault with its key, or ask kexatd for each password.",
    )
}

/// Starts `kexatd` if it is not running, and requires that it has a vault. Without one `kexatd` goes
/// on, and a setup uses it.
fn start(home: &Path, folder: &Path) -> Result<(), Problem> {
    match Client::with_vault(folder) {
        Ok(_) => return say("kexatd is running already."),
        Err(Problem::NotRunning) => {}
        Err(problem) => return Err(problem),
    }
    daemon::start(home, folder)?.require_vault()?;
    say("kexatd is running.")
}

/// Saves a login.
fn add(folder: &Path, name: &Text, username: &Text) -> Result<(), Problem> {
    // First, so that nobody types a password for a `kexatd` that is not there.
    let mut client = Client::with_vault(folder)?;
    let value = password::read()?;
    let value = BorrowedSecret::new(value.expose());
    let call = Call::Create {
        name,
        username,
        value,
    };
    let Reply::Created { id } = client.exchange(Kind::Create, &call)? else {
        return Err(Problem::NoAnswer);
    };
    let id = hex(id);
    say(&format!(
        "Saved with the id {id}. `kexat get {id}` shows the password for a check."
    ))
}

/// Shows all logins in the order of their names.
fn list(folder: &Path) -> Result<(), Problem> {
    let mut rows = Client::with_vault(folder)?.logins()?;
    if rows.is_empty() {
        return say("There are no logins yet. Save one with `kexat add NAME`.");
    }
    rows.sort_by(|a, b| a.name.as_str().cmp(b.name.as_str()));
    say(&lines(&rows))
}

/// Shows the password of the login that has this id or, if no id matches, of the one that has this
/// name. The id comes first, so that a login named like the id of another one cannot take its place.
fn get(folder: &Path, login: &str) -> Result<(), Problem> {
    let mut client = Client::with_vault(folder)?;
    let mut rows = client.logins()?;
    if let Some(row) = rows.iter().find(|row| hex(row.id) == login) {
        return password::show(&client.password(row.id)?);
    }
    rows.retain(|row| row.name.as_str() == login);
    match rows.as_slice() {
        [] => Err(Problem::NotFound),
        [row] => password::show(&client.password(row.id)?),
        several => {
            // On standard error with the problem, so that a pipe never takes it for a password.
            writeln!(io::stderr(), "{}", lines(several)).map_err(|_| Problem::Output)?;
            Err(Problem::Several)
        }
    }
}

/// One line for each login: the id, the name and the username.
fn lines(rows: &[Row]) -> String {
    let lines: Vec<_> = rows
        .iter()
        .map(|row| {
            format!(
                "{}  {}  {}",
                hex(row.id),
                row.name.as_str(),
                row.username.as_str()
            )
        })
        .collect();
    lines.join("\n")
}

/// The id as 32 hexadecimal digits.
fn hex(id: ItemId) -> String {
    id.as_bytes().iter().fold(String::new(), |mut text, byte| {
        // Writing to a `String` does not fail.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Writes a text that holds no secret to standard output.
fn say(text: &str) -> Result<(), Problem> {
    writeln!(io::stdout(), "{text}").map_err(|_| Problem::Output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &[&str]) -> Result<Command, Problem> {
        parse(words.iter().map(OsString::from).collect())
    }

    fn text(value: &str) -> Text {
        Text::new(value.into()).unwrap()
    }

    #[test]
    fn the_commands_are_read_and_nothing_else_is() {
        assert_eq!(read(&["setup"]), Ok(Command::Setup));
        assert_eq!(read(&["get", "mail"]), Ok(Command::Get("mail".to_owned())));
        let add = |username| {
            Ok(Command::Add {
                name: text("mail"),
                username: text(username),
            })
        };
        assert_eq!(read(&["add", "mail"]), add(""));
        assert_eq!(read(&["add", "mail", "--username", "ana"]), add("ana"));
        let refused: [&[&str]; 9] = [
            &[],
            &["help"],
            &["setup", "x"],
            &["get"],
            &["add"],
            &["add", "--username", "ana"],
            &["add", "mail", "made-up"],
            &["add", "mail", "--username"],
            &["add", "mail", "--username", "ana", "x"],
        ];
        for wrong in refused {
            assert_eq!(read(wrong), Err(Problem::Usage), "{wrong:?}");
        }
        for wrong in ["", "a\nb", &"a".repeat(257)] {
            assert_eq!(read(&["add", wrong]), Err(Problem::BadText), "{wrong:?}");
        }
    }

    #[test]
    fn an_id_has_32_digits() {
        let id = ItemId::from_bytes([0x0A; 16]).unwrap();
        assert_eq!(hex(id), "0a".repeat(16));
    }
}
