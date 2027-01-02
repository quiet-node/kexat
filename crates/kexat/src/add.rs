//! `kexat add`: a login that a person types in the terminal, or one from the words of the command with its
//! password on standard input.

use std::ffi::{CStr, OsString};
use std::fs::File;
use std::io::{self, IsTerminal, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use kexat_ipc::message::LONGEST_PASSWORD;
use kexat_ipc::stream::FRAME_TIME;
use kexat_sys::{HiddenError, SecretBuf};

use crate::get::NO_USERNAME;
use crate::hidden::{Entry, ask_hidden, filled, terminal};
use crate::problem::Problem;
use crate::{client, ready_vault};

/// The options of `kexat add`.
const NAME: &str = "--name";
const USERNAME: &str = "--username";
const PASSWORD_STDIN: &str = "--password-stdin";

/// The most bytes of a name and of a username (ADR 0060, amendment of 2026-12-31, point 2).
const LONGEST_TEXT: usize = 256;

/// The room for a password from standard input: the longest one, a line end of two bytes, and one byte
/// more. An input that fills it is too long.
const INPUT_ROOM: usize = LONGEST_PASSWORD + 3;

/// What a login has beside its password.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Login {
    pub(crate) name: String,
    /// Empty for none.
    pub(crate) username: String,
}

impl Login {
    /// Checks both texts, before anybody gives a password. `kexatd` checks them again (ADR 0060,
    /// amendment of 2026-12-31, point 2), except for a username that is [`NO_USERNAME`]. That one would look
    /// like no username, and the wrong login could be deleted (ADR 0059, amendment "`kexat change` and
    /// `kexat delete`", point 4).
    ///
    /// # Errors
    ///
    /// [`Problem::Names`] for an empty name, a text over 256 bytes, a control character and the username
    /// [`NO_USERNAME`].
    fn check(&self) -> Result<(), Problem> {
        let is_username = fits(&self.username) && self.username != NO_USERNAME;
        if !self.name.is_empty() && fits(&self.name) && is_username {
            Ok(())
        } else {
            Err(Problem::Names)
        }
    }
}

/// Whether a login can have this name or username. A name must not be empty either.
pub(crate) fn fits(text: &str) -> bool {
    text.len() <= LONGEST_TEXT && !text.chars().any(char::is_control)
}

/// What the words after `kexat add` ask for.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Add {
    /// Save this login with the password from standard input. Only the master password is asked.
    FromInput(Login),
    /// Ask in the terminal for each text that is not given, for the password and for the master password.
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

/// Saves a login. The master password comes from the terminal in both forms, and it is asked last (ADR 0060,
/// amendment "the master password in the messages of 0.0.1", point 9).
///
/// # Errors
///
/// The reason why nothing was saved, or [`Problem::SaveUnknown`].
pub(crate) fn add(what: Add) -> Result<(), Problem> {
    let terminal = terminal()?;
    match what {
        Add::FromInput(login) => add_from_input(&login),
        Add::FromTerminal { name, username } => add_from_terminal(name, username, &terminal),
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
    let stream = ready_vault()?;
    let (password, length) = read_password(&mut input)?;
    ask_and_save(stream, login, filled(&password, length)?)
}

/// Saves a login with the password from the terminal, and asks there for each text that is `None`.
///
/// # Errors
///
/// As [`add`].
fn add_from_terminal(
    name: Option<String>,
    username: Option<String>,
    terminal: &File,
) -> Result<(), Problem> {
    let stream = ready_vault()?;
    let ask = |prompt| ask_text(prompt, terminal, terminal);
    let login = Login {
        name: name.map_or_else(|| ask("Name: "), Ok)?,
        username: username.map_or_else(|| ask("Username (may be empty): "), Ok)?,
    };
    login.check()?;
    let [(password, length), (again, again_length)] =
        ask_password(c"Password (not shown): ", unread)?;
    // It also finds a password of which a closed terminal handed over only a part.
    if !same_password(filled(&password, length)?, filled(&again, again_length)?) {
        return Err(Problem::PasswordsDiffer);
    }
    // Only the comparison needs it, and the next question can wait long, so it is wiped here (AGENTS.md
    // section 7.2).
    drop(again);
    ask_and_save(stream, &login, filled(&password, length)?)
}

/// Asks twice for the password of a login, the first time with this question, and returns the buffer of each
/// entry with its length. Both have a byte, and the caller has them compared. `unread` gives the problem of a
/// question without an answer.
///
/// # Errors
///
/// Those of `unread`, [`Problem::EmptyPassword`], and [`Problem::PasswordsDiffer`] if only the second entry is
/// empty.
pub(crate) fn ask_password(
    question: &CStr,
    unread: fn(HiddenError) -> Problem,
) -> Result<[(SecretBuf, usize); 2], Problem> {
    let first = ask_hidden(question, unread)?;
    if first.1 == 0 {
        return Err(Problem::EmptyPassword);
    }
    let again = ask_hidden(c"The same password again: ", unread)?;
    if again.1 == 0 {
        return Err(Problem::PasswordsDiffer);
    }
    Ok([first, again])
}

/// Asks for the master password and sends the login with it.
///
/// # Errors
///
/// Those of [`Entry::ask`], [`Entry::password`] and [`client::save`].
fn ask_and_save(stream: UnixStream, login: &Login, password: &[u8]) -> Result<(), Problem> {
    let entry = Entry::ask()?;
    client::save(stream, FRAME_TIME, login, password, &entry.password()?)
}

/// Whether a person typed the same password twice. Both entries come from that person and are in this
/// process only, so nobody else can try values here or measure the time.
fn same_password(first: &[u8], second: &[u8]) -> bool {
    first == second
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

/// The problem of a question for the password of the login that has no answer.
pub(crate) const fn unread(error: HiddenError) -> Problem {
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
    fn a_password_on_standard_input_needs_a_name() {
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
            login("\"\"", "\"me\""),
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
            login("n", "\"\""),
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
