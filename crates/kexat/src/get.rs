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
use crate::visible::visible;
use crate::{client, ready_vault};

/// How a line names the login without a username. The same is typed to ask for it.
const NO_USERNAME: &str = "\"\"";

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
    let mut password = SecretBuf::new(LONGEST_PASSWORD).map_err(|_| Problem::SystemRefused)?;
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
    show(found, &password, &mut output)
}

/// Writes the login with the password at the start of `password`, or the usernames of several logins.
///
/// # Errors
///
/// [`Problem::NotShown`] if `output` does not take everything. When there is not one login to show, the
/// problem that says why.
fn show(found: Revealed, password: &SecretBuf, output: &mut impl Write) -> Result<(), Problem> {
    match found {
        Revealed::None => Err(Problem::NoLogin),
        Revealed::One {
            username,
            password_length,
        } => {
            let password = password.expose().get(..password_length);
            let password = password.ok_or(Problem::NotArrived)?;
            write_login(&username, password, output).map_err(|_| Problem::NotShown)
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

/// The line for one of several usernames. A saved username that is itself [`NO_USERNAME`] has its first quote
/// written as its number, because a person who takes one login for the other deletes the wrong one (ADR 0059,
/// amendment "`kexat change` and `kexat delete`", point 4).
fn line(username: &str) -> String {
    match username {
        "" => format!("{NO_USERNAME}\n"),
        NO_USERNAME => format!("{}\"\n", '"'.escape_unicode()),
        _ => format!("{}\n", visible(username)),
    }
}

/// Writes the two lines of a login. The password goes to `output` straight from its buffer, each byte as it was
/// saved (ADR 0059, amendment "what `kexat get` shows", point 3).
///
/// # Errors
///
/// The error of `output`.
fn write_login(username: &str, password: &[u8], output: &mut impl Write) -> io::Result<()> {
    write!(output, "Username: {}\nPassword: ", visible(username))?;
    output.write_all(password)?;
    output.write_all(b"\n")
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;
    use crate::hidden::{QUESTION, QUESTION_AGAIN};

    /// What [`show`] makes of this answer, with its output.
    fn shown(found: Revealed, password: &[u8]) -> (Result<(), Problem>, Vec<u8>) {
        let mut buffer = SecretBuf::new(LONGEST_PASSWORD).unwrap();
        buffer.expose_mut()[..password.len()].copy_from_slice(password);
        let mut output = Vec::new();
        let result = show(found, &buffer, &mut output);
        (result, output)
    }

    /// The output for a login that is shown.
    fn login(username: &str, password: &[u8]) -> Vec<u8> {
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
        String::from_utf8(output).unwrap()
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
        for (username, expected) in [
            ("me", "Username: me\nPassword: made-up password 1!\n"),
            ("", "Username: \nPassword: made-up password 1!\n"),
            // A username with hidden signs is written as in the list.
            (
                "a\u{1b}[2J\u{202e}b",
                "Username: a\\u{1b}[2J\\u{202e}b\nPassword: made-up password 1!\n",
            ),
        ] {
            let output = login(username, b"made-up password 1!");
            assert_eq!(output, expected.as_bytes());
        }
    }

    #[test]
    fn a_password_is_written_as_it_was_saved() {
        for password in [
            &b"x"[..],
            b"a  b",
            b" a",
            b"a ",
            b"\\u{20}",
            b"a\x1b[2J\x00\nb",
            b"a\xff",
            "Z\u{fc}rich \u{5d0}\u{200b}".as_bytes(),
            QUESTION.to_bytes(),
            QUESTION_AGAIN.to_bytes(),
            &[b'x'; LONGEST_PASSWORD],
            &[0xff; LONGEST_PASSWORD],
        ] {
            let expected = [b"Username: me\nPassword: ", password, b"\n"].concat();
            assert_eq!(login("me", password), expected);
        }
    }

    #[test]
    fn several_logins_show_their_usernames_in_the_order_of_the_list() {
        let output = several(&["zoe", "Anna", "", "anna", "a\nb"]);
        assert_eq!(output, "\"\"\na\\u{a}b\nAnna\nanna\nzoe\n");
    }

    #[test]
    fn a_saved_username_of_two_quotes_does_not_read_as_no_username() {
        let lines = ["", "\"\"", "\\u{22}\""].map(line);
        assert_eq!(lines, ["\"\"\n", "\\u{22}\"\n", "\\u{5c}u{22}\"\n"]);
    }

    #[test]
    fn without_a_login_nothing_is_written() {
        for (found, problem) in [
            (Revealed::None, Problem::NoLogin),
            (Revealed::Several(vec![]), Problem::TooManyLogins),
        ] {
            assert_eq!(shown(found, &[]), (Err(problem), vec![]));
        }
    }

    #[test]
    fn no_username_alone_shows_a_question_for_the_master_password() {
        for question in [QUESTION, QUESTION_AGAIN] {
            let question = question.to_str().unwrap().trim_end();
            for text in [question.to_owned(), format!("my {question} me")] {
                let one = String::from_utf8(login(&text, b"made up")).unwrap();
                for output in [one, several(&[&text, "me"])] {
                    assert!(output.contains("(not shown)\\u{3a}"), "{output}");
                    assert!(!output.contains(question), "{output}");
                }
            }
        }
    }

    #[test]
    fn an_output_that_does_not_take_everything_is_a_problem() {
        let password = SecretBuf::new(LONGEST_PASSWORD).unwrap();
        let one = Revealed::One {
            username: "me".to_owned(),
            password_length: 7,
        };
        let several = Revealed::Several(vec!["made up".to_owned(), "me".to_owned()]);
        for found in [one, several] {
            let mut room = [0; 5];
            let result = show(found, &password, &mut room.as_mut_slice());
            assert_eq!(result, Err(Problem::NotShown));
        }
    }
}
