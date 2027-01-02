//! `kexat change` and `kexat delete`: a new password for one saved login, or its end (ADR 0059, amendment
//! "`kexat change` and `kexat delete`").

use std::io::{self, Write};

use kexat_ipc::message::Edited;
use kexat_ipc::stream::FRAME_TIME;
use kexat_sys::HiddenError;

use crate::add::{ask_password, unread};
use crate::get::{Words, write_usernames};
use crate::hidden::{self, Entry, filled};
use crate::problem::Problem;
use crate::visible::visible;
use crate::{client, ready_vault};

/// What a person reads in the terminal before the first question of each command, behind [`target_lines`].
const BEFORE_CHANGE: &str = "Change it on the website first. Kexat cannot undo this.\n";
const BEFORE_DELETE: &str = "Kexat cannot undo this.\n";

/// Replaces the password of the login that the words name in full.
///
/// # Errors
///
/// The reason why nothing was changed, or [`Problem::ChangeUnknown`].
pub(crate) fn change(words: &Words) -> Result<(), Problem> {
    edit(words, true)
}

/// Deletes the login that the words name in full.
///
/// # Errors
///
/// The reason why nothing was deleted, or [`Problem::DeleteUnknown`].
pub(crate) fn delete(words: &Words) -> Result<(), Problem> {
    edit(words, false)
}

/// Changes or deletes a login, and tells the person so. The master password is asked last, and typing it is
/// the yes to what the terminal says before. The order of the steps is point 3 of the amendment.
///
/// # Errors
///
/// As [`change`] and [`delete`].
fn edit(words: &Words, changes: bool) -> Result<(), Problem> {
    let mut terminal = hidden::terminal()?;
    let (name, username) = words.texts().map_err(|_| Problem::NoTarget)?;
    let stream = ready_vault()?;
    let notice = if changes {
        BEFORE_CHANGE
    } else {
        BEFORE_DELETE
    };
    let notice = target_lines(name, username) + notice;
    terminal
        .write_all(notice.as_bytes())
        .map_err(|_| Problem::NoInput)?;
    let new = if changes {
        Some(ask_password(c"New password (not shown): ", unread_new)?)
    } else {
        None
    };
    // `kexatd` compares the two entries (ADR 0045, amendment "the passwords and the search of `kexat change` and
    // `kexat delete`", point 2).
    let passwords = match &new {
        Some([(first, length), (again, again_length)]) => {
            Some([filled(first, *length)?, filled(again, *again_length)?])
        }
        None => None,
    };
    let entry = Entry::ask()?;
    let target = (name, username);
    let edited = client::edit(stream, FRAME_TIME, target, passwords, &entry.password()?)?;
    let done = if changes { "Changed" } else { "Deleted" };
    show(edited, done, target, &mut io::stdout())
}

/// The two lines that show which login the words mean. They come from the words as they arrived, because a
/// shell can make an empty username of what was typed (ADR 0059, amendment "`kexat change` and `kexat delete`",
/// point 4). A name alone means a login without a username. Its line has no colon, and that of a username has.
fn target_lines(name: &str, username: Option<&str>) -> String {
    let name = visible(name);
    match username.filter(|text| !text.is_empty()) {
        Some(username) => format!("Name: {name}\nUsername: {}\n", visible(username)),
        None => format!("Name: {name}\nNo username\n"),
    }
}

/// The problem of a question for the new password that has no answer. A longer one cannot come from standard
/// input here, as it can in `kexat add`.
const fn unread_new(error: HiddenError) -> Problem {
    match unread(error) {
        Problem::LongTyped => Problem::LongNew,
        problem => problem,
    }
}

/// Writes the line for a login that was changed or deleted, or the usernames that the name alone can mean.
///
/// # Errors
///
/// When nothing was changed, the problem that says why, or [`Problem::NotShown`] if `output` does not take the
/// usernames.
fn show(
    edited: Edited,
    done: &str,
    (name, username): (&str, Option<&str>),
    output: &mut impl Write,
) -> Result<(), Problem> {
    match edited {
        Edited::Done => {
            let name = visible(name);
            let line = match username.filter(|text| !text.is_empty()) {
                Some(username) => format!("{done}: {name}, {}\n", visible(username)),
                None => format!("{done}: {name}\n"),
            };
            // It is done also when nobody can read this, so the exit code stays 0.
            let _ = output.write_all(line.as_bytes());
            Ok(())
        }
        Edited::EntriesDiffer => Err(Problem::PasswordsDiffer),
        Edited::NoLogin => Err(Problem::NoTarget),
        Edited::NotInFull(usernames) if usernames.is_empty() => Err(Problem::TooManyTargets),
        Edited::NotInFull(usernames) => {
            write_usernames(usernames, output)?;
            Err(Problem::NotInFull)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What [`show`] makes of this answer, with its output.
    fn shown(edited: Edited, login: (&str, Option<&str>)) -> (Result<(), Problem>, String) {
        let mut output = Vec::new();
        let result = show(edited, "Changed", login, &mut output);
        (result, String::from_utf8(output).unwrap())
    }

    #[test]
    fn the_lines_before_the_first_question_name_one_login() {
        for (name, username, lines) in [
            ("made up", Some("me"), "Name: made up\nUsername: me\n"),
            ("made up", Some(""), "Name: made up\nNo username\n"),
            ("made up", None, "Name: made up\nNo username\n"),
            (
                "made up, me",
                Some("No username"),
                "Name: made up, me\nUsername: No username\n",
            ),
            (
                "made\u{202e}up",
                Some("\"\" "),
                "Name: made\\u{202e}up\nUsername: \"\"\\u{20}\n",
            ),
        ] {
            assert_eq!(target_lines(name, username), lines);
        }
    }

    #[test]
    fn the_line_names_the_login_as_the_list_shows_it() {
        for (login, line) in [
            (("made up", Some("me")), "Changed: made up, me\n"),
            (("made up", Some("")), "Changed: made up\n"),
            (("made up", None), "Changed: made up\n"),
            (
                ("made\u{202e}up", Some(" me")),
                "Changed: made\\u{202e}up, \\u{20}me\n",
            ),
        ] {
            assert_eq!(shown(Edited::Done, login), (Ok(()), line.to_owned()));
        }
        // Nobody reads the line, and the login is changed all the same.
        let login = ("made up", None);
        let mut full = &mut [0_u8; 3][..];
        assert_eq!(show(Edited::Done, "Changed", login, &mut full), Ok(()));
    }

    #[test]
    fn a_login_that_is_not_named_in_full_shows_the_usernames() {
        let login = ("made up", None);
        let usernames = ["you", "\"\"", "", "Me"].map(str::to_owned).to_vec();
        let (result, output) = shown(Edited::NotInFull(usernames.clone()), login);
        assert_eq!(result, Err(Problem::NotInFull));
        assert_eq!(output, "\"\"\n\\u{22}\"\nMe\nyou\n");
        let mut full = &mut [0_u8; 3][..];
        let result = show(Edited::NotInFull(usernames), "Changed", login, &mut full);
        assert_eq!(result, Err(Problem::NotShown));
        for (edited, problem) in [
            (Edited::NoLogin, Problem::NoTarget),
            (Edited::NotInFull(vec![]), Problem::TooManyTargets),
        ] {
            assert_eq!(shown(edited, login), (Err(problem), String::new()));
        }
    }

    #[test]
    fn a_new_password_that_cannot_be_read_has_its_problem() {
        for (error, problem) in [
            (HiddenError::NoTerminal, Problem::NoTerminal),
            (HiddenError::TooLong, Problem::LongNew),
            (HiddenError::Nul, Problem::NoInput),
            (HiddenError::Failed, Problem::NoInput),
        ] {
            assert_eq!(unread_new(error), problem);
        }
    }
}
