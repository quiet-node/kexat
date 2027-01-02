//! `kexat get`: the username and the password of one saved login, in the terminal and nowhere else (ADR 0059,
//! amendment "what `kexat get` shows").

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::os::fd::AsFd;

use kexat_ipc::message::{LONGEST_PASSWORD, Revealed};
use kexat_ipc::stream::FRAME_TIME;
use kexat_sys::SecretBuf;

use crate::add::fits;
use crate::hidden::{self, Entry};
use crate::list::sort_key;
use crate::problem::Problem;
use crate::visible::{is_shown_as_it_is, visible};
use crate::{client, ready_vault};

/// What is in front of a password that is shown as it is, and of the bytes of any other one.
const PASSWORD: &str = "Password: ";
const PASSWORD_BYTES: &str = "Password, not as typed but as hexadecimal bytes: ";

/// How a line names the login without a username. The same is typed to ask for it.
const NO_USERNAME: &str = "\"\"";

/// The characters of a byte in the hexadecimal form, with the space behind it.
const BYTE_ROOM: usize = 3;

/// The words after `kexat get`, `kexat change` or `kexat delete`, as they were typed.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Words {
    name: OsString,
    /// Empty for the login without a username, `None` if it was not typed.
    username: Option<OsString>,
}

impl Words {
    /// Reads the words after the command: the name, and behind it the username or nothing. There are no
    /// options, because a name can look like one.
    ///
    /// # Errors
    ///
    /// [`Problem::Usage`] for another number of words.
    pub(crate) fn read(mut words: impl Iterator<Item = OsString>) -> Result<Self, Problem> {
        match (words.next(), words.next(), words.next()) {
            (Some(name), username, None) => Ok(Self { name, username }),
            _ => Err(Problem::Usage),
        }
    }

    /// The name and the username as texts that a login can have.
    ///
    /// # Errors
    ///
    /// [`Problem::NoLogin`] if no login can have one of them.
    pub(crate) fn texts(&self) -> Result<(&str, Option<&str>), Problem> {
        let name = text(&self.name).filter(|name| !name.is_empty());
        let username = self
            .username
            .as_ref()
            .map(|word| text(word).ok_or(Problem::NoLogin));
        Ok((name.ok_or(Problem::NoLogin)?, username.transpose()?))
    }
}

/// The word as a text, if a login can have it as its name or its username.
fn text(word: &OsString) -> Option<&str> {
    word.to_str().filter(|text| fits(text))
}

/// Shows the login with the name and the username, or the only one with the name. The order of the steps is
/// point 4 of the amendment.
///
/// # Errors
///
/// [`Problem::HiddenOutput`] if the standard output is no terminal, [`Problem::SystemRefused`] without a
/// buffer, those of [`hidden::terminal`], [`Words::texts`], [`ready_vault`], [`Entry::ask`],
/// [`Entry::password`] and [`client::reveal`], and those of [`show`].
pub(crate) fn get(words: &Words) -> Result<(), Problem> {
    // `io::stdout` writes through a buffer of its own, which would keep a copy of the password.
    let output = io::stdout().as_fd().try_clone_to_owned();
    let mut output = File::from(output.map_err(|_| Problem::SystemRefused)?);
    if !output.is_terminal() {
        return Err(Problem::HiddenOutput);
    }
    hidden::terminal()?;
    let (name, username) = words.texts()?;
    let stream = ready_vault()?;
    let mut password = buffer(LONGEST_PASSWORD)?;
    let mut bytes = buffer(LONGEST_PASSWORD.saturating_mul(BYTE_ROOM))?;
    let entry = Entry::ask()?;
    let master_password = entry.password()?;
    let found = client::reveal(
        stream,
        FRAME_TIME,
        (name, username),
        &master_password,
        &mut password,
    )?;
    // This wipes the master password before anything is shown.
    drop(entry);
    show(found, &password, &mut bytes, &mut output)
}

/// A locked buffer of this length.
///
/// # Errors
///
/// [`Problem::SystemRefused`] if the system gives none.
fn buffer(length: usize) -> Result<SecretBuf, Problem> {
    SecretBuf::new(length).map_err(|_| Problem::SystemRefused)
}

/// Writes the login with the password at the start of `password`, or the usernames of several logins. `bytes`
/// has room for the hexadecimal form.
///
/// # Errors
///
/// [`Problem::NotShown`] if `output` does not take everything. When there is not one login to show, the
/// problem that says why.
fn show(
    found: Revealed,
    password: &SecretBuf,
    bytes: &mut SecretBuf,
    output: &mut impl Write,
) -> Result<(), Problem> {
    match found {
        Revealed::None => Err(Problem::NoLogin),
        Revealed::One {
            username,
            password_length,
        } => {
            let password = password.expose().get(..password_length);
            let password = password.ok_or(Problem::NotArrived)?;
            write_login(&username, password, bytes, output).map_err(|_| Problem::NotShown)
        }
        Revealed::Several(usernames) if usernames.is_empty() => Err(Problem::TooManyLogins),
        Revealed::Several(usernames) => {
            write_usernames(usernames, output)?;
            Err(Problem::SeveralLogins)
        }
    }
}

/// Writes a line for each of these usernames, in the order of the list.
///
/// # Errors
///
/// [`Problem::NotShown`] if `output` does not take everything.
pub(crate) fn write_usernames(
    mut usernames: Vec<String>,
    output: &mut impl Write,
) -> Result<(), Problem> {
    usernames.sort_by_cached_key(|username| sort_key(username));
    let lines: String = usernames.iter().map(|username| line(username)).collect();
    let written = output.write_all(lines.as_bytes());
    written.map_err(|_| Problem::NotShown)
}

/// The line for one of several usernames.
fn line(username: &str) -> String {
    if username.is_empty() {
        format!("{NO_USERNAME}\n")
    } else {
        format!("{}\n", visible(username))
    }
}

/// Writes the two lines of a login. The password goes to `output` straight from its buffer, or from `bytes`
/// if a terminal would not show it as it is.
///
/// # Errors
///
/// The error of `output`.
fn write_login(
    username: &str,
    password: &[u8],
    bytes: &mut SecretBuf,
    output: &mut impl Write,
) -> io::Result<()> {
    let (label, shown) = if str::from_utf8(password).is_ok_and(is_shown_as_it_is) {
        (PASSWORD, password)
    } else {
        (PASSWORD_BYTES, hexadecimal(password, bytes))
    };
    write!(output, "Username: {}\n{label}", visible(username))?;
    output.write_all(shown)?;
    output.write_all(b"\n")
}

/// Writes each byte as two digits into `room`, with a space between two bytes, and lends that text. `room`
/// has [`BYTE_ROOM`] bytes for each.
fn hexadecimal<'a>(password: &[u8], room: &'a mut SecretBuf) -> &'a [u8] {
    let (places, _) = room.expose_mut().as_chunks_mut::<BYTE_ROOM>();
    for (place, byte) in places.iter_mut().zip(password) {
        *place = [digit(byte >> 4), digit(byte & 0xf), b' '];
    }
    // Without the space behind the last byte.
    let length = password.len().saturating_mul(BYTE_ROOM).saturating_sub(1);
    room.expose().get(..length).unwrap_or_default()
}

/// The hexadecimal digit of a number below 16. It is made without formatting, which would leave a part of a
/// secret in memory that is not wiped.
const fn digit(number: u8) -> u8 {
    match number {
        0..=9 => number.wrapping_add(b'0'),
        _ => number.wrapping_add(b'a' - 10),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;
    use crate::hidden::{QUESTION, QUESTION_AGAIN};

    /// What [`show`] makes of this answer, with its output.
    fn shown(found: Revealed, password: &[u8]) -> (Result<(), Problem>, String) {
        let mut buffer = SecretBuf::new(LONGEST_PASSWORD).unwrap();
        buffer.expose_mut()[..password.len()].copy_from_slice(password);
        let mut bytes = SecretBuf::new(LONGEST_PASSWORD * BYTE_ROOM).unwrap();
        let mut output = Vec::new();
        let result = show(found, &buffer, &mut bytes, &mut output);
        (result, String::from_utf8(output).unwrap())
    }

    /// The output for a login that is shown.
    fn login(username: &str, password: &[u8]) -> String {
        let one = Revealed::One {
            username: username.to_owned(),
            password_length: password.len(),
        };
        let (result, output) = shown(one, password);
        assert_eq!(result, Ok(()));
        output
    }

    /// The output for several logins with one name.
    fn several(usernames: &[&str]) -> String {
        let usernames = usernames.iter().map(|username| (*username).to_owned());
        let (result, output) = shown(Revealed::Several(usernames.collect()), &[]);
        assert_eq!(result, Err(Problem::SeveralLogins));
        output
    }

    /// The words after `kexat get`.
    fn words(words: &[&[u8]]) -> Result<Words, Problem> {
        Words::read(words.iter().map(|word| OsStr::from_bytes(word).to_owned()))
    }

    #[test]
    fn a_name_comes_alone_or_with_a_username() {
        for wrong in [&[][..], &[&b"a"[..], b"b", b"c"], &[b"a", b"b", b""]] {
            assert_eq!(words(wrong), Err(Problem::Usage), "{wrong:?}");
        }
        for (typed, expected) in [
            (&[&b"made up"[..]][..], ("made up", None)),
            (&[b"made up", b"me"], ("made up", Some("me"))),
            (&[b"made up", b""], ("made up", Some(""))),
            (&[b"--name", b"--help"], ("--name", Some("--help"))),
        ] {
            assert_eq!(words(typed).unwrap().texts(), Ok(expected));
        }
    }

    #[test]
    fn a_word_that_no_login_can_have_finds_none() {
        let (longest, longer) = ([b'x'; 256], [b'x'; 257]);
        assert!(words(&[&longest, &longest]).unwrap().texts().is_ok());
        for wrong in [&b""[..], &longer, b"a\tb", b"a\xff"] {
            let typed = words(&[wrong]).unwrap();
            assert_eq!(typed.texts(), Err(Problem::NoLogin), "{wrong:?}");
        }
        for wrong in [&longer[..], b"a\x1b", b"\xff"] {
            let typed = words(&[b"made up", wrong]).unwrap();
            assert_eq!(typed.texts(), Err(Problem::NoLogin), "{wrong:?}");
        }
    }

    #[test]
    fn a_login_is_two_lines() {
        let output = login("me", b"made-up password 1!");
        assert_eq!(output, "Username: me\nPassword: made-up password 1!\n");
        assert_eq!(login("", b"made up"), "Username: \nPassword: made up\n");
        // A username with hidden signs is written as in the list.
        let output = login("a\u{1b}[2J\u{202e}b", b"made up");
        let expected = "Username: a\\u{1b}[2J\\u{202e}b\nPassword: made up\n";
        assert_eq!(output, expected);
    }

    #[test]
    fn a_password_is_shown_raw_only_if_a_terminal_shows_it_as_it_is() {
        for password in [
            "x",
            "two words",
            "Zürich \\ 東京 🔑",
            "100% \"quoted\" \\x1b",
            ":abc",
            &"x".repeat(LONGEST_PASSWORD),
        ] {
            let expected = format!("Username: me\nPassword: {password}\n");
            assert_eq!(login("me", password.as_bytes()), expected);
        }
        for (password, bytes) in [
            (&b"abc "[..], "61 62 63 20"),
            (b" a", "20 61"),
            (b"a  b", "61 20 20 62"),
            (b"a\nb", "61 0a 62"),
            (b"\x1b[2J", "1b 5b 32 4a"),
            (b"\x00", "00"),
            (b"a\xff", "61 ff"),
            ("a\u{200b}".as_bytes(), "61 e2 80 8b"),
            ("\u{5d0}1".as_bytes(), "d7 90 31"),
            (b"\\u{20}", "5c 75 7b 32 30 7d"),
            (b"shown):", "73 68 6f 77 6e 29 3a"),
        ] {
            let expected =
                format!("Username: me\nPassword, not as typed but as hexadecimal bytes: {bytes}\n");
            assert_eq!(login("me", password), expected);
        }
        let output = login("me", &[0xff; LONGEST_PASSWORD]);
        assert!(output.ends_with(&format!(": {}ff\n", "ff ".repeat(LONGEST_PASSWORD - 1))));
    }

    #[test]
    fn several_logins_show_their_usernames_in_the_order_of_the_list() {
        let output = several(&["zoe", "Anna", "", "anna", "a\nb"]);
        assert_eq!(output, "\"\"\na\\u{a}b\nAnna\nanna\nzoe\n");
    }

    #[test]
    fn without_a_login_nothing_is_written() {
        for (found, problem) in [
            (Revealed::None, Problem::NoLogin),
            (Revealed::Several(vec![]), Problem::TooManyLogins),
        ] {
            assert_eq!(shown(found, &[]), (Err(problem), String::new()));
        }
    }

    /// Each question is cut at every place, so that what this program writes itself could be one of its parts.
    #[test]
    fn no_output_holds_a_question_for_the_master_password() {
        for question in [QUESTION, QUESTION_AGAIN] {
            let question = question.to_str().unwrap().trim_end();
            for (cut, _) in question.char_indices() {
                let (start, end) = question.split_at(cut);
                for text in [
                    end.to_owned(),
                    format!("{start} {end}"),
                    format!("x{question}y"),
                ] {
                    let outputs = [
                        login(&text, text.as_bytes()),
                        login(start, text.as_bytes()),
                        several(&[start, &text]),
                    ];
                    for output in outputs {
                        for output in [output.replace('\n', ""), output] {
                            let words: Vec<_> = output.split_whitespace().collect();
                            assert!(!words.join(" ").contains(question), "{output}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_password_with_a_question_in_it_is_shown_in_hexadecimal() {
        for question in [QUESTION, QUESTION_AGAIN] {
            let question = question.to_str().unwrap();
            let end = question.trim_end();
            for password in [
                question.to_owned(),
                end.to_owned(),
                format!("x{question}y"),
                end.replace(' ', "\t"),
                end.replacen(' ', "\t", 1),
            ] {
                let bytes: Vec<_> = password.bytes().map(|byte| format!("{byte:02x}")).collect();
                let line = format!("{PASSWORD_BYTES}{}\n", bytes.join(" "));
                let output = login("me", password.as_bytes());
                assert_eq!(output, format!("Username: me\n{line}"));
            }
        }
    }

    #[test]
    fn an_output_that_does_not_take_everything_is_a_problem() {
        let password = SecretBuf::new(LONGEST_PASSWORD).unwrap();
        let mut bytes = SecretBuf::new(LONGEST_PASSWORD * BYTE_ROOM).unwrap();
        let one = Revealed::One {
            username: "me".to_owned(),
            password_length: 7,
        };
        let several = Revealed::Several(vec!["made up".to_owned(), "me".to_owned()]);
        for found in [one, several] {
            let mut room = [0; 5];
            let result = show(found, &password, &mut bytes, &mut room.as_mut_slice());
            assert_eq!(result, Err(Problem::NotShown));
        }
    }
}
