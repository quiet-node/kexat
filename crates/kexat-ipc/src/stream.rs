//! Reads and writes of a socket under one total deadline (AGENTS.md section 7.4).

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;

/// The time for the hello, from the start of the connection to its last byte.
pub const HELLO_TIME: Duration = Duration::from_secs(2);

/// The time for every other frame, and for the wait of `kexat` for a reply (ADR 0060 section 1, SA 4.1).
pub const FRAME_TIME: Duration = Duration::from_secs(10);

/// A socket whose reads and writes all end at one deadline. The timeout of the socket alone would
/// start again with each byte, so that a slow peer could hold a connection for hours.
///
/// The limit runs from [`TimedStream::new`], so a wait for the first byte counts too. ADR 0060 section 1
/// sets no limit on idle time between two requests: there `kexatd` waits for the first byte without a
/// limit, and starts this one for the rest of the frame.
///
/// The last read timeout stays set on the socket. While a write runs, no other thread may use the
/// socket: it is in its non-blocking mode then.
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
/// (`EINVAL`, `sosetoptlock` in `bsd/kern/uipc_socket.c` of Apple's XNU, read on 2027-01-01). The read
/// after it cannot wait then: it gets the bytes that are still there, or the end.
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

/// How long a write waits before it tries again whether the peer has made room.
const PAUSE: Duration = Duration::from_millis(1);

impl TimedStream<'_> {
    /// Writes as much as fits, and tries again until the deadline if nothing does. The socket has to be
    /// in its non-blocking mode.
    fn write_what_fits(&self, buffer: &[u8]) -> io::Result<usize> {
        loop {
            let left = self.left()?;
            match (&mut &*self.stream).write(buffer) {
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(PAUSE.min(left));
                }
                result => return self.in_time(result),
            }
        }
    }
}

impl Write for TimedStream<'_> {
    /// Never waits in the socket: its timer starts again inside one long write each time the peer makes
    /// a little room, so a slow reader could stretch the limit.
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.stream.set_nonblocking(true)?;
        let written = self.write_what_fits(buffer);
        self.stream.set_nonblocking(false)?;
        written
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
    use std::time::Instant;

    use kexat_types::{LONGEST_MASTER_PASSWORD, MasterPassword};

    use super::*;
    use crate::message::*;

    const SHORT: Duration = Duration::from_millis(200);
    /// The timer of a socket may end a little early.
    const EARLY: Duration = Duration::from_millis(100);
    /// What a busy machine may add to a limit.
    const SLACK: Duration = Duration::from_millis(1_500);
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

    /// Checks that a call fails with an error of this kind.
    #[track_caller]
    fn fails<T>(result: io::Result<T>, kind: ErrorKind) {
        assert_eq!(result.err().unwrap().kind(), kind);
    }

    /// Checks that `call` ends at the limit, not well before it and not long after it.
    #[track_caller]
    fn is_late(
        ours: &UnixStream,
        limit: Duration,
        call: impl FnOnce(&mut TimedStream<'_>) -> io::Result<()>,
    ) {
        let start = Instant::now();
        let mut stream = TimedStream::new(ours, running, limit).unwrap();
        fails(call(&mut stream), ErrorKind::TimedOut);
        let passed = start.elapsed();
        let in_time = passed.saturating_add(EARLY) >= limit && passed < limit.saturating_add(SLACK);
        assert!(in_time, "{passed:?}");
    }

    /// Checks that `call` still ends at its limit if the peer does `act` shortly before it, then nothing.
    #[track_caller]
    fn gets_no_new_limit(
        act: fn(&UnixStream),
        call: impl FnOnce(&mut TimedStream<'_>) -> io::Result<()>,
    ) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let peer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(1_800));
            act(&theirs);
            theirs
        });
        is_late(&ours, Duration::from_secs(2), call);
        peer.join().unwrap();
    }

    /// More than the buffers of a socket take.
    fn more_than_fits() -> Vec<u8> {
        vec![0; 8 * 1_024 * 1_024]
    }

    #[test]
    fn the_limits_are_those_of_the_records() {
        let seconds = [HELLO_TIME, FRAME_TIME].map(|limit| limit.as_secs_f64());
        assert_eq!(seconds, [2.0, 10.0]);
    }

    #[test]
    fn each_message_crosses_a_socket_as_it_was_sent() {
        let (client, server) = UnixStream::pair().unwrap();
        let mut client = TimedStream::new(&client, running, LONG).unwrap();
        let mut server = TimedStream::new(&server, running, LONG).unwrap();
        let state = VaultState::Degraded(Fault::new(4, 12).unwrap());
        write_hello(&mut client).unwrap();
        assert_eq!(read_hello(&mut server), Ok(()));
        write_hello_reply(&mut server, state).unwrap();
        assert_eq!(read_hello_reply(&mut client), Ok(state));
        for op_id in [2, 3, 0x0102_0304_0506_0708, u64::MAX] {
            // Every password is made up.
            let master = MasterPassword::new(b"made-up master password").unwrap();
            let again = MasterPassword::new(b"another made-up entry").unwrap();
            write_setup(&mut client, op_id, &master, &again).unwrap();
            let mut password = [0; LONGEST_PASSWORD];
            let mut second = [0; LONGEST_PASSWORD];
            let mut typed = [0; LONGEST_MASTER_PASSWORD];
            let request = read_request(&mut server, op_id, &mut password, &mut second, &mut typed);
            let expected = Request::Setup {
                master_password_length: 23,
                again_length: 21,
            };
            assert_eq!(request, Ok(expected));
            let outcome = Err(SetupError::VaultLocked);
            write_setup_reply(&mut server, op_id, state, outcome).unwrap();
            assert_eq!(read_setup_reply(&mut client, op_id), Ok((outcome, state)));
            write_create_secret(&mut client, op_id, "name", "", b"made up", &master).unwrap();
            let request = read_request(&mut server, op_id, &mut password, &mut second, &mut typed);
            let (name, username, password_length) = (b"name".to_vec(), Vec::new(), 7);
            let login = NewLogin {
                name,
                username,
                password_length,
            };
            let expected = Request::CreateSecret {
                login,
                master_password_length: 23,
            };
            assert_eq!(request, Ok(expected));
            assert_eq!(password[..7], *b"made up");
            assert_eq!(typed[..24], *b"made-up master password\0");
            let (answer, state) = (Ok([7; 16]), VaultState::Locked);
            write_create_secret_reply(&mut server, op_id, state, answer).unwrap();
            let reply = read_create_secret_reply(&mut client, op_id);
            assert_eq!(reply, Ok((answer, state)));
        }
    }

    #[test]
    fn a_peer_that_does_nothing_cannot_hold_a_reader_or_a_writer() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let read = |stream: &mut TimedStream<'_>| stream.read_exact(&mut [0]);
        is_late(&ours, SHORT, read);
        is_late(&ours, SHORT, |stream| stream.write_all(&more_than_fits()));
        // A read still waits after a write that failed, and after one that did not.
        is_late(&ours, SHORT, read);
        let (ours, _theirs) = UnixStream::pair().unwrap();
        is_late(&ours, SHORT, |stream| {
            stream.write_all(b"x")?;
            read(stream)
        });
    }

    #[test]
    fn a_timer_that_ends_early_is_the_end_of_the_time_too() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        script(&[Some(1); 3]);
        let mut stream = TimedStream::new(&ours, scripted, LONG).unwrap();
        fails(stream.read(&mut [0]), ErrorKind::TimedOut);
    }

    #[test]
    fn only_the_error_of_a_closed_connection_is_passed_over() {
        assert!(unless_closed(Ok(())).is_ok());
        assert!(unless_closed(Err(ErrorKind::InvalidInput.into())).is_ok());
        let other = unless_closed(Err(ErrorKind::PermissionDenied.into()));
        fails(other, ErrorKind::PermissionDenied);
    }

    #[test]
    fn a_peer_that_reads_slowly_cannot_stretch_one_write() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let slow = thread::spawn(move || {
            let mut part = [0; 16 * 1_024];
            while (&theirs).read(&mut part).is_ok_and(|length| length > 0) {
                thread::sleep(SHORT / 20);
            }
        });
        is_late(&ours, SHORT, |stream| stream.write_all(&more_than_fits()));
        drop(ours);
        slow.join().unwrap();
    }

    #[test]
    fn a_late_byte_gives_a_reader_no_new_limit() {
        gets_no_new_limit(
            |mut theirs| theirs.write_all(b"x").unwrap(),
            |stream| stream.read_exact(&mut [0; 2]),
        );
    }

    #[test]
    fn a_late_bit_of_room_gives_a_writer_no_new_limit() {
        gets_no_new_limit(
            |mut theirs| theirs.read_exact(&mut vec![0; 128 * 1_024]).unwrap(),
            |stream| stream.write_all(&more_than_fits()),
        );
    }

    #[test]
    fn a_slow_peer_cannot_stretch_the_deadline() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let slow = thread::spawn(move || {
            while (&theirs).write_all(b"x").is_ok() {
                thread::sleep(SHORT / 10);
            }
        });
        is_late(&ours, SHORT, |stream| stream.read_exact(&mut [0; 1_000]));
        drop(ours);
        slow.join().unwrap();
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
        fails(stream.write(b"x"), ErrorKind::BrokenPipe);
    }

    #[test]
    fn a_jump_over_the_deadline_refuses_what_came() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        (&theirs).write_all(b"x").unwrap();
        script(&[Some(1), Some(1), Some(3), Some(1), Some(3)]);
        let mut stream = TimedStream::new(&ours, scripted, Duration::from_secs(2)).unwrap();
        fails(stream.read(&mut [0]), ErrorKind::TimedOut);
        fails(stream.write(b"x"), ErrorKind::TimedOut);
    }

    #[test]
    fn an_error_of_the_clock_and_a_limit_past_its_end_are_errors() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        (&theirs).write_all(b"x").unwrap();
        script(&[None, Some(1), None, Some(1), None]);
        let new = || TimedStream::new(&ours, scripted, LONG);
        fails(new(), ErrorKind::Unsupported);
        let mut stream = new().unwrap();
        // The clock fails before the call of the socket, then after it.
        fails(stream.read(&mut [0]), ErrorKind::Unsupported);
        fails(stream.read(&mut [0]), ErrorKind::Unsupported);
        script(&[Some(1)]);
        let stream = TimedStream::new(&ours, scripted, Duration::MAX);
        fails(stream, ErrorKind::InvalidInput);
    }
}
