//! `kexat add`: a login that a person types in the terminal, or one from the words of the command with its
//! password on standard input.

use std::ffi::{CStr, OsString};
use std::fs::File;
use std::io::{self, IsTerminal, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use kexat_ipc::message::{LONGEST_PASSWORD, VaultState};
use kexat_ipc::stream::FRAME_TIME;
use kexat_sys::{HiddenError, LONGEST_HIDDEN, SecretBuf, forbid_core_dumps, read_hidden};

use crate::problem::Problem;
use crate::{client, daemon, place};

/// The options of `kexat add`.
const NAME: &str = "--name";
const USERNAME: &str = "--username";
const PASSWORD_STDIN: &str = "--password-stdin";

/// The most bytes of a name and of a username (ADR 0060, amendment of 2026-12-31, point 2).
const LONGEST_TEXT: usize = 256;

/// The room for a password from standard input: the longest one, a line end of two bytes, and one byte
/// more. An input that fills it is too long.
const INPUT_ROOM: usize = LONGEST_PASSWORD + 3;

/// The room for a password from the terminal: the longest one and the two bytes more that
/// [`read_hidden`] needs.
const HIDDEN_ROOM: usize = LONGEST_HIDDEN + 2;

/// What a login has beside its password.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Login {
    pub(crate) name: String,
    /// Empty for none.
    pub(crate) username: String,
}

impl Login {
    /// Checks both texts, before anybody gives a password. `kexatd` checks them again (ADR 0060,
    /// amendment of 2026-12-31, point 2).
    ///
    /// # Errors
    ///
    /// [`Problem::Names`] for an empty name, a text over 256 bytes and a control character.
    fn check(&self) -> Result<(), Problem> {
        let fits =
            |text: &str| text.len() <= LONGEST_TEXT && !text.chars().any(|sign| sign.is_control());
        if !self.name.is_empty() && fits(&self.name) && fits(&self.username) {
            Ok(())
        } else {
            Err(Problem::Names)
        }
    }
}

/// What the words after `kexat add` ask for.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Add {
    /// Save this login with the password from standard input. Nothing is asked.
    FromInput(Login),
    /// Ask in the terminal for the password and for each text that is not given.
    FromTerminal {
        name: Option<String>,
        username: Option<String>,
    },
}

/// Reads the words after `kexat add`. The options can have any order.
///
/// # Errors
///
/// [`Problem::Usage`] for an unknown or repeated option, for a value that is missing or no UTF-8, and for
/// `--password-stdin` without a name.
pub(crate) fn options(mut words: impl Iterator<Item = OsString>) -> Result<Add, Problem> {
    let (mut name, mut username, mut from_input) = (None, None, false);
    while let Some(word) = words.next() {
        match word.to_str() {
            Some(NAME) if name.is_none() => name = Some(value(words.next())?),
            Some(USERNAME) if username.is_none() => username = Some(value(words.next())?),
            Some(PASSWORD_STDIN) if !from_input => from_input = true,
            _ => return Err(Problem::Usage),
        }
    }
    if !from_input {
        return Ok(Add::FromTerminal { name, username });
    }
    Ok(Add::FromInput(Login {
        name: name.ok_or(Problem::Usage)?,
        username: username.unwrap_or_default(),
    }))
}

/// The value of an option. Another option in its place means that the value was left out, as with an
/// empty variable of a script, and is never taken for a name.
///
/// # Errors
///
/// As [`options`].
fn value(word: Option<OsString>) -> Result<String, Problem> {
    word.and_then(|word| word.into_string().ok())
        .filter(|word| ![NAME, USERNAME, PASSWORD_STDIN].contains(&word.as_str()))
        .ok_or(Problem::Usage)
}

/// Saves a login.
///
/// # Errors
///
/// The reason why nothing was saved, or [`Problem::SaveUnknown`].
pub(crate) fn add(what: Add) -> Result<(), Problem> {
    match what {
        Add::FromInput(login) => add_from_input(&login),
        Add::FromTerminal { name, username } => add_from_terminal(name, username),
    }
}

/// Saves this login with the password from standard input. A terminal there is refused, because it would
/// show the password while a person types it.
///
/// # Errors
///
/// As [`add`].
fn add_from_input(login: &Login) -> Result<(), Problem> {
    login.check()?;
    // `io::stdin` reads through a buffer of its own, which would keep a copy of the password.
    let input = io::stdin().as_fd().try_clone_to_owned();
    let mut input = File::from(input.map_err(|_| Problem::NoInput)?);
    if input.is_terminal() {
        return Err(Problem::ShownInput);
    }
    let stream = open_vault()?;
    let (password, length) = read_password(&mut input)?;
    client::save(stream, FRAME_TIME, login, filled(&password, length)?)
}

/// Saves a login with the password from the terminal, and asks there for each text that is `None`.
///
/// # Errors
///
/// As [`add`].
fn add_from_terminal(name: Option<String>, username: Option<String>) -> Result<(), Problem> {
    // First of all, so that without a terminal nothing is started and nothing waits.
    let terminal = File::options().read(true).write(true).open("/dev/tty");
    let terminal = terminal.map_err(|_| Problem::NoTerminal)?;
    let stream = open_vault()?;
    let ask = |prompt| ask_text(prompt, &terminal, &terminal);
    let login = Login {
        name: name.map_or_else(|| ask("Name: "), Ok)?,
        username: username.map_or_else(|| ask("Username (may be empty): "), Ok)?,
    };
    login.check()?;
    let (password, length) = ask_password(c"Password (not shown): ")?;
    if length == 0 {
        return Err(Problem::EmptyPassword);
    }
    let (again, again_length) = ask_password(c"The same password again: ")?;
    let password = filled(&password, length)?;
    if !same_password(password, filled(&again, again_length)?) {
        return Err(Problem::PasswordsDiffer);
    }
    client::save(stream, FRAME_TIME, &login, password)
}

/// Whether a person typed the same password twice. Both entries come from that person and are in this
/// process only, so nobody else can try values here or measure the time.
fn same_password(first: &[u8], second: &[u8]) -> bool {
    first == second
}

/// Gets this process ready for a secret and returns a connection to a `kexatd` that has an open vault.
/// It comes before the first byte of a password, so that a `kexatd` that is started here can inherit
/// none (ADR 0045, amendment of 2027-01-01, points 1 and 2). The connection stays open while the
/// password is read, so `kexatd` is never started afterwards.
///
/// # Errors
///
/// [`Problem::SystemRefused`] if core dumps cannot be forbidden, the reason why there is no connection,
/// and the reason why no vault is open.
fn open_vault() -> Result<UnixStream, Problem> {
    forbid_core_dumps().map_err(|_| Problem::SystemRefused)?;
    let (home, socket) = place()?;
    match daemon::reach(&home, &socket)? {
        (stream, VaultState::Unlocked) => Ok(stream),
        (_, VaultState::Uninitialized) => Err(Problem::NoVault),
        (_, VaultState::Degraded(fault)) => Err(Problem::of(fault)),
    }
}

/// Reads a password up to the end of `input`, and returns its buffer with its length. The bytes go
/// straight into the locked buffer.
///
/// # Errors
///
/// [`Problem::SystemRefused`] without a buffer, [`Problem::NoInput`] if the input cannot be read, and
/// those of [`password_length`].
fn read_password(input: &mut impl Read) -> Result<(SecretBuf, usize), Problem> {
    let mut password = SecretBuf::new(INPUT_ROOM).map_err(|_| Problem::SystemRefused)?;
    let mut read = 0_usize;
    while let Some(free) = password.expose_mut().get_mut(read..)
        && !free.is_empty()
    {
        match input.read(free) {
            Ok(0) => break,
            Ok(count) => read = read.saturating_add(count),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Problem::NoInput),
        }
    }
    let length = password_length(filled(&password, read)?)?;
    Ok((password, length))
}

/// The length of the password in what was read, without the one line end, LF or CRLF, that may follow it.
/// Every other byte belongs to the password.
///
/// # Errors
///
/// [`Problem::EmptyPassword`] and [`Problem::LongPassword`].
fn password_length(read: &[u8]) -> Result<usize, Problem> {
    let password = match read.strip_suffix(b"\n") {
        Some(line) => line.strip_suffix(b"\r").unwrap_or(line),
        None => read,
    };
    match password.len() {
        0 => Err(Problem::EmptyPassword),
        length @ 1..=LONGEST_PASSWORD => Ok(length),
        _ => Err(Problem::LongPassword),
    }
}

/// Lends the first `length` bytes of a buffer.
///
/// # Errors
///
/// [`Problem::NoInput`] if the buffer is shorter, which no reader here reports.
fn filled(buffer: &SecretBuf, length: usize) -> Result<&[u8], Problem> {
    buffer.expose().get(..length).ok_or(Problem::NoInput)
}

/// Asks for a name or a username, and returns the line without its end.
///
/// It reads byte by byte and never past the line, because what follows can be a password that was pasted
/// too early. A line that is too long is read to its end, so that no shell gets the rest as a command.
///
/// # Errors
///
/// [`Problem::Names`] for a line that is too long or no UTF-8, [`Problem::Stopped`] if the input ends
/// before the line does, and [`Problem::NoInput`] if the terminal fails.
fn ask_text(prompt: &str, mut input: impl Read, mut output: impl Write) -> Result<String, Problem> {
    let written = output.write_all(prompt.as_bytes());
    written.map_err(|_| Problem::NoInput)?;
    let (mut line, mut byte) = (Vec::new(), [0]);
    loop {
        match input.read_exact(&mut byte) {
            Ok(()) if byte == *b"\n" => break,
            // One byte over the limit is kept and shows that the line is too long.
            Ok(()) if line.len() <= LONGEST_TEXT => line.extend(byte),
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(Problem::Stopped);
            }
            Err(_) => return Err(Problem::NoInput),
        }
    }
    if line.len() > LONGEST_TEXT {
        return Err(Problem::Names);
    }
    String::from_utf8(line).map_err(|_| Problem::Names)
}

/// Asks for a password, which the terminal does not show, and returns its buffer with its length. The
/// length is 0 after Enter alone and after Ctrl-D on an empty line.
///
/// A signal such as Ctrl-C ends this program inside the question, after the terminal shows again what is
/// typed. A terminal that is closed during the question can hand over a part of the password, and the
/// second question finds that.
///
/// # Errors
///
/// [`Problem::SystemRefused`] without a buffer, and those of [`unread`].
fn ask_password(prompt: &CStr) -> Result<(SecretBuf, usize), Problem> {
    let mut password = SecretBuf::new(HIDDEN_ROOM).map_err(|_| Problem::SystemRefused)?;
    let length = read_hidden(prompt, password.expose_mut()).map_err(unread)?;
    Ok((password, length))
}

/// The problem of a question for a password that has no answer.
const fn unread(error: HiddenError) -> Problem {
    match error {
        HiddenError::NoTerminal => Problem::NoTerminal,
        HiddenError::TooLong => Problem::LongTyped,
        HiddenError::Nul | HiddenError::Failed => Problem::NoInput,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStringExt;

    use super::*;

    /// A login with these texts.
    fn login(name: &str, username: &str) -> Login {
        Login {
            name: name.into(),
            username: username.into(),
        }
    }

    /// What the words after `kexat add` ask for.
    fn read(words: &[&str]) -> Result<Add, Problem> {
        options(words.iter().map(OsString::from))
    }

    #[test]
    fn what_is_not_given_is_asked_in_the_terminal() {
        let asked = |name: Option<&str>, username: Option<&str>| Add::FromTerminal {
            name: name.map(String::from),
            username: username.map(String::from),
        };
        let forms: [(&[&str], Add); 5] = [
            (&[], asked(None, None)),
            (&["--name", "a site"], asked(Some("a site"), None)),
            (&["--username", "me"], asked(None, Some("me"))),
            (&["--username", ""], asked(None, Some(""))),
            (
                &["--username", "me", "--name", "--site"],
                asked(Some("--site"), Some("me")),
            ),
        ];
        for (words, expected) in forms {
            assert_eq!(read(words), Ok(expected), "{words:?}");
        }
    }

    #[test]
    fn with_the_password_on_standard_input_nothing_is_asked() {
        let forms: [(&[&str], Login); 3] = [
            (&["--name", "site", "--password-stdin"], login("site", "")),
            (
                &["--name", "a site", "--username", "me", "--password-stdin"],
                login("a site", "me"),
            ),
            (
                &["--password-stdin", "--username", "", "--name", "--site"],
                login("--site", ""),
            ),
        ];
        for (words, expected) in forms {
            assert_eq!(read(words), Ok(Add::FromInput(expected)), "{words:?}");
        }
    }

    #[test]
    fn an_unknown_repeated_or_missing_word_is_wrong_usage() {
        let others: [&[&str]; 14] = [
            &[""],
            &["site"],
            &["--password", "made up"],
            &["--name=site", "--password-stdin"],
            &["--name"],
            &["--name", "site", "--username"],
            &["--password-stdin"],
            &["--username", "me", "--password-stdin"],
            &["--password-stdin", "--name"],
            &["--name", "--username", "me"],
            &["--name", "site", "--username", "--password-stdin"],
            &["--name", "site", "--name", "site"],
            &["--name", "site", "--password-stdin", "--password-stdin"],
            &["--name", "site", "--password-stdin", "made up"],
        ];
        for words in others {
            assert_eq!(read(words), Err(Problem::Usage), "{words:?}");
        }
        let no_text = ["--name".into(), OsString::from_vec(vec![0xFF])];
        assert_eq!(options(no_text.into_iter()), Err(Problem::Usage));
    }

    #[test]
    fn a_name_and_a_username_have_bounds() {
        let (longest, too_long) = ("n".repeat(256), "n".repeat(257));
        for fits in [
            login("n", ""),
            login(&longest, &longest),
            login("b\u{fc}cher \u{1f511}", "me@example.com"),
        ] {
            assert_eq!(fits.check(), Ok(()), "{fits:?}");
        }
        for refused in [
            login("", "me"),
            login(&too_long, ""),
            login("n", &too_long),
            // 129 characters of 2 bytes.
            login(&"\u{fc}".repeat(129), ""),
            login("a\tb", ""),
            login("n", "a\nb"),
            login("n", "\u{1b}[2J"),
            login("n\u{85}", ""),
        ] {
            assert_eq!(refused.check(), Err(Problem::Names), "{refused:?}");
        }
    }

    /// Each password here is made up.
    #[test]
    fn exactly_one_line_end_is_taken_off() {
        let full: [(&[u8], usize); 9] = [
            (b"made up", 7),
            (b"made up\n", 7),
            (b"made up\r\n", 7),
            (b"made up\r", 8),
            (b"made up\n\n", 8),
            (b"made up\r\n\r\n", 9),
            (b"made\nup", 7),
            (b" ", 1),
            (b"\r", 1),
        ];
        for (read, length) in full {
            assert_eq!(password_length(read), Ok(length), "{read:?}");
        }
        let without: [&[u8]; 3] = [b"", b"\n", b"\r\n"];
        for empty in without {
            assert_eq!(password_length(empty), Err(Problem::EmptyPassword));
        }
    }

    #[test]
    fn a_password_has_at_most_1024_bytes_beside_its_line_end() {
        for end in ["", "\n", "\r\n"] {
            let input = |length| ["x".repeat(length), end.into()].concat();
            let (password, length) = read_password(&mut input(1_024).as_bytes()).unwrap();
            assert_eq!(length, 1_024);
            assert!(filled(&password, length) == Ok("x".repeat(1_024).as_bytes()));
            for too_long in [1_025, 1_026, 5_000] {
                let refused = read_password(&mut input(too_long).as_bytes()).err();
                assert_eq!(refused, Some(Problem::LongPassword), "{too_long}");
            }
        }
        // An input without an end is not read for ever.
        let endless = read_password(&mut io::repeat(b'x')).err();
        assert_eq!(endless, Some(Problem::LongPassword));
    }

    #[test]
    fn a_password_can_come_in_pieces() {
        let [first, second, third]: [&[u8]; 3] = [b"made", b" up\r", b"\n"];
        let mut pieces = first.chain(second).chain(third);
        let (password, length) = read_password(&mut pieces).unwrap();
        assert!(filled(&password, length) == Ok(&b"made up"[..]));
    }

    /// A folder opens like a file and cannot be read.
    #[test]
    fn an_input_that_fails_gives_no_password() {
        let failed = read_password(&mut File::open("/").unwrap()).err();
        assert_eq!(failed, Some(Problem::NoInput));
    }

    /// Each password here is made up.
    #[test]
    fn two_entries_are_the_same_only_as_a_whole() {
        assert!(same_password(b"made up", b"made up"));
        for other in ["made uq", "nade up", "made u", "made up ", ""] {
            assert!(!same_password(b"made up", other.as_bytes()), "{other}");
        }
    }

    /// The answer to a question for a text when this is typed.
    fn answer(typed: &[u8]) -> Result<String, Problem> {
        ask_text("Name: ", typed, io::sink())
    }

    #[test]
    fn a_text_is_one_line_from_the_terminal() {
        let longest = "n".repeat(256);
        for text in ["site", "", "b\u{fc}cher", &longest] {
            assert_eq!(answer(format!("{text}\n").as_bytes()), Ok(text.into()));
        }
        for refused in [&b"\xFF\n"[..], format!("{longest}n\n").as_bytes()] {
            assert_eq!(answer(refused), Err(Problem::Names));
        }
        for stopped in [&b""[..], b"site"] {
            assert_eq!(answer(stopped), Err(Problem::Stopped));
        }
    }

    /// What follows can be a password. Here it is made up.
    #[test]
    fn a_question_for_a_text_reads_to_the_end_of_its_line_only() {
        for line in ["site".into(), "n".repeat(5_000)] {
            let typed = format!("{line}\nmade up\n");
            let (mut left, mut shown) = (typed.as_bytes(), Vec::new());
            let _ = ask_text("Name: ", &mut left, &mut shown);
            assert_eq!(left, b"made up\n");
            assert_eq!(shown, b"Name: ");
        }
    }

    /// A folder opens like a file and cannot be read.
    #[test]
    fn a_terminal_that_fails_gives_no_text() {
        let failed = ask_text("Name: ", File::open("/").unwrap(), io::sink());
        assert_eq!(failed, Err(Problem::NoInput));
    }

    #[test]
    fn a_password_that_is_not_read_has_its_problem() {
        for (error, problem) in [
            (HiddenError::NoTerminal, Problem::NoTerminal),
            (HiddenError::TooLong, Problem::LongTyped),
            (HiddenError::Nul, Problem::NoInput),
            (HiddenError::Failed, Problem::NoInput),
        ] {
            assert_eq!(unread(error), problem);
        }
    }
}
