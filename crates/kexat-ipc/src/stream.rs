//! Reads and writes of a socket under one total deadline (AGENTS.md section 7.4).

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// The time for the hello, from the start of the connection to its last byte.
pub const HELLO_TIME: Duration = Duration::from_secs(2);

/// The time for every other frame (ADR 0060, section 1).
pub const FRAME_TIME: Duration = Duration::from_secs(10);

/// A socket whose reads and writes all end at one deadline. The timeout of the socket alone would
/// start again with each byte, so that a slow peer could hold a connection for hours.
#[derive(Debug)]
pub struct TimedStream<'a> {
    stream: &'a UnixStream,
    clock: fn() -> io::Result<Duration>,
    deadline: Duration,
}

impl<'a> TimedStream<'a> {
    /// Starts the limit now, on a clock that never goes back.
    ///
    /// # Errors
    ///
    /// The error of the clock, and [`io::ErrorKind::InvalidInput`] if the clock cannot count to the
    /// end of the limit.
    pub fn new(
        stream: &'a UnixStream,
        clock: fn() -> io::Result<Duration>,
        limit: Duration,
    ) -> io::Result<Self> {
        let deadline = clock()?
            .checked_add(limit)
            .ok_or(io::ErrorKind::InvalidInput)?;
        Ok(Self {
            stream,
            clock,
            deadline,
        })
    }

    /// The time that is left, never zero. An error of the clock is never taken for time left.
    fn left(&self) -> io::Result<Duration> {
        match self.deadline.checked_sub((self.clock)()?) {
            Some(left) if !left.is_zero() => Ok(left),
            _ => Err(io::ErrorKind::TimedOut.into()),
        }
    }

    /// The result of a call of the socket, if the deadline has not passed meanwhile: the timer of the
    /// socket may stand still while the Mac sleeps, so what came after the deadline is refused here.
    /// The system calls an expired timer `WouldBlock`; the caller gets one name for it.
    fn in_time(&self, result: io::Result<usize>) -> io::Result<usize> {
        self.left()?;
        match result {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                Err(io::ErrorKind::TimedOut.into())
            }
            result => result,
        }
    }
}

/// Passes over the error that macOS gives for a new timeout once the peer has closed the connection
/// (`EINVAL`, `sosetoptlock` in `bsd/kern/uipc_socket.c` of Apple's XNU, read on 2027-01-01). The call
/// after it cannot wait then: a read gets the bytes that are still there, or the end, and a write fails.
fn unless_closed(set: io::Result<()>) -> io::Result<()> {
    match set {
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => Ok(()),
        set => set,
    }
}

impl Read for TimedStream<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        unless_closed(self.stream.set_read_timeout(Some(self.left()?)))?;
        self.in_time((&mut &*self.stream).read(buffer))
    }
}

impl Write for TimedStream<'_> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        unless_closed(self.stream.set_write_timeout(Some(self.left()?)))?;
        self.in_time((&mut &*self.stream).write(buffer))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::ErrorKind;
    use std::sync::LazyLock;
    use std::thread;
    use std::time::Instant;

    use super::*;

    const SHORT: Duration = Duration::from_millis(200);
    /// The timer of a socket may end a little early.
    const EARLY: Duration = Duration::from_millis(100);
    const LONG: Duration = Duration::from_secs(5);

    /// A clock that runs.
    fn running() -> io::Result<Duration> {
        static START: LazyLock<Instant> = LazyLock::new(Instant::now);
        Ok(START.elapsed())
    }

    thread_local! {
        /// What [`scripted`] says next, the last entry first.
        static SCRIPT: RefCell<Vec<io::Result<Duration>>> = const { RefCell::new(Vec::new()) };
    }

    /// A clock that says what the test has written down, and nothing more.
    fn scripted() -> io::Result<Duration> {
        SCRIPT.with_borrow_mut(|script| script.pop().unwrap())
    }

    /// Writes down what [`scripted`] says, in seconds; `None` is an error of the clock.
    fn script(times: &[Option<u64>]) {
        let time = |time: &Option<u64>| {
            time.map(Duration::from_secs)
                .ok_or(ErrorKind::Unsupported.into())
        };
        SCRIPT.set(times.iter().rev().map(time).collect());
    }

    /// The name of the error of a call that has to fail.
    fn kind<T>(result: io::Result<T>) -> ErrorKind {
        result.err().unwrap().kind()
    }

    /// Checks that a call ended at the limit of [`SHORT`], not well before it and not long after it.
    fn assert_late<T>(result: io::Result<T>, start: Instant) {
        assert_eq!(kind(result), ErrorKind::TimedOut);
        let passed = start.elapsed();
        assert!(passed >= EARLY && passed < LONG, "{passed:?}");
    }

    #[test]
    fn a_silent_peer_ends_at_the_deadline() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let start = Instant::now();
        let mut stream = TimedStream::new(&ours, running, SHORT).unwrap();
        assert_late(stream.read(&mut [0]), start);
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
        let mut stream = TimedStream::new(&ours, running, SHORT).unwrap();
        assert_late(stream.read_exact(&mut [0; 1_000]), start);
        drop(ours);
        slow.join().unwrap();
    }

    #[test]
    fn a_peer_that_reads_nothing_cannot_hold_a_writer() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let start = Instant::now();
        let mut stream = TimedStream::new(&ours, running, SHORT).unwrap();
        assert_late(stream.write_all(&vec![0; 8 * 1_024 * 1_024]), start);
    }

    #[test]
    fn bytes_before_the_deadline_arrive_whole_and_then_the_end() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let mut stream = TimedStream::new(&ours, running, LONG).unwrap();
        let peer = thread::spawn(move || {
            for part in [b"fr", b"am", b"e!"] {
                (&theirs).write_all(part).unwrap();
                thread::sleep(SHORT / 10);
            }
        });
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        assert_eq!(text, "frame!");
        peer.join().unwrap();
        // On macOS every new timeout is an error from here on.
        assert_eq!(stream.read(&mut [0]).unwrap(), 0);
        assert_eq!(kind(stream.write(b"x")), ErrorKind::BrokenPipe);
    }

    #[test]
    fn a_jump_over_the_deadline_refuses_what_came() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        (&theirs).write_all(b"x").unwrap();
        script(&[Some(1), Some(1), Some(3), Some(1), Some(3)]);
        let mut stream = TimedStream::new(&ours, scripted, Duration::from_secs(2)).unwrap();
        assert_eq!(kind(stream.read(&mut [0])), ErrorKind::TimedOut);
        assert_eq!(kind(stream.write(b"x")), ErrorKind::TimedOut);
    }

    #[test]
    fn an_error_of_the_clock_ends_the_wait() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        (&theirs).write_all(b"x").unwrap();
        script(&[None, Some(1), None, Some(1), None]);
        assert_eq!(
            kind(TimedStream::new(&ours, scripted, LONG)),
            ErrorKind::Unsupported
        );
        let mut stream = TimedStream::new(&ours, scripted, LONG).unwrap();
        for when in ["before the call", "after the call"] {
            assert_eq!(
                kind(stream.read(&mut [0])),
                ErrorKind::Unsupported,
                "{when}"
            );
        }
    }

    #[test]
    fn a_limit_past_the_end_of_the_clock_is_refused() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        script(&[Some(1)]);
        assert_eq!(
            kind(TimedStream::new(&ours, scripted, Duration::MAX)),
            ErrorKind::InvalidInput
        );
    }
}
