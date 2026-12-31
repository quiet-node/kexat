//! The way of a password from the terminal or a pipe into locked memory, and back out, and the
//! question before one is replaced or deleted.

use std::fs::{File, OpenOptions};
use std::io::{self, IsTerminal, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::process::{Command, Stdio};

use kexat_ipc::{LONGEST_PASSWORD, is_password};
use kexat_sys::SecretBuf;
use kexat_types::{BorrowedSecret, RecordKind};

use crate::problem::Problem;

/// The byte of Ctrl-C.
const CTRL_C: u8 = 0x03;
/// The byte of Ctrl-D.
const CTRL_D: u8 = 0x04;
/// The byte of Ctrl-U.
const CTRL_U: u8 = 0x15;
/// The bytes that the backspace key can send.
const BACKSPACE: [u8; 2] = [0x08, 0x7F];

/// Reads a password once: from the terminal without showing it, or from a pipe.
///
/// # Errors
///
/// [`Problem::BadPassword`], [`Problem::Cancelled`] or [`Problem::NotRead`].
pub(crate) fn read(kind: RecordKind) -> Result<SecretBuf, Problem> {
    if io::stdin().is_terminal() {
        let tty = OpenOptions::new().read(true).write(true).open("/dev/tty");
        typed(&tty.map_err(|_| Problem::NotRead)?, kind)
    } else {
        // The standard reader would keep a copy in memory that nobody wipes.
        let mut pipe = unbuffered(io::stdin().as_fd()).map_err(|_| Problem::NotRead)?;
        piped(&mut pipe)
    }
}

/// Asks a question on the terminal, and goes on only if the next key is `y`. What was typed before the
/// question is no answer to it. It waits without a limit, so no connection to `kexatd` may be open.
///
/// # Errors
///
/// [`Problem::NoTerminal`] if nobody can be asked, [`Problem::Declined`] after any other key, and
/// [`Problem::NotRead`] or [`Problem::Terminal`].
pub(crate) fn confirm(question: &str) -> Result<(), Problem> {
    let tty = OpenOptions::new().read(true).write(true).open("/dev/tty");
    let tty = tty.map_err(|_| Problem::NoTerminal)?;
    asked(&tty, &format!("{question} [y/N] "), |terminal| {
        let mut key = [0];
        let read = terminal.read(&mut key);
        match (read, key) {
            (Ok(1), [b'y' | b'Y']) => Ok(()),
            _ => Err(Problem::Declined),
        }
    })
}

/// Writes the password to standard output, and ends the line on a terminal.
///
/// # Errors
///
/// [`Problem::Output`].
pub(crate) fn show(value: &SecretBuf) -> Result<(), Problem> {
    let write = || {
        // The standard writer would keep a copy in memory that nobody wipes.
        let mut output = unbuffered(io::stdout().as_fd())?;
        output.write_all(value.expose())?;
        if output.is_terminal() {
            output.write_all(b"\n")?;
        }
        Ok(())
    };
    write().map_err(|_: io::Error| Problem::Output)
}

/// The same open file without a buffer.
fn unbuffered(file: BorrowedFd<'_>) -> io::Result<File> {
    file.try_clone_to_owned().map(File::from)
}

/// What the secret of a record is called.
pub(crate) fn word(kind: RecordKind) -> &'static str {
    match kind {
        RecordKind::Login => "password",
        RecordKind::ApiKey => "API key",
    }
}

/// Asks for a password or an API key on the terminal.
fn typed(tty: &File, kind: RecordKind) -> Result<SecretBuf, Problem> {
    let question = format!("Type the {} (not shown, Ctrl-U clears it): ", word(kind));
    asked(tty, &question, |terminal| keys(terminal))
}

/// Writes a question on the terminal and reads the answer, whose keys are not shown.
fn asked<T>(
    tty: &File,
    question: &str,
    answer: impl FnOnce(&mut &File) -> Result<T, Problem>,
) -> Result<T, Problem> {
    let hidden = Hidden::new(tty).map_err(|_| Problem::NotRead)?;
    let mut terminal = tty;
    let asked = terminal.write_all(question.as_bytes());
    let read = asked
        .map_err(|_| Problem::NotRead)
        .and_then(|()| answer(&mut terminal));
    let shown = hidden.end();
    // The Enter key was not shown either.
    let ended = terminal.write_all(b"\n");
    shown.map_err(|_| Problem::Terminal)?;
    let value = read?;
    ended.map_err(|_| Problem::NotRead)?;
    Ok(value)
}

/// Reads what is typed up to the Enter key. It takes each key as it comes, since a terminal that
/// collects a whole line drops what the line has beyond a limit of its own.
fn keys(terminal: &mut impl Read) -> Result<SecretBuf, Problem> {
    let mut typed = buffer(0)?;
    let mut length = 0_usize;
    let mut is_too_long = false;
    let mut key = SecretBuf::new(1).map_err(|_| Problem::System)?;
    loop {
        match terminal.read(key.expose_mut()) {
            // The terminal is gone.
            Ok(0) => return Err(Problem::Cancelled),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(Problem::NotRead),
        }
        match key.expose().first().copied().unwrap_or_default() {
            CTRL_C | CTRL_D => return Err(Problem::Cancelled),
            b'\n' | b'\r' if is_too_long => return Err(Problem::BadPassword),
            b'\n' | b'\r' => return exact(typed.expose().get(..length).unwrap_or_default()),
            CTRL_U => (length, is_too_long) = (0, false),
            erase if BACKSPACE.contains(&erase) => {
                let kept = typed.expose().get(..length).unwrap_or_default();
                length = without_last(kept);
            }
            byte => match typed.expose_mut().get_mut(length) {
                Some(place) => {
                    *place = byte;
                    length = length.checked_add(1).ok_or(Problem::BadPassword)?;
                }
                None => is_too_long = true,
            },
        }
    }
}

/// The length of the text without its last character, which can have several bytes.
fn without_last(text: &[u8]) -> usize {
    let is_start = |byte: &u8| byte & 0xC0 != 0x80;
    text.iter().rposition(is_start).unwrap_or(0)
}

/// Reads a pipe to its end. Returns the password without the end of the line.
fn piped(pipe: &mut impl Read) -> Result<SecretBuf, Problem> {
    // One byte for the end of the line, and one that shows that there is more.
    let mut all = buffer(2)?;
    let mut length = 0_usize;
    loop {
        let free = all.expose_mut().get_mut(length..).unwrap_or_default();
        if free.is_empty() {
            return Err(Problem::BadPassword);
        }
        match pipe.read(free) {
            Ok(0) => break,
            Ok(count) => length = length.checked_add(count).ok_or(Problem::NotRead)?,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Problem::NotRead),
        }
    }
    let read = all.expose().get(..length).unwrap_or_default();
    exact(read.strip_suffix(b"\n").unwrap_or(read))
}

/// Locked memory for the longest password and `more` bytes.
fn buffer(more: usize) -> Result<SecretBuf, Problem> {
    let length = usize::try_from(LONGEST_PASSWORD).ok();
    let length = length.and_then(|length| length.checked_add(more));
    SecretBuf::new(length.ok_or(Problem::System)?).map_err(|_| Problem::System)
}

/// Checks the password and copies it into locked memory of its own length.
fn exact(value: &[u8]) -> Result<SecretBuf, Problem> {
    if !is_password(&BorrowedSecret::new(value)) {
        return Err(Problem::BadPassword);
    }
    let mut exact = SecretBuf::new(value.len()).map_err(|_| Problem::System)?;
    exact.expose_mut().copy_from_slice(value);
    Ok(exact)
}

/// The terminal while it does not show what is typed. It is as before once this value is dropped.
struct Hidden<'a> {
    tty: &'a File,
    before: String,
    ended: bool,
}

impl<'a> Hidden<'a> {
    /// Stops the terminal from showing what is typed and from acting on keys. Ctrl-C and Ctrl-Z are
    /// keys like the others then, so that they cannot leave the terminal as it is now. What was
    /// typed before is thrown away: a command that was pasted along must not become the password.
    fn new(tty: &'a File) -> io::Result<Self> {
        let before = stty(tty, &["-g"])?;
        let hidden = Self {
            tty,
            before: before.trim_end().to_owned(),
            ended: false,
        };
        stty(tty, &["-echo", "-isig", "-icanon"])?;
        hidden.throw_away()?;
        stty(tty, &["min", "1", "time", "0"])?;
        Ok(hidden)
    }

    /// Throws away what waits in the terminal, until nothing came for a tenth of a second.
    fn throw_away(&self) -> io::Result<()> {
        stty(self.tty, &["min", "0", "time", "1"])?;
        let mut waiting = buffer(0).map_err(|_| io::ErrorKind::OutOfMemory)?;
        let mut tty = self.tty;
        while tty.read(waiting.expose_mut())? != 0 {}
        Ok(())
    }

    /// Puts the terminal back, and says whether that worked. What was pasted behind the Enter key is
    /// thrown away before, since the shell would run it as a command.
    fn end(mut self) -> io::Result<()> {
        let thrown = self.throw_away();
        stty(self.tty, &[&self.before])?;
        self.ended = true;
        thrown
    }
}

impl Drop for Hidden<'_> {
    fn drop(&mut self) {
        if !self.ended {
            // The way out with another problem, or a second try.
            let _ = stty(self.tty, &[&self.before]);
        }
    }
}

/// Runs the terminal settings program of the system on the terminal and returns what it prints. The
/// system call behind it would need `unsafe` code.
fn stty(tty: &File, arguments: &[&str]) -> io::Result<String> {
    let output = Command::new("/bin/stty")
        .args(arguments)
        .env_clear()
        .stdin(tty.try_clone()?)
        .stderr(Stdio::null())
        .output()?;
    if !output.status.success() {
        return Err(io::ErrorKind::Other.into());
    }
    String::from_utf8(output.stdout).map_err(|_| io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader that gives its parts one after the other, as a terminal or a slow pipe does.
    struct Parts(Vec<&'static [u8]>);

    impl Read for Parts {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Ok(0);
            }
            let part = self.0.remove(0);
            buffer[..part.len()].copy_from_slice(part);
            Ok(part.len())
        }
    }

    fn from_pipe(parts: &[&'static [u8]]) -> Result<Vec<u8>, Problem> {
        piped(&mut Parts(parts.to_vec())).map(|value| value.expose().to_vec())
    }

    fn from_keys(mut input: &[u8]) -> Result<Vec<u8>, Problem> {
        keys(&mut input).map(|value| value.expose().to_vec())
    }

    #[test]
    fn a_pipe_is_read_to_its_end_and_loses_one_line_end() {
        assert_eq!(from_pipe(&[b"made", b"-up\n"]), Ok(b"made-up".to_vec()));
        assert_eq!(from_pipe(&[b"made-up"]), Ok(b"made-up".to_vec()));
        let refused: [&[&[u8]]; 6] = [
            &[b"two\n", b"lines\n"],
            &[b"made-up\n\n"],
            &[b"made-up\r\n"],
            &[b"\n"],
            &[],
            &[b"\xff"],
        ];
        for bad in refused {
            assert_eq!(from_pipe(bad), Err(Problem::BadPassword), "{bad:?}");
        }
    }

    #[test]
    fn typing_ends_with_the_enter_key() {
        for input in [b"made-up\nnext", b"made-up\rnext"] {
            assert_eq!(from_keys(input), Ok(b"made-up".to_vec()));
        }
        // Without a character, with one that is no text, and with Ctrl-Z, which is a key here.
        for bad in [&b"\n"[..], b"\xff\n", b"made\x1a-up\n"] {
            assert_eq!(from_keys(bad), Err(Problem::BadPassword), "{bad:?}");
        }
        for cancel in [&b"made\x03-up\n"[..], b"\x03", b"made\x04\n", b"made", b""] {
            assert_eq!(from_keys(cancel), Err(Problem::Cancelled), "{cancel:?}");
        }
    }

    #[test]
    fn backspace_takes_a_whole_character_and_ctrl_u_all() {
        for (input, value) in [
            ("made-upx\x7f\n", "made-up"),
            ("made-upé€\x7f\x08\n", "made-up"),
            ("é\x7f\x7f\x7fmade-up\n", "made-up"),
            ("other\x15made-up\n", "made-up"),
        ] {
            assert_eq!(from_keys(input.as_bytes()), Ok(value.into()), "{input:?}");
        }
        assert_eq!(from_keys("é\x7f\n".as_bytes()), Err(Problem::BadPassword));
    }

    #[test]
    fn typing_and_a_pipe_have_the_same_longest_password() {
        for (length, fits) in [
            (1_024, true),
            (1_025, false),
            (1_026, false),
            (5_000, false),
        ] {
            let text = "a".repeat(length);
            let line = format!("{text}\n");
            assert_eq!(piped(&mut text.as_bytes()).is_ok(), fits, "{length}");
            assert_eq!(piped(&mut line.as_bytes()).is_ok(), fits, "{length}");
            assert_eq!(keys(&mut line.as_bytes()).is_ok(), fits, "{length}");
        }
        // Backspace cannot tell how much was dropped, so only Ctrl-U makes room again.
        let long = "a".repeat(1_025);
        let erased = format!("{long}\x7f\x7f\n");
        assert_eq!(from_keys(erased.as_bytes()), Err(Problem::BadPassword));
        let cleared = format!("{long}\x15made-up\n");
        assert_eq!(from_keys(cleared.as_bytes()), Ok(b"made-up".to_vec()));
    }
}
