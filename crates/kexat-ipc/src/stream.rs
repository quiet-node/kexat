use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// The time for the hello, from the start of the connection to its last byte.
pub const HELLO_TIME: Duration = Duration::from_secs(2);

/// The time for every other frame, from its first byte to its last.
pub const FRAME_TIME: Duration = Duration::from_secs(10);

/// The moment at which a time limit ends. This type is the one place that reads a clock. The clock
/// stands still while the Mac sleeps (ADR 0059, amendment of 2026-12-31).
#[derive(Clone, Copy, Debug)]
pub struct Deadline(Instant);

impl Deadline {
    /// Starts a limit of this length.
    #[must_use]
    pub fn after(time: Duration) -> Self {
        let now = Instant::now();
        Self(now.checked_add(time).unwrap_or(now))
    }

    /// The time that is left.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::TimedOut`] if none is left.
    pub fn left(self) -> io::Result<Duration> {
        let left = self.0.saturating_duration_since(Instant::now());
        if left.is_zero() {
            Err(io::ErrorKind::TimedOut.into())
        } else {
            Ok(left)
        }
    }
}

/// A socket whose reads and writes all end at one deadline. The timeout of the socket alone would
/// start again with each byte, so that a slow peer could hold a connection for hours.
#[derive(Debug)]
pub struct TimedStream<'a> {
    stream: &'a UnixStream,
    deadline: Deadline,
}

impl<'a> TimedStream<'a> {
    /// Bounds the socket by the deadline.
    #[must_use]
    pub const fn new(stream: &'a UnixStream, deadline: Deadline) -> Self {
        Self { stream, deadline }
    }

    /// Waits without a limit for the first byte of the next frame. The limit for the frame starts with
    /// that byte, which the returned reader gives first.
    ///
    /// # Errors
    ///
    /// The error of the socket, and [`io::ErrorKind::UnexpectedEof`] if the peer closed it.
    pub fn next_frame(stream: &'a UnixStream) -> io::Result<impl Read + use<'a>> {
        let mut first = [0];
        unless_closed(stream.set_read_timeout(None))?;
        (&mut &*stream).read_exact(&mut first)?;
        let rest = Self::new(stream, Deadline::after(FRAME_TIME));
        Ok(io::Cursor::new(first).chain(rest))
    }
}

/// Passes over the error that macOS gives for a new timeout once the peer has closed the connection.
/// The call after it cannot wait then: it gets the bytes that are still there, or the end.
fn unless_closed(set: io::Result<()>) -> io::Result<()> {
    match set {
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => Ok(()),
        set => set,
    }
}

impl Read for TimedStream<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        unless_closed(self.stream.set_read_timeout(Some(self.deadline.left()?)))?;
        (&mut &*self.stream).read(buffer)
    }
}

impl Write for TimedStream<'_> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        unless_closed(self.stream.set_write_timeout(Some(self.deadline.left()?)))?;
        (&mut &*self.stream).write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    const SHORT: Duration = Duration::from_millis(200);

    /// Whether an error says that the time is over: the socket has another name for it than the type.
    fn is_late(error: &io::Error) -> bool {
        matches!(
            error.kind(),
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
        )
    }

    #[test]
    fn a_slow_peer_cannot_stretch_the_deadline() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let slow = thread::spawn(move || {
            while (&theirs).write_all(b"x").is_ok() {
                thread::sleep(SHORT / 10);
            }
        });
        let start = Instant::now();
        let mut stream = TimedStream::new(&ours, Deadline::after(SHORT));
        let error = stream.read_exact(&mut [0; 1_000]).unwrap_err();
        assert!(is_late(&error), "{error:?}");
        assert!(start.elapsed() >= SHORT && start.elapsed() < SHORT * 10);
        drop(ours);
        slow.join().unwrap();
    }

    #[test]
    fn a_peer_that_reads_nothing_cannot_hold_a_writer() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let mut stream = TimedStream::new(&ours, Deadline::after(SHORT));
        let error = stream.write_all(&vec![0; 8 * 1_024 * 1_024]).unwrap_err();
        assert!(is_late(&error), "{error:?}");
    }

    #[test]
    fn the_first_byte_of_a_frame_is_not_lost() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        (&theirs).write_all(b"frame").unwrap();
        drop(theirs);
        let mut text = String::new();
        let mut frame = TimedStream::next_frame(&ours).unwrap();
        frame.read_to_string(&mut text).unwrap();
        assert_eq!(text, "frame");
        drop(frame);
        let end = TimedStream::next_frame(&ours).err().unwrap();
        assert_eq!(end.kind(), io::ErrorKind::UnexpectedEof);
    }
}
