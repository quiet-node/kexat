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

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenError {
    /// The process has no terminal, or it cannot be opened. Always so on other systems than macOS.
    NoTerminal,
    /// The answer has more than [`LONGEST_HIDDEN`] bytes.
    TooLong,
    /// A NUL is followed by other bytes, so where the answer ends is not known. The person typed
    /// the NUL, or stopped the program during the answer, and the bytes are left from before that.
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
    // What was in the buffer would count as bytes after the answer.
    buffer.zeroize();
    if buffer.len() < SMALLEST_BUFFER {
        return Err(HiddenError::Failed);
    }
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

/// Returns the length of the answer in a buffer that held only zeros before: the place of the first
/// NUL. A NUL that was typed as the last byte looks like the end, so it is lost without notice.
///
/// # Errors
///
/// [`HiddenError::Nul`] and [`HiddenError::TooLong`].
fn answer_length(buffer: &[u8]) -> Result<usize, HiddenError> {
    let len = buffer
        .iter()
        .position(|&byte| byte == 0)
        .ok_or(HiddenError::TooLong)?;
    if buffer.iter().skip(len).any(|&byte| byte != 0) {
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

    /// The length of an answer that stands at the start of the smallest buffer.
    fn length_of(answer: &[u8]) -> Result<usize, HiddenError> {
        let mut buffer = [0; SMALLEST_BUFFER];
        buffer[..answer.len()].copy_from_slice(answer);
        answer_length(&buffer)
    }

    /// Every answer in here is made up.
    #[test]
    fn the_answer_ends_at_the_first_nul() {
        assert_eq!(length_of(b""), Ok(0));
        assert_eq!(length_of(b"made-up"), Ok(7));
        assert_eq!(length_of("m\u{e4}de-\u{1f511}".as_bytes()), Ok(10));
        assert_eq!(length_of(&[b'a'; LONGEST_HIDDEN]), Ok(LONGEST_HIDDEN));
        // A NUL as the last byte cannot be told from the end.
        assert_eq!(length_of(b"made-up\0"), Ok(7));
    }

    #[test]
    fn a_long_answer_is_refused_and_not_cut() {
        let long = [b'a'; SMALLEST_BUFFER];
        assert_eq!(
            length_of(&long[..=LONGEST_HIDDEN]),
            Err(HiddenError::TooLong)
        );
        assert_eq!(length_of(&long), Err(HiddenError::TooLong));
    }

    #[test]
    fn bytes_after_a_nul_are_refused() {
        assert_eq!(length_of(b"made\0up"), Err(HiddenError::Nul));
        assert_eq!(length_of(b"\0a"), Err(HiddenError::Nul));
        let mut last = [0; SMALLEST_BUFFER];
        last[SMALLEST_BUFFER - 1] = b'a';
        assert_eq!(length_of(&last), Err(HiddenError::Nul));
    }

    /// Asks nothing on any system, and leaves nothing of the old content.
    #[test]
    fn a_small_buffer_is_refused_and_wiped() {
        let mut buffer = [0xA5; SMALLEST_BUFFER - 1];
        assert_eq!(read_hidden(c"", &mut buffer), Err(HiddenError::Failed));
        assert_eq!(buffer, [0; SMALLEST_BUFFER - 1]);
    }
}
