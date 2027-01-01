//! An answer that a person types at the terminal without seeing it, read by the function
//! `readpassphrase` of macOS. What is said here about that function is from its source in Libc
//! 1752.120.2, `gen/FreeBSD/readpassphrase.c`.

use std::ffi::CStr;

use zeroize::Zeroize;

/// The most bytes that an answer can have. The line mode of the macOS terminal holds 1,024 bytes with
/// the Enter, so the limit is below that: an answer over it still arrives, and is refused.
pub const LONGEST_HIDDEN: usize = 1_000;

/// Room for one byte more than the longest answer, which shows that an answer is too long, and for
/// the NUL after it.
const SMALLEST_BUFFER: usize = LONGEST_HIDDEN + 2;

/// What the buffer holds before the call. It is not 0, so each NUL in the buffer was typed or stands
/// at the end of an answer.
const NOT_WRITTEN: u8 = 0xFF;

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenError {
    /// The process has no terminal, or it cannot be opened. Always so on other systems than macOS.
    NoTerminal,
    /// The answer has more than [`LONGEST_HIDDEN`] bytes.
    TooLong,
    /// There is a NUL beside the one at the end, so where the answer ends is not known. The person
    /// typed it, or stopped the program during the answer, and it is left from before that.
    Nul,
    /// The buffer is too small, or the system could not read the answer.
    Failed,
}

/// Shows the prompt at the terminal and reads a line with the echo off. Returns the length of the
/// answer, which is at the start of the buffer, without the Enter. Standard input is never read. The
/// buffer needs at least two bytes more than [`LONGEST_HIDDEN`].
///
/// - macOS does not say when it cannot switch the echo off. The answer is then seen on the screen.
/// - Ctrl-D on an empty line ends the answer as Enter does, so an empty answer can mean either. After
///   typed bytes, the first Ctrl-D only hands them over, and a second one right after it ends the answer.
/// - Once 1,024 bytes are typed, the terminal drops every further one, Enter too. The question stays
///   open until the person erases some or ends the program with Ctrl-C.
/// - A signal such as Ctrl-C takes effect after the settings of the terminal are back. After Ctrl-Z
///   and the return to the foreground, the question is asked anew.
/// - Only one thread reads at a time. Another one waits until the first has its answer.
///
/// # Errors
///
/// See [`HiddenError`]. The whole buffer is then wiped.
pub fn read_hidden(prompt: &CStr, buffer: &mut [u8]) -> Result<usize, HiddenError> {
    buffer.zeroize();
    if buffer.len() < SMALLEST_BUFFER {
        return Err(HiddenError::Failed);
    }
    buffer.fill(NOT_WRITTEN);
    let result = fill(prompt, buffer).and_then(|()| answer_length(buffer));
    if result.is_err() {
        buffer.zeroize();
    }
    result
}

/// Has the system write the answer and a NUL into the buffer. What does not fit is cut without
/// notice.
///
/// # Errors
///
/// [`HiddenError::NoTerminal`] or [`HiddenError::Failed`].
#[cfg(target_os = "macos")]
fn fill(prompt: &CStr, buffer: &mut [u8]) -> Result<(), HiddenError> {
    use std::{
        ffi::{c_char, c_int},
        io,
        sync::Mutex,
    };

    /// Without a terminal, fail and do not read standard input. From `readpassphrase.h`.
    const RPP_REQUIRE_TTY: c_int = 0x02;

    /// Held during the call, which keeps the signals that came in a static variable.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    #[expect(
        unsafe_code,
        reason = "neither the standard library nor `libc` has the function"
    )]
    // SAFETY: the name and the types are those of `readpassphrase.h`, and `size_t` is `usize`.
    unsafe extern "C" {
        fn readpassphrase(
            prompt: *const c_char,
            buffer: *mut c_char,
            size: usize,
            flags: c_int,
        ) -> *mut c_char;
    }

    let _held = ONE_AT_A_TIME.lock().map_err(|_| HiddenError::Failed)?;
    #[expect(
        unsafe_code,
        reason = "the standard library cannot read without an echo"
    )]
    // SAFETY: `prompt` ends with a NUL and is only read. The call writes at most `size` bytes, and
    // that is the length of `buffer`, which nothing else uses meanwhile. It keeps neither pointer.
    // The lock above rules out a second call at the same time, which would race on its static state.
    let answer = unsafe {
        readpassphrase(
            prompt.as_ptr(),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            RPP_REQUIRE_TTY,
        )
    };
    if !answer.is_null() {
        return Ok(());
    }
    // The function sets this number for every failure to open the terminal.
    if io::Error::last_os_error().raw_os_error() == Some(libc::ENOTTY) {
        Err(HiddenError::NoTerminal)
    } else {
        Err(HiddenError::Failed)
    }
}

/// Kexat runs on macOS, and only the tests of its programs run elsewhere.
///
/// # Errors
///
/// Always [`HiddenError::NoTerminal`].
#[cfg(not(target_os = "macos"))]
fn fill(_prompt: &CStr, _buffer: &mut [u8]) -> Result<(), HiddenError> {
    Err(HiddenError::NoTerminal)
}

/// Returns the length of the answer in a buffer that held only [`NOT_WRITTEN`] before. The system
/// writes a NUL after what it keeps of the answer, and nothing behind it. So a second NUL shows that
/// one was typed, also as the last byte and also when the bytes after it were cut.
///
/// # Errors
///
/// [`HiddenError::Nul`] and [`HiddenError::TooLong`].
fn answer_length(buffer: &[u8]) -> Result<usize, HiddenError> {
    let mut ends = buffer.iter().enumerate().filter(|&(_, &byte)| byte == 0);
    let (len, _) = ends.next().ok_or(HiddenError::TooLong)?;
    if ends.next().is_some() {
        return Err(HiddenError::Nul);
    }
    if len > LONGEST_HIDDEN {
        return Err(HiddenError::TooLong);
    }
    Ok(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes what was typed as the system does: what fits, and a NUL after it.
    fn write(typed: &[u8], buffer: &mut [u8]) {
        let kept = typed.len().min(buffer.len().saturating_sub(1));
        buffer[..kept].copy_from_slice(&typed[..kept]);
        buffer[kept] = 0;
    }

    /// The length of an answer that was typed into the smallest buffer.
    fn length_of(typed: &[u8]) -> Result<usize, HiddenError> {
        let mut buffer = [NOT_WRITTEN; SMALLEST_BUFFER];
        write(typed, &mut buffer);
        answer_length(&buffer)
    }

    /// Every answer in here is made up.
    #[test]
    fn the_answer_ends_at_the_nul() {
        assert_eq!(length_of(b""), Ok(0));
        assert_eq!(length_of(b"made-up"), Ok(7));
        assert_eq!(length_of("m\u{e4}de-\u{1f511}".as_bytes()), Ok(10));
        assert_eq!(length_of(b"made-up\xFF"), Ok(8));
        assert_eq!(length_of(&[b'a'; LONGEST_HIDDEN]), Ok(LONGEST_HIDDEN));
    }

    #[test]
    fn a_long_answer_is_refused_and_not_cut() {
        for len in [LONGEST_HIDDEN + 1, LONGEST_HIDDEN + 2, 1_023] {
            assert_eq!(length_of(&vec![b'a'; len]), Err(HiddenError::TooLong));
        }
        // No NUL at all.
        let full = [b'a'; SMALLEST_BUFFER];
        assert_eq!(answer_length(&full), Err(HiddenError::TooLong));
    }

    /// At every place where the answer could end, with and without bytes after it. Behind 1,000 bytes
    /// the NUL is the last byte that is kept, and the bytes after it are cut.
    #[test]
    fn a_typed_nul_is_refused_at_every_place() {
        for place in 0..=LONGEST_HIDDEN {
            for after in [&b""[..], b"b", b"\0", b"\xFF", b"made-up"] {
                let typed = [vec![b'a'; place].as_slice(), b"\0", after].concat();
                let result = length_of(&typed);
                assert_eq!(result, Err(HiddenError::Nul), "{place}, {after:?}");
            }
        }
    }

    /// After a stop the system writes the new answer over the old one.
    #[test]
    fn the_rest_of_an_earlier_answer_is_refused() {
        let mut buffer = [NOT_WRITTEN; SMALLEST_BUFFER];
        write(b"made-up", &mut buffer);
        write(b"made", &mut buffer);
        assert_eq!(answer_length(&buffer), Err(HiddenError::Nul));
        write(b"made-up too", &mut buffer);
        assert_eq!(answer_length(&buffer), Ok(11));
    }

    /// Asks nothing on any system, and leaves nothing of the old content.
    #[test]
    fn a_small_buffer_is_refused_and_wiped() {
        let mut buffer = [0xA5; SMALLEST_BUFFER - 1];
        assert_eq!(read_hidden(c"", &mut buffer), Err(HiddenError::Failed));
        assert_eq!(buffer, [0; SMALLEST_BUFFER - 1]);
    }
}
