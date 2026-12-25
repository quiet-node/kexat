//! Waiting for a socket with a time limit.

use std::io::{self, Read, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};

/// What to wait for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Interest {
    /// Bytes to read, or the end of the stream.
    Read,
    /// Room to write.
    Write,
}

/// Longest single wait. The caller waits again if its deadline is later.
const LONGEST_WAIT_MS: u64 = 60_000;

/// Waits until `fd` is ready, `deadline_ms` of [`crate::now_ms`] has passed or a signal arrives.
///
/// The result does not say which of them happened. Use a non-blocking socket, and check the
/// deadline and try again after each call.
///
/// The socket timeout options are not used for this. macOS refuses every `setsockopt` with `EINVAL`
/// once both directions of a socket are shut down, which hides bytes that a peer wrote before it
/// closed (XNU `sosetoptlock` in `bsd/kern/uipc_socket.c`, main branch, read 2026-12-25).
///
/// # Errors
///
/// Returns the system error of `poll`, except for an interruption by a signal.
pub fn wait_until(fd: BorrowedFd<'_>, interest: Interest, deadline_ms: u64) -> io::Result<()> {
    let left = deadline_ms
        .saturating_sub(crate::now_ms())
        .min(LONGEST_WAIT_MS);
    let timeout = libc::c_int::try_from(left).unwrap_or(0);
    let events = match interest {
        Interest::Read => libc::POLLIN,
        Interest::Write => libc::POLLOUT,
    };
    let mut entry = libc::pollfd {
        fd: fd.as_raw_fd(),
        events,
        revents: 0,
    };
    // SAFETY: `entry` is one valid, writable `pollfd`, and the count passed is 1.
    if unsafe { libc::poll(&mut entry, 1, timeout) } >= 0 {
        return Ok(());
    }
    match io::Error::last_os_error() {
        error if error.kind() == io::ErrorKind::Interrupted => Ok(()),
        error => Err(error),
    }
}

/// A non-blocking socket with one deadline for everything that is read from it and written to it.
///
/// A read or write at or after the deadline fails with `TimedOut`, however the bytes trickle in.
/// The socket must be in non-blocking mode. Otherwise a call can block past the deadline.
pub struct Timed<S> {
    socket: S,
    deadline_ms: u64,
}

impl<S: AsFd> Timed<S> {
    /// Wraps `socket`. `deadline_ms` is a time of [`crate::now_ms`].
    pub fn new(socket: S, deadline_ms: u64) -> Self {
        Self {
            socket,
            deadline_ms,
        }
    }

    /// Repeats `call` until it does not block any more or the deadline passes.
    fn retry<T>(
        &mut self,
        interest: Interest,
        mut call: impl FnMut(&mut S) -> io::Result<T>,
    ) -> io::Result<T> {
        while crate::now_ms() < self.deadline_ms {
            match call(&mut self.socket) {
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    wait_until(self.socket.as_fd(), interest, self.deadline_ms)?;
                }
                outcome => return outcome,
            }
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}

impl<S: Read + AsFd> Read for Timed<S> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.retry(Interest::Read, |socket| socket.read(buffer))
    }
}

impl<S: Write + AsFd> Write for Timed<S> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.retry(Interest::Write, |socket| socket.write(bytes))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::io::{ErrorKind, Read, Write};
    use std::os::unix::net::UnixStream;

    use super::Timed;
    use crate::now_ms;

    fn pair() -> (UnixStream, UnixStream) {
        let (near, far) = UnixStream::pair().unwrap();
        near.set_nonblocking(true).unwrap();
        (near, far)
    }

    #[test]
    fn read_ends_at_the_deadline_while_bytes_trickle_in() {
        let (near, mut far) = pair();
        let start = now_ms();
        let sender = std::thread::spawn(move || {
            while far.write_all(b"x").is_ok() && now_ms() < start + 2_000 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
        let mut stream = Timed::new(near, start + 100);
        let error = stream.read_exact(&mut [0; 1_000_000]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        assert!((100..1_000).contains(&(now_ms() - start)));
        drop(stream);
        sender.join().unwrap();
    }

    #[test]
    fn write_ends_at_the_deadline_when_nobody_reads() {
        let (near, _far) = pair();
        let mut stream = Timed::new(near, now_ms() + 50);
        let error = stream.write_all(&vec![0; 16 * 1024 * 1024]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
    }

    #[test]
    fn reply_is_read_in_full_after_the_peer_closed() {
        let (near, mut far) = pair();
        far.write_all(b"whole reply").unwrap();
        drop(far);
        near.shutdown(std::net::Shutdown::Write).unwrap();
        let mut reply = Vec::new();
        Timed::new(near, now_ms() + 1_000)
            .read_to_end(&mut reply)
            .unwrap();
        assert_eq!(reply, b"whole reply");
    }

    #[test]
    fn deadline_in_the_past_reads_nothing() {
        let (near, mut far) = pair();
        far.write_all(b"x").unwrap();
        let error = Timed::new(near, now_ms()).read(&mut [0; 1]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
    }
}
