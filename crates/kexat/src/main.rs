//! `kexat` of version 0.0.1: the commands for the terminal (ADR 0059, amendment of 2026-12-31). It
//! never opens the vault. It starts `kexatd` and asks it over the socket in the trial folder.

#![forbid(unsafe_code)]

mod client;
mod daemon;
mod password;
mod problem;
mod time;

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::DirBuilder;
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, panic};

use kexat_ipc::{Call, FOLDER, Kind, LONGEST_HOST, Reply, Row, Text};
use kexat_types::{BorrowedSecret, ItemId, RecordKind, VersionNumber};

use crate::client::{Client, has_vault};
use crate::problem::Problem;
use kexat_sys::SecretBuf;

/// One command with its words.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    /// `setup`
    Setup,
    /// `start`
    Start,
    /// `add NAME [--username NAME] [--website HOST] [--generate]`
    AddLogin {
        /// The name of the login.
        name: Text,
        /// The username, which can be empty.
        username: Text,
        /// The host name of the website, which can be empty.
        website: Text,
        /// Whether the vault makes the password.
        generate: bool,
    },
    /// `add NAME --api-key`
    AddApiKey(Text),
    /// `list [--deleted]`
    List {
        /// Whether to show the deleted logins instead of the others.
        deleted: bool,
    },
    /// `get LOGIN [--version N]`
    Get(String, Option<VersionNumber>),
    /// `edit LOGIN [--name NAME] [--username NAME]`
    Edit {
        /// The name or the id of the login.
        login: String,
        /// The new name.
        name: Option<Text>,
        /// The new username.
        username: Option<Text>,
    },
    /// `set-value LOGIN [--generate]`
    SetValue {
        /// The name or the id of the login.
        login: String,
        /// Whether the vault makes the password.
        generate: bool,
    },
    /// `delete LOGIN`
    Delete(String),
    /// `versions LOGIN`
    Versions(String),
    /// `restore LOGIN [--version N]`
    Restore(String, Option<VersionNumber>),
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
    match *words.as_slice() {
        ["setup"] => Ok(Command::Setup),
        ["start"] => Ok(Command::Start),
        ["list"] => Ok(Command::List { deleted: false }),
        ["list", "--deleted"] => Ok(Command::List { deleted: true }),
        ["stop"] => Ok(Command::Stop),
        ["get", login] => Ok(Command::Get(login.to_owned(), None)),
        ["get", login, "--version", number] => {
            Ok(Command::Get(login.to_owned(), Some(version(number)?)))
        }
        ["edit", login, "--name", name] => edited(login, Some(name), None),
        ["edit", login, "--username", username] => edited(login, None, Some(username)),
        ["edit", login, "--name", name, "--username", username]
        | ["edit", login, "--username", username, "--name", name] => {
            edited(login, Some(name), Some(username))
        }
        ["set-value", login] => Ok(Command::SetValue {
            login: login.to_owned(),
            generate: false,
        }),
        ["set-value", login, "--generate"] => Ok(Command::SetValue {
            login: login.to_owned(),
            generate: true,
        }),
        ["delete", login] => Ok(Command::Delete(login.to_owned())),
        ["versions", login] => Ok(Command::Versions(login.to_owned())),
        ["restore", login] => Ok(Command::Restore(login.to_owned(), None)),
        ["restore", login, "--version", number] => {
            Ok(Command::Restore(login.to_owned(), Some(version(number)?)))
        }
        ["add", "", ..] => Err(Problem::BadText),
        ["add", name, "--api-key"] => Ok(Command::AddApiKey(text(name)?)),
        ["add", name, ref options @ ..] => added(text(name)?, options),
        _ => Err(Problem::Usage),
    }
}

/// Reads the website of a login. Only `kexatd` checks the form of the host name.
fn host(word: &str) -> Result<Text, Problem> {
    match text(word) {
        Ok(host) if u32::try_from(word.len()).is_ok_and(|length| length <= LONGEST_HOST) => {
            Ok(host)
        }
        Ok(_) | Err(Problem::BadText) => Err(Problem::BadHost),
        Err(problem) => Err(problem),
    }
}

/// Reads the options of `add` for a login, in any order.
fn added(name: Text, mut options: &[&str]) -> Result<Command, Problem> {
    let (mut username, mut website, mut generate) = (None, None, false);
    loop {
        options = match options {
            [] => break,
            ["--username", word, rest @ ..] if username.is_none() => {
                username = Some(text(word)?);
                rest
            }
            ["--website", word, rest @ ..] if website.is_none() => {
                website = Some(host(word)?);
                rest
            }
            ["--generate", rest @ ..] if !generate => {
                generate = true;
                rest
            }
            _ => return Err(Problem::Usage),
        };
    }
    let none = text("")?;
    Ok(Command::AddLogin {
        name,
        username: username.unwrap_or_else(|| none.clone()),
        website: website.unwrap_or(none),
        generate,
    })
}

/// Reads a name or a username. An option that is misspelled, or that stands where a value is missing,
/// must not become one.
fn text(word: &str) -> Result<Text, Problem> {
    if word.starts_with('-') {
        return Err(Problem::Usage);
    }
    Text::new(word.into()).map_err(|_| Problem::BadText)
}

/// Reads the number of a version.
fn version(word: &str) -> Result<VersionNumber, Problem> {
    let number = word.parse().map_err(|_| Problem::Usage)?;
    VersionNumber::new(number).map_err(|_| Problem::Usage)
}

/// Reads the words of `edit`.
fn edited(login: &str, name: Option<&str>, username: Option<&str>) -> Result<Command, Problem> {
    if name == Some("") {
        return Err(Problem::BadText);
    }
    Ok(Command::Edit {
        login: login.to_owned(),
        name: name.map(text).transpose()?,
        username: username.map(text).transpose()?,
    })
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
        Command::AddLogin {
            name,
            username,
            website,
            generate,
        } => add(
            &folder,
            RecordKind::Login,
            [&name, &username, &website],
            generate,
        ),
        Command::AddApiKey(name) => {
            let none = text("")?;
            add(&folder, RecordKind::ApiKey, [&name, &none, &none], false)
        }
        Command::List { deleted } => list(&folder, deleted),
        Command::Get(login, version) => get(&folder, &login, version),
        Command::Edit {
            login,
            name,
            username,
        } => edit(&folder, &login, name.as_ref(), username.as_ref()),
        Command::SetValue { login, generate } => set_value(&folder, &login, generate),
        Command::Delete(login) => delete(&folder, &login),
        Command::Versions(login) => versions(&folder, &login),
        Command::Restore(login, version) => restore(&folder, &login, version),
        Command::Stop => say(match daemon::stop(&folder) {
            Ok(true) => "kexatd has ended.",
            Ok(false) => "kexatd is not running.",
            Err(Problem::NoFolder) => {
                "There is no folder ~/kexat-demo. A kexatd that still used it ends by itself."
            }
            Err(problem) => return Err(problem),
        }),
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
    if has_vault(folder)? {
        return Err(Problem::VaultExists);
    }
    let mut client = match Client::connect(folder) {
        Err(Problem::NotRunning) => daemon::start(home, folder),
        client => client,
    }?;
    let made = client.exchange(Kind::Setup, &Call::Setup);
    made.map_err(|problem| match problem {
        // Another setup was faster.
        Problem::Rejected => Problem::VaultExists,
        Problem::Storage => Problem::SetupFailed,
        problem => problem,
    })?;
    say(
        "The vault is ready in ~/kexat-demo. Save made-up passwords only: every program that runs under your account can copy the vault with its key, or ask kexatd for each password.",
    )
}

/// Starts `kexatd` if it is not running, and requires that there is a vault.
fn start(home: &Path, folder: &Path) -> Result<(), Problem> {
    match Client::with_vault(folder) {
        Ok(_) => return say("kexatd is running already."),
        Err(Problem::NotRunning) => {}
        Err(problem) => return Err(problem),
    }
    daemon::start(home, folder)?.require_vault()?;
    say("kexatd is running.")
}

/// Saves a login or an API key.
fn add(
    folder: &Path,
    kind: RecordKind,
    [name, username, website]: [&Text; 3],
    generate: bool,
) -> Result<(), Problem> {
    // First, so that nobody types a password for a `kexatd` that is not there. The connection ends
    // before the prompt, which has no time limit, because `kexatd` serves only a few at once.
    Client::with_vault(folder)?;
    let value = new_value(kind, generate)?;
    let mut client = Client::with_vault(folder)?;
    let call = Call::Create {
        kind,
        name,
        username,
        website,
        value: value.as_ref().map(borrowed),
    };
    let id = match client.exchange(Kind::Create, &call) {
        Ok(Reply::Created { id, .. }) => hex(id),
        // A write that failed can still be on the disk, which only the next start of `kexatd` shows.
        Err(Problem::Storage | Problem::Closed | Problem::NoAnswer) | Ok(_) => {
            return Err(Problem::SaveUnknown);
        }
        Err(problem) => return Err(problem),
    };
    say(&format!(
        "Saved with the id {id}. `kexat get {id}` shows the {} for a check.",
        password::word(kind)
    ))
}

/// Asks for a password or an API key, unless the vault shall make the password.
fn new_value(kind: RecordKind, generate: bool) -> Result<Option<SecretBuf>, Problem> {
    (!generate).then(|| password::read(kind)).transpose()
}

/// The secret as a call takes it.
fn borrowed(value: &SecretBuf) -> BorrowedSecret<'_> {
    BorrowedSecret::new(value.expose())
}

/// Shows all logins and API keys, or all deleted ones, in the order of their names.
fn list(folder: &Path, deleted: bool) -> Result<(), Problem> {
    let mut rows = Client::with_vault(folder)?.logins(deleted)?;
    if rows.is_empty() {
        return say(if deleted {
            "There are no deleted logins and no deleted API keys."
        } else {
            "There are no logins yet and no API keys. Save a login with `kexat add NAME`."
        });
    }
    rows.sort_by(|a, b| a.name.as_str().cmp(b.name.as_str()));
    say(&lines(&rows))
}

/// Shows the password of a login, or the one of an earlier version.
fn get(folder: &Path, login: &str, version: Option<VersionNumber>) -> Result<(), Problem> {
    let mut client = Client::with_vault(folder)?;
    if let Some(id) = id(login) {
        // Without the list, which fails as a whole when one login in it is damaged.
        match client.password(id, version) {
            Err(Problem::NotFound) => {}
            password => return password::show(&password?),
        }
    }
    let row = find(client.logins(false)?, login)?;
    let value = client.password(row.id, version);
    password::show(&value.map_err(|problem| no_version(problem, version))?)
}

/// Changes the name, the username or both.
fn edit(
    folder: &Path,
    login: &str,
    name: Option<&Text>,
    username: Option<&Text>,
) -> Result<(), Problem> {
    let mut client = Client::with_vault(folder)?;
    let row = find(client.logins(false)?, login)?;
    if row.kind == RecordKind::ApiKey && username.is_some() {
        return Err(Problem::NoLogin);
    }
    let call = Call::Edit {
        id: row.id,
        expected: row.version,
        name,
        username,
    };
    let version = client.change(Kind::Edit, &call)?;
    say(&format!("Saved as version {}.", version.get()))
}

/// Replaces the password of a login or an API key.
fn set_value(folder: &Path, login: &str, generate: bool) -> Result<(), Problem> {
    let row = find(Client::with_vault(folder)?.logins(false)?, login)?;
    if row.kind == RecordKind::ApiKey && generate {
        return Err(Problem::NoLogin);
    }
    password::confirm(&format!(
        "Replace the {} of {}{}? The present one stays as version {}.",
        password::word(row.kind),
        title(&row),
        if generate { " by a random one" } else { "" },
        row.version.get()
    ))?;
    let value = new_value(row.kind, generate)?;
    let call = Call::SetValue {
        id: row.id,
        expected: row.version,
        value: value.as_ref().map(borrowed),
    };
    let version = Client::with_vault(folder)?.change(Kind::SetValue, &call)?;
    say(&format!("Saved as version {}.", version.get()))
}

/// Deletes a login. It can be brought back.
fn delete(folder: &Path, login: &str) -> Result<(), Problem> {
    let row = find(Client::with_vault(folder)?.logins(false)?, login)?;
    password::confirm(&format!("Delete {}?", title(&row)))?;
    let call = Call::Delete {
        id: row.id,
        expected: row.version,
    };
    Client::with_vault(folder)?.change(Kind::Delete, &call)?;
    say(&format!(
        "Deleted. `kexat restore {}` brings it back.",
        hex(row.id)
    ))
}

/// Shows the versions of a login, which can be a deleted one.
fn versions(folder: &Path, login: &str) -> Result<(), Problem> {
    let mut client = Client::with_vault(folder)?;
    let (row, deleted) = find_all(&mut client, login)?;
    let versions = client.versions(row.id)?;
    let lines: Vec<_> = versions
        .iter()
        .map(|version| {
            let note = match (version.number == row.version, deleted) {
                (false, _) => "",
                (true, false) => "  current",
                (true, true) => "  current until the login was deleted",
            };
            let number = version.number.get();
            format!("{number}  {}{note}", time::utc(version.saved_at))
        })
        .collect();
    say(&lines.join("\n"))
}

/// Makes a copy of a version the current one. Without a number it brings a deleted login back as it
/// was.
fn restore(folder: &Path, login: &str, version: Option<VersionNumber>) -> Result<(), Problem> {
    let (row, deleted) = {
        let mut client = Client::with_vault(folder)?;
        if version.is_some() {
            find_all(&mut client, login)?
        } else {
            (find(client.logins(true)?, login)?, true)
        }
    };
    let number = version.unwrap_or(row.version);
    if !deleted {
        password::confirm(&format!(
            "Replace the current version {} of {} by a copy of version {}?",
            row.version.get(),
            title(&row),
            number.get()
        ))?;
    }
    let call = Call::Restore {
        id: row.id,
        expected: row.version,
        number,
    };
    let current = Client::with_vault(folder)?.change(Kind::Restore, &call);
    let current = current.map_err(|problem| no_version(problem, version))?;
    say(&format!(
        "Version {}, a copy of version {}, is the current one now.",
        current.get(),
        number.get()
    ))
}

/// The login that has this id or, if no id matches, the one that has this name. The id comes first,
/// so that a login named like the id of another one cannot take its place.
fn find(mut rows: Vec<Row>, login: &str) -> Result<Row, Problem> {
    if let Some(place) = rows.iter().position(|row| hex(row.id) == login) {
        return Ok(rows.swap_remove(place));
    }
    rows.retain(|row| row.name.as_str() == login);
    if rows.len() > 1 {
        // On standard error with the problem, so that a pipe never takes it for a password.
        writeln!(io::stderr(), "{}", lines(&rows)).map_err(|_| Problem::Output)?;
        return Err(Problem::Several);
    }
    rows.pop().ok_or(Problem::NotFound)
}

/// Finds a login among all, the deleted ones included, and says whether it is deleted. A name means a
/// deleted login only if no other one has it.
fn find_all(client: &mut Client, login: &str) -> Result<(Row, bool), Problem> {
    let mut deleted = client.logins(true)?;
    if let Some(place) = deleted.iter().position(|row| hex(row.id) == login) {
        return Ok((deleted.swap_remove(place), true));
    }
    match find(client.logins(false)?, login) {
        Err(Problem::NotFound) => Ok((find(deleted, login)?, true)),
        found => Ok((found?, false)),
    }
}

/// The problem of a call that names a version. The login itself was there a moment ago.
fn no_version(problem: Problem, version: Option<VersionNumber>) -> Problem {
    match (problem, version) {
        (Problem::NotFound, Some(_)) => Problem::NoVersion,
        _ => problem,
    }
}

/// The name of a login in a question, with its username if it has one.
fn title(row: &Row) -> String {
    match row.username.as_str() {
        "" => format!("\"{}\"", row.name.as_str()),
        username => format!("\"{}\" of {username}", row.name.as_str()),
    }
}

/// One line for each login or API key: the id, which of both it is, the name, the username and the
/// website, with a hyphen for one that it does not have. Between them is a tab, which no text can hold,
/// so no name can look like another column.
fn lines(rows: &[Row]) -> String {
    let lines: Vec<_> = rows
        .iter()
        .map(|row| {
            let kind = match row.kind {
                RecordKind::Login => "login",
                RecordKind::ApiKey => "API key",
            };
            let texts = [&row.name, &row.username, &row.website].map(|text| match text.as_str() {
                "" => "-",
                text => text,
            });
            format!("{}\t{kind}\t{}", hex(row.id), texts.join("\t"))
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

/// The id that a word is, if it is one.
fn id(word: &str) -> Option<ItemId> {
    let number = u128::from_str_radix(word, 16).ok()?;
    let id = ItemId::from_bytes(number.to_be_bytes()).ok()?;
    (hex(id) == word).then_some(id)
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
        super::text(value).unwrap()
    }

    #[test]
    fn the_commands_are_read_and_nothing_else_is() {
        assert_eq!(read(&["setup"]), Ok(Command::Setup));
        let mail = || "mail".to_owned();
        assert_eq!(read(&["get", "mail"]), Ok(Command::Get(mail(), None)));
        let second = || Some(VersionNumber::new(2).unwrap());
        assert_eq!(
            read(&["get", "mail", "--version", "2"]),
            Ok(Command::Get(mail(), second()))
        );
        assert_eq!(
            read(&["restore", "mail"]),
            Ok(Command::Restore(mail(), None))
        );
        assert_eq!(
            read(&["restore", "mail", "--version", "2"]),
            Ok(Command::Restore(mail(), second()))
        );
        for deleted in [false, true] {
            let words = if deleted {
                &["list", "--deleted"][..]
            } else {
                &["list"]
            };
            assert_eq!(read(words), Ok(Command::List { deleted }));
        }
        let edit = |name: Option<&str>, username: Option<&str>| {
            Ok(Command::Edit {
                login: mail(),
                name: name.map(text),
                username: username.map(text),
            })
        };
        assert_eq!(
            read(&["edit", "mail", "--name", "b"]),
            edit(Some("b"), None)
        );
        assert_eq!(
            read(&["edit", "mail", "--username", ""]),
            edit(None, Some(""))
        );
        for words in [
            ["edit", "mail", "--name", "b", "--username", "c"],
            ["edit", "mail", "--username", "c", "--name", "b"],
        ] {
            assert_eq!(read(&words), edit(Some("b"), Some("c")));
        }
        let add = |username, website, generate| {
            Ok(Command::AddLogin {
                name: text("mail"),
                username: text(username),
                website: text(website),
                generate,
            })
        };
        let host = "example.com";
        assert_eq!(read(&["add", "mail"]), add("", "", false));
        assert_eq!(
            read(&["add", "mail", "--username", "ana"]),
            add("ana", "", false)
        );
        assert_eq!(
            read(&["add", "mail", "--website", host]),
            add("", host, false)
        );
        assert_eq!(read(&["add", "mail", "--generate"]), add("", "", true));
        for words in [
            [
                "add",
                "mail",
                "--username",
                "ana",
                "--website",
                host,
                "--generate",
            ],
            [
                "add",
                "mail",
                "--generate",
                "--website",
                host,
                "--username",
                "ana",
            ],
        ] {
            assert_eq!(read(&words), add("ana", host, true));
        }
        assert_eq!(
            read(&["add", "mail", "--api-key"]),
            Ok(Command::AddApiKey(text("mail")))
        );
        for host in ["a\nb", &"a".repeat(254), &"a".repeat(257)] {
            let words = ["add", "mail", "--website", host];
            assert_eq!(read(&words), Err(Problem::BadHost));
        }
        assert!(read(&["add", "mail", "--website", &"a".repeat(253)]).is_ok());
        let set = |generate| {
            Ok(Command::SetValue {
                login: "mail".to_owned(),
                generate,
            })
        };
        assert_eq!(read(&["set-value", "mail"]), set(false));
        assert_eq!(read(&["set-value", "mail", "--generate"]), set(true));
        let refused: [&[&str]; 29] = [
            &[],
            &["help"],
            &["setup", "x"],
            &["get"],
            &["add"],
            &["add", "--username", "ana"],
            &["add", "mail", "made-up"],
            &["add", "mail", "--username"],
            &["add", "mail", "--username", "ana", "x"],
            &["add", "mail", "--username", "--generate"],
            &["add", "mail", "--username", "-u"],
            &["add", "mail", "--username", "ana", "--username", "ben"],
            &["add", "mail", "--website"],
            &["add", "mail", "--website", "--generate"],
            &["add", "mail", "--website", "a", "--website", "b"],
            &["add", "mail", "--generate", "--generate"],
            &["add", "mail", "--api-key", "--generate"],
            &["add", "mail", "--username", "ana", "--api-key"],
            &["set-value", "mail", "--api-key"],
            &["edit", "mail"],
            &["edit", "mail", "--name"],
            &["edit", "mail", "--username", "--name"],
            &["edit", "mail", "--name", "a", "--name", "b"],
            &["set-value", "mail", "made-up"],
            &["delete"],
            &["get", "mail", "--version"],
            &["get", "mail", "--version", "0"],
            &["restore", "mail", "--version", "-1"],
            &["restore", "mail", "2"],
        ];
        for wrong in refused {
            assert_eq!(read(wrong), Err(Problem::Usage), "{wrong:?}");
        }
        for wrong in ["", "a\nb", &"a".repeat(257)] {
            assert_eq!(read(&["add", wrong]), Err(Problem::BadText), "{wrong:?}");
            let edit = read(&["edit", "mail", "--name", wrong]);
            assert_eq!(edit, Err(Problem::BadText), "{wrong:?}");
        }
    }

    #[test]
    fn an_id_has_32_digits() {
        let id = ItemId::from_bytes([0x0A; 16]).unwrap();
        assert_eq!(hex(id), "0a".repeat(16));
    }
}
