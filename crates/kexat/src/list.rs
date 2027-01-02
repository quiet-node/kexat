//! `kexat list`: one line for each saved login, with its name and its username and never with its password.

use std::io::{self, Write};

use kexat_ipc::message::ListedLogin;
use kexat_ipc::stream::FRAME_TIME;

use crate::hidden::{self, Entry};
use crate::problem::Problem;
use crate::visible::visible;
use crate::{client, ready_vault};

/// What a person reads when the vault has no login.
const EMPTY: &str = "No secrets saved yet.";

/// Shows the saved logins. It writes nothing before the whole list is there.
///
/// # Errors
///
/// Those of [`hidden::terminal`], [`ready_vault`], [`Entry::ask`], [`Entry::password`], [`client::list`] and
/// [`show`].
pub(crate) fn list() -> Result<(), Problem> {
    hidden::terminal()?;
    let stream = ready_vault()?;
    let entry = Entry::ask()?;
    let logins = client::list(stream, FRAME_TIME, &entry.password()?)?;
    // Every part has needed it, and nothing after them does.
    drop(entry);
    if logins.is_empty() {
        // An empty output is the whole answer for a program, so this is only for a person.
        let _ = writeln!(io::stderr(), "{EMPTY}");
    }
    show(logins, &mut io::stdout().lock())
}

/// Writes the lines of the logins: the name, a tab and the username. They are sorted by the name, then by the
/// username, and upper and lower case count only when two texts are equal without them.
///
/// # Errors
///
/// [`Problem::NotShown`] if `output` does not take everything, as on a full disk.
fn show(mut logins: Vec<ListedLogin>, output: &mut impl Write) -> Result<(), Problem> {
    logins.sort_by_cached_key(|login| [login.name.as_str(), &login.username].map(sort_key));
    let lines: String = logins
        .iter()
        .map(|login| format!("{}\t{}\n", visible(&login.name), visible(&login.username)))
        .collect();
    output
        .write_all(lines.as_bytes())
        .and_then(|()| output.flush())
        .map_err(|_| Problem::NotShown)
}

/// What decides the place of a text: its lower case, then the text itself.
pub(crate) fn sort_key(text: &str) -> (String, String) {
    (text.to_lowercase(), text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines for logins with these names and usernames.
    fn shown(logins: &[(&str, &str)]) -> String {
        let login = |(name, username): &(&str, &str)| ListedLogin {
            id: [7; 16],
            name: (*name).to_owned(),
            username: (*username).to_owned(),
        };
        let mut output = Vec::new();
        show(logins.iter().map(login).collect(), &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn a_login_is_one_line_with_a_tab_also_without_a_username() {
        assert_eq!(shown(&[]), "");
        assert_eq!(shown(&[("site", "me")]), "site\tme\n");
        assert_eq!(shown(&[("site", "")]), "site\t\n");
    }

    #[test]
    fn the_lines_are_sorted_by_name_then_by_username() {
        let sorted = [
            ("10 cars", "me"),
            ("apple", "me"),
            ("Bank", ""),
            ("Bank", "anna"),
            ("Bank", "Anna B"),
            ("Bank", "zoe"),
            ("bank", "anna"),
            ("bank two", "anna"),
            ("Zoo", "me"),
            ("Éclair", "me"),
            ("éclair", "me"),
            ("東京", "me"),
        ];
        let lines: String = sorted.iter().map(|(a, b)| format!("{a}\t{b}\n")).collect();
        let mut logins = sorted;
        for _ in 0..logins.len() {
            logins.rotate_left(1);
            assert_eq!(shown(&logins), lines);
            logins.reverse();
            assert_eq!(shown(&logins), lines);
        }
    }

    #[test]
    fn no_name_and_no_username_makes_a_second_line_or_a_second_tab() {
        let logins = [("a\nb\u{2028}c", "d\te\u{202e}f")];
        assert_eq!(shown(&logins), "a\\u{a}b\\u{2028}c\td\\u{9}e\\u{202e}f\n");
    }

    /// Nor does a name together with the username, also when a terminal shows the tab as spaces or, at the end
    /// of a row, as nothing. Each question is cut at every place.
    #[test]
    fn no_line_holds_a_question_for_the_master_password() {
        for question in [hidden::QUESTION, hidden::QUESTION_AGAIN] {
            let question = question.to_str().unwrap().trim_end();
            let middle = format!("my {question} me");
            for (cut, _) in question.char_indices() {
                let (start, end) = question.split_at(cut);
                for login in [
                    (start, end),
                    (start.trim_end(), end.trim_start()),
                    (middle.as_str(), middle.as_str()),
                    (question, ""),
                ] {
                    let line = shown(&[login]);
                    for line in [line.replace('\t', ""), line] {
                        let words: Vec<_> = line.split_whitespace().collect();
                        assert!(!words.join(" ").contains(question), "{line}");
                    }
                }
            }
        }
    }

    #[test]
    fn an_output_that_does_not_take_everything_is_a_problem() {
        let mut room = [0; 5];
        let login = ListedLogin {
            id: [7; 16],
            name: "site".to_owned(),
            username: "me".to_owned(),
        };
        let result = show(vec![login], &mut room.as_mut_slice());
        assert_eq!(result, Err(Problem::NotShown));
    }
}
