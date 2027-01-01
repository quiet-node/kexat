//! The buffer for a secret: pages of its own that are locked in memory and wiped on drop.

use std::ptr::{self, NonNull};
use std::slice;

use zeroize::Zeroize;

/// The largest buffer: the longest stored value (ADR 0013, amendment of 2026-12-30 on
/// XChaCha20-Poly1305). That is 1 MiB of value and 41 bytes that the seal adds.
const MAX_LEN: usize = 1_048_617;

/// Why there is no buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretBufError {
    /// The length is 0 or over the largest one.
    Length,
    /// The system gave no memory.
    Memory,
    /// The system refused to lock the memory.
    Lock,
}

/// A secret in memory of its own, which is locked and which is wiped when the buffer is dropped.
///
/// It cannot be copied, compared or printed, and there is no conversion to a `Vec` or a `String`.
/// Another thread can take the buffer over. Two threads cannot share it, only bytes that it lends.
///
/// Locking is meant to keep the memory out of swap while the buffer lives. Wiping and locking lower
/// the risk. They do not prove that no copy exists in registers, on the stack, in the sleep image
/// or in another library (SEC 6).
///
/// Only the drop wipes. It does not run when the process ends by an abort, a signal, `_exit` or
/// [`std::process::exit`], when `main` returns while another thread holds the buffer, nor for a
/// buffer that is leaked or held in a `static`. So a program drops its buffers before it ends, and
/// it leaks none and holds none in a `static` (ADR 0045, amendments of 2026-12-31). A child process
/// that `fork` makes holds an unlocked copy until its own program starts.
///
/// There are no guard pages before and after the memory (ADR 0045, amendment of 2026-12-31).
pub struct SecretBuf {
    /// The start of a mapping of `len` bytes that this buffer alone owns.
    start: NonNull<u8>,
    len: usize,
}

/// Writes a line of the probe with the locked memory of the process, the thread and the callers.
pub fn probe(text: &str) {
    use std::io::Write;
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let locked = status.lines().find(|line| line.starts_with("VmLck"));
    let trace = std::backtrace::Backtrace::force_capture().to_string();
    let callers: Vec<&str> = trace
        .lines()
        .filter(|line| line.contains("kexat_store"))
        .map(str::trim)
        .take(8)
        .collect();
    let thread = std::thread::current();
    let name = thread.name().unwrap_or_default();
    let _ = writeln!(
        std::io::stderr(),
        "PROBE {name} | {text} | {locked:?} | {callers:?}"
    );
}

impl SecretBuf {
    /// Makes a buffer of `len` zero bytes.
    ///
    /// Each buffer has pages of its own, because on Linux locks do not add up: two secrets on one
    /// page would share a lock, and the end of one would unlock the other. So a buffer takes at
    /// least one page, however short the secret is.
    ///
    /// # Errors
    ///
    /// [`SecretBufError::Length`] when `len` is 0 or over 1,048,617, [`SecretBufError::Memory`]
    /// when the system gives no memory, and [`SecretBufError::Lock`] when it does not lock it.
    pub fn new(len: usize) -> Result<Self, SecretBufError> {
        if len == 0 || len > MAX_LEN {
            return Err(SecretBufError::Length);
        }
        #[expect(
            unsafe_code,
            reason = "pages of its own come only from the system call"
        )]
        // SAFETY: the null address, the descriptor -1 and the flags ask for new private memory, so
        // the call changes no memory that exists. `len` is not 0.
        let start = unsafe {
            libc::mmap(
                ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        if start == libc::MAP_FAILED {
            return Err(SecretBufError::Memory);
        }
        // The system never picks address 0 for a mapping, so nothing stays mapped on this error.
        let start = NonNull::new(start.cast()).ok_or(SecretBufError::Memory)?;
        // From here on the drop gives the memory back, also when the lock fails.
        let buffer = Self { start, len };
        #[expect(
            unsafe_code,
            reason = "memory can only be locked through the system call"
        )]
        // SAFETY: the range is the mapping that this buffer owns. The call does not change its
        // content.
        let result = unsafe { libc::mlock(start.as_ptr().cast(), len) };
        if result == 0 {
            Ok(buffer)
        } else {
            let cause = std::io::Error::last_os_error();
            probe(&format!("lock of {len} bytes refused: {cause}"));
            Err(SecretBufError::Lock)
        }
    }

    /// Lends the secret for reading. Whoever borrows it neither prints it nor keeps a copy.
    #[must_use]
    pub fn expose(&self) -> &[u8] {
        #[expect(
            unsafe_code,
            reason = "the mapping is reached only through its address"
        )]
        // SAFETY: `start` is the start of `len` readable bytes that this buffer alone owns and that
        // the system set to 0, and `len` is far below `isize::MAX`. The slice borrows `self`, so
        // the mapping outlives it and nobody writes meanwhile.
        unsafe {
            slice::from_raw_parts(self.start.as_ptr(), self.len)
        }
    }

    /// Lends the secret for writing, for example to the call that fills or unseals it.
    #[must_use]
    pub fn expose_mut(&mut self) -> &mut [u8] {
        #[expect(
            unsafe_code,
            reason = "the mapping is reached only through its address"
        )]
        // SAFETY: as in `expose`, and the bytes are writable. The slice borrows `self` as mutable,
        // so nobody else reads or writes meanwhile.
        unsafe {
            slice::from_raw_parts_mut(self.start.as_ptr(), self.len)
        }
    }

    /// Wipes the whole length, used or not, and only then calls `give_back` (ADR 0045, amendment of
    /// 2026-12-30). The compiler does not leave this wipe out. The call is a parameter so that a
    /// test can read the memory at that moment.
    fn wipe_then(&mut self, give_back: impl FnOnce(&Self)) {
        self.expose_mut().zeroize();
        give_back(self);
    }
}

#[expect(
    unsafe_code,
    reason = "the pointer inside would keep the buffer on the thread that made it"
)]
// SAFETY: this buffer alone owns its mapping. It cannot be copied, and writing or dropping needs it
// alone, so neither can happen while another thread still reads lent bytes. The mapping and its
// lock belong to the process and not to a thread, so they stay when the thread that made them ends,
// and the drop can wipe and unmap from every thread.
unsafe impl Send for SecretBuf {}

impl Drop for SecretBuf {
    /// Wipes the memory and gives it back.
    fn drop(&mut self) {
        self.wipe_then(|buffer| {
            #[expect(
                unsafe_code,
                reason = "the memory goes back only through the system call"
            )]
            // SAFETY: the address and the length are those of the `mmap` call. No slice of the
            // memory is left, and nothing uses the address after this.
            //
            // The call also ends the lock. When it fails, the wiped memory stays where it is: a
            // drop can report no error, and a panic here could end the process with other secrets
            // unwiped.
            let _ = unsafe { libc::munmap(buffer.start.as_ptr().cast(), buffer.len) };
        });
    }
}

/// Each example that must not compile stands beside a similar one that compiles.
///
/// No `Clone`, and so no `Copy`:
/// ```
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// let copy = buffer.expose().clone();
/// ```
/// ```compile_fail
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// let copy: kexat_sys::SecretBuf = buffer.clone();
/// ```
/// No `Debug`:
/// ```
/// let result = kexat_sys::SecretBuf::new(0).err();
/// format!("{result:?}");
/// ```
/// ```compile_fail
/// let result = kexat_sys::SecretBuf::new(0);
/// format!("{result:?}");
/// ```
/// No `PartialEq`:
/// ```
/// let result = kexat_sys::SecretBuf::new(0).err();
/// assert!(result == result);
/// ```
/// ```compile_fail
/// let result = kexat_sys::SecretBuf::new(0);
/// assert!(result == result);
/// ```
/// No `Sync`:
/// ```
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// let bytes = buffer.expose();
/// std::thread::scope(|scope| scope.spawn(|| bytes.len()).join()).unwrap();
/// ```
/// ```compile_fail
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// let bytes = &buffer;
/// std::thread::scope(|scope| scope.spawn(|| bytes.expose().len()).join()).unwrap();
/// ```
/// No `Deref`, so each read names `expose`:
/// ```
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// let bytes: &[u8] = buffer.expose();
/// ```
/// ```compile_fail
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// let bytes: &[u8] = &buffer;
/// ```
/// No conversion to a `Vec`:
/// ```
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// let copy = Vec::<u8>::from(buffer.expose());
/// ```
/// ```compile_fail
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// let copy = Vec::<u8>::from(buffer);
/// ```
/// No `Display`:
/// ```
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// format!("{}", buffer.expose().len());
/// ```
/// ```compile_fail
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// format!("{}", buffer);
/// ```
/// No conversion to a `String`:
/// ```
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// String::from_utf8(buffer.expose().to_vec()).unwrap();
/// ```
/// ```compile_fail
/// let buffer = kexat_sys::SecretBuf::new(1).unwrap();
/// String::from(buffer);
/// ```
#[cfg(doctest)]
struct WhatDoesNotCompile;

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up value.
    const MADE_UP: u8 = 0xA5;

    /// The lengths are the shortest, one key, one byte over a page of 4 KiB, and the longest.
    #[test]
    fn a_new_buffer_holds_zeros_and_keeps_what_is_written() {
        for len in [1, 32, 4097, 1_048_617] {
            let mut buffer = SecretBuf::new(len).unwrap();
            assert!(buffer.expose().len() == len && buffer.expose().iter().all(|&b| b == 0));
            buffer.expose_mut().fill(MADE_UP);
            assert!(buffer.expose().len() == len && buffer.expose().iter().all(|&b| b == MADE_UP));
        }
    }

    /// The bytes move with the buffer, and the other thread can also drop it.
    #[test]
    fn another_thread_takes_a_buffer_over() {
        let mut buffer = SecretBuf::new(1).unwrap();
        buffer.expose_mut().fill(MADE_UP);
        let other = std::thread::spawn(move || buffer.expose() == [MADE_UP]);
        assert!(other.join().unwrap());
    }

    /// The cap stands here as a number, so that a changed constant fails.
    #[test]
    fn a_length_of_zero_or_over_the_cap_is_refused() {
        for len in [0, 1_048_618, usize::MAX] {
            assert_eq!(SecretBuf::new(len).err(), Some(SecretBufError::Length));
        }
    }

    /// This calls `wipe_then` itself and reads the memory at the moment when it would go back: every
    /// byte is 0 by then. It sees no drop, after which the memory can no longer be read. That `drop`
    /// calls `wipe_then` is known only from reading the code.
    #[test]
    fn the_memory_is_wiped_before_it_goes_back() {
        for len in [1, 32, MAX_LEN] {
            let mut buffer = SecretBuf::new(len).unwrap();
            buffer.expose_mut().fill(MADE_UP);
            let mut wiped = None;
            buffer.wipe_then(|buffer| {
                let bytes = buffer.expose();
                wiped = Some(bytes.len() == len && bytes.iter().all(|&b| b == 0));
            });
            assert_eq!(wiped, Some(true), "{len} bytes");
        }
    }
}
