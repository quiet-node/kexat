//! What a person types without seeing it, and the questions for the master password (ADR 0060, amendment "the
//! master password in the messages of 0.0.1", points 1 and 9).

use std::ffi::CStr;
use std::fs::File;
use std::io::Write;

use kexat_sys::{HiddenError, LONGEST_HIDDEN, SecretBuf, read_hidden};
use kexat_types::MasterPassword;

use crate::problem::Problem;

/// What a person reads before choosing the master password.
pub(crate) const ADVICE: &str = "Choose several random words that you use nowhere else, 15 to 128 characters in all: if you forget them, the vault is lost.";

/// The questions for the master password. Programs that run `kexat` wait for exactly these texts, so no name
/// or username shows them: [`visible`](crate::visible::visible) changes one that would. A saved password is shown
/// as it is, also with a question in it (ADR 0060, amendment "`reveal` in 0.0.1", point 7).
pub(crate) const QUESTION: &CStr = c"Master password (not shown): ";
pub(crate) const QUESTION_AGAIN: &CStr = c"Master password again (not shown): ";

/// The room for an answer: the longest one and the two bytes more that [`read_hidden`] needs.
const HIDDEN_ROOM: usize = LONGEST_HIDDEN + 2;

/// Opens the terminal of this process. Each command does this first of all, and `kexat get` right after the
/// check of its output, so that without a terminal nothing is started and nothing waits.
///
/// # Errors
///
/// [`Problem::NoTerminal`] if there is none.
pub(crate) fn terminal() -> Result<File, Problem> {
    let terminal = File::options().read(true).write(true).open("/dev/tty");
    terminal.map_err(|_| Problem::NoTerminal)
}

/// Asks for a password, which the terminal does not show, and returns its buffer with its length. The
/// length is 0 after Enter alone and after Ctrl-D on an empty line.
///
/// A signal such as Ctrl-C ends this program inside the question, after the terminal shows again what is
/// typed. A terminal that is closed during the question can hand over a part of the password.
///
/// # Errors
///
/// [`Problem::SystemRefused`] without a buffer, and what `unread` makes of a question without an answer.
pub(crate) fn ask_hidden(
    question: &CStr,
    unread: impl FnOnce(HiddenError) -> Problem,
) -> Result<(SecretBuf, usize), Problem> {
    let mut answer = SecretBuf::new(HIDDEN_ROOM).map_err(|_| Problem::SystemRefused)?;
    let length = read_hidden(question, answer.expose_mut()).map_err(unread)?;
    Ok((answer, length))
}

/// Lends the first `length` bytes of a buffer.
///
/// # Errors
///
/// [`Problem::NoInput`] if the buffer is shorter, which no reader here reports.
pub(crate) fn filled(buffer: &SecretBuf, length: usize) -> Result<&[u8], Problem> {
    buffer.expose().get(..length).ok_or(Problem::NoInput)
}

/// A typed master password in its locked buffer, which the drop wipes. It has no `Debug`.
pub(crate) struct Entry {
    buffer: SecretBuf,
    length: usize,
    /// What a break of the rules means for the command.
    broken: Problem,
}

impl Entry {
    /// Asks once, for the vault that is there.
    ///
    /// # Errors
    ///
    /// Those of [`ask_hidden`] and [`unread`], with [`Problem::PasswordRefused`] for a broken rule.
    pub(crate) fn ask() -> Result<Self, Problem> {
        Self::ask_with(QUESTION, Problem::PasswordRefused)
    }

    /// Shows [`ADVICE`] and asks twice, for a new vault. Whether the two entries are the same is for `kexatd`
    /// to say (ADR 0060, the same amendment, point 6).
    ///
    /// # Errors
    ///
    /// Those of [`ask_hidden`] and [`unread`], with [`Problem::EntryRefused`] for a broken rule, and
    /// [`Problem::NoInput`] if the terminal does not take the advice.
    pub(crate) fn ask_twice(mut terminal: &File) -> Result<[Self; 2], Problem> {
        writeln!(terminal, "{ADVICE}").map_err(|_| Problem::NoInput)?;
        Ok([
            Self::ask_with(QUESTION, Problem::EntryRefused)?,
            Self::ask_with(QUESTION_AGAIN, Problem::EntryRefused)?,
        ])
    }

    /// Asks this question. `broken` is the problem of an entry that breaks a rule.
    fn ask_with(question: &CStr, broken: Problem) -> Result<Self, Problem> {
        let (buffer, length) = ask_hidden(question, |error| unread(error, broken))?;
        Ok(Self {
            buffer,
            length,
            broken,
        })
    }

    /// Lends the master password, if the entry keeps to the rules. So none that breaks them can be sent.
    ///
    /// # Errors
    ///
    /// The problem of a broken rule, which is the same for every rule.
    pub(crate) fn password(&self) -> Result<MasterPassword<'_>, Problem> {
        MasterPassword::new(filled(&self.buffer, self.length)?).map_err(|_| self.broken)
    }
}

/// The problem of a question for the master password that has no answer. An entry that is too long for the
/// terminal breaks a rule, and so does one with a NUL, because a NUL is no allowed character.
const fn unread(error: HiddenError, broken: Problem) -> Problem {
    match error {
        HiddenError::NoTerminal => Problem::NoTerminal,
        HiddenError::TooLong | HiddenError::Nul => broken,
        HiddenError::Failed => Problem::NoInput,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is lent of a made-up entry, or its problem.
    fn lent(typed: &[u8], broken: Problem) -> Result<Vec<u8>, Problem> {
        let mut buffer = SecretBuf::new(HIDDEN_ROOM).unwrap();
        buffer.expose_mut()[..typed.len()].copy_from_slice(typed);
        let entry = Entry {
            buffer,
            length: typed.len(),
            broken,
        };
        entry.password().map(|password| password.expose().to_vec())
    }

    /// Each entry here is made up.
    #[test]
    fn an_entry_that_breaks_a_rule_is_never_lent() {
        let (short, long) = ("x".repeat(14), "x".repeat(129));
        for broken in [Problem::PasswordRefused, Problem::EntryRefused] {
            for entry in [
                "",
                &short,
                &long,
                "made up\tfor a test",
                "made up\u{7f}for a test",
                "made \u{fc}p for a test",
            ] {
                assert_eq!(lent(entry.as_bytes(), broken), Err(broken), "{entry:?}");
            }
            for entry in ["x".repeat(15), "x".repeat(128), " made up, ~ 15! ".into()] {
                assert_eq!(lent(entry.as_bytes(), broken), Ok(entry.into_bytes()));
            }
        }
    }

    #[test]
    fn a_master_password_that_is_not_read_has_its_problem() {
        for broken in [Problem::PasswordRefused, Problem::EntryRefused] {
            for (error, problem) in [
                (HiddenError::NoTerminal, Problem::NoTerminal),
                (HiddenError::TooLong, broken),
                (HiddenError::Nul, broken),
                (HiddenError::Failed, Problem::NoInput),
            ] {
                assert_eq!(unread(error, broken), problem);
            }
        }
    }

    /// Programs that run `kexat` wait for these texts (ADR 0060, the same amendment, point 9).
    #[test]
    fn the_questions_have_their_exact_texts() {
        assert_eq!(QUESTION, c"Master password (not shown): ");
        assert_eq!(QUESTION_AGAIN, c"Master password again (not shown): ");
        assert_eq!(
            ADVICE,
            "Choose several random words that you use nowhere else, 15 to 128 characters in all: if you forget them, the vault is lost."
        );
    }
}
