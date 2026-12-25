//! The one type that holds secret bytes (AGENTS.md section 7.2).

use std::io;
use std::ptr::NonNull;

use zeroize::Zeroize;

/// Secret bytes in pages of their own, locked in memory, and wiped when dropped.
///
/// The type has no `Clone`, `Copy`, `Debug` or `Display`. It has its own pages because locking works
/// on whole pages: two secrets on one page would lose their lock together. To wipe a buffer from a
/// second thread, keep it in a `Mutex` and call [`SecretBuffer::wipe`] under the lock.
pub struct SecretBuffer {
    pages: NonNull<u8>,
    mapped: usize,
    len: usize,
}

// SAFETY: the buffer owns its pages alone and holds no state that is bound to a thread.
unsafe impl Send for SecretBuffer {}

impl SecretBuffer {
    /// Returns a locked buffer of `len` zero bytes. The caller caps `len` first.
    ///
    /// # Errors
    ///
    /// Returns `InvalidInput` for a length of 0 or one that does not fit, and the system error when
    /// the pages cannot be mapped or locked. An unlocked buffer is never returned.
    pub fn new(len: usize) -> io::Result<Self> {
        // SAFETY: `sysconf` has no precondition for this name.
        let page = usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) })
            .map_err(|_| io::Error::last_os_error())?;
        let mapped = len
            .checked_next_multiple_of(page)
            .filter(|size| *size > 0 && isize::try_from(*size).is_ok())
            .ok_or(io::ErrorKind::InvalidInput)?;
        // SAFETY: a new private mapping that no file backs, at an address that the system picks.
        let start = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                mapped,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        if start == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        let pages = NonNull::new(start.cast::<u8>()).ok_or(io::ErrorKind::OutOfMemory)?;
        // From here on `buffer` owns the mapping, so an early return unmaps it.
        let buffer = Self { pages, mapped, len };
        // SAFETY: `start` and `mapped` describe the mapping made above.
        if unsafe { libc::mlock(start, mapped) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(buffer)
    }

    /// The secret bytes. Empty after [`SecretBuffer::wipe`].
    ///
    /// Read them only at the last call, for example the write to the socket, and copy them only into
    /// another secret buffer.
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: `pages` maps `mapped` initialised bytes, `len` is never more than that, and the
        // shared borrow of `self` keeps every writer out.
        unsafe { std::slice::from_raw_parts(self.pages.as_ptr(), self.len) }
    }

    /// The secret bytes for writing, so that a read can fill the buffer with no copy in between.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as for `bytes`, and the exclusive borrow of `self` keeps every other user out.
        unsafe { std::slice::from_raw_parts_mut(self.pages.as_ptr(), self.len) }
    }

    /// Overwrites every byte with zero and leaves the buffer empty. A second call changes nothing.
    pub fn wipe(&mut self) {
        // SAFETY: the mapping holds `mapped` initialised bytes, and `self` is borrowed exclusively.
        unsafe { std::slice::from_raw_parts_mut(self.pages.as_ptr(), self.mapped) }.zeroize();
        self.len = 0;
    }
}

impl Drop for SecretBuffer {
    fn drop(&mut self) {
        self.wipe();
        // SAFETY: `pages` and `mapped` describe a mapping that this value alone owns, and no borrow
        // of it can outlive the value. Unmapping also releases the lock.
        unsafe { libc::munmap(self.pages.as_ptr().cast(), self.mapped) };
    }
}

#[cfg(test)]
mod tests {
    use super::SecretBuffer;

    #[test]
    fn new_buffer_is_zero_and_has_its_length() {
        let buffer = SecretBuffer::new(5).unwrap();
        assert_eq!(buffer.bytes(), [0; 5]);
    }

    #[test]
    fn wipe_empties_the_buffer_and_clears_every_page() {
        let mut buffer = SecretBuffer::new(9).unwrap();
        buffer.bytes_mut().fill(0x5A);
        buffer.wipe();
        assert!(buffer.bytes().is_empty());
        // The pages stay mapped until the drop, so the old length can be looked at again.
        buffer.len = 9;
        assert_eq!(buffer.bytes(), [0; 9]);
        buffer.wipe();
        buffer.wipe();
        assert!(buffer.bytes().is_empty());
    }

    #[test]
    fn lengths_that_cannot_be_mapped_are_refused() {
        for len in [0, usize::MAX, usize::MAX / 2 + 2] {
            assert!(SecretBuffer::new(len).is_err());
        }
    }

    #[test]
    fn longest_value_of_a_job_fits() {
        let mut buffer = SecretBuffer::new(64 * 1024).unwrap();
        buffer.bytes_mut().fill(0x5A);
        assert!(buffer.bytes().iter().all(|byte| *byte == 0x5A));
    }

    #[test]
    fn buffer_moves_to_another_thread() {
        let mut buffer = SecretBuffer::new(4).unwrap();
        let empty = std::thread::spawn(move || {
            buffer.wipe();
            buffer.bytes().is_empty()
        });
        assert!(empty.join().unwrap());
    }
}
