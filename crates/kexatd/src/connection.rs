//! The connections: who gets one, and the hello and the requests on it (ADR 0060, sections 1 to 3).

use std::io::{self, Read};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use kexat_ipc::frame::{FrameError, write_refusal};
use kexat_ipc::message::{read_hello, read_setup, write_hello_reply, write_setup_reply};
use kexat_ipc::stream::{FRAME_TIME, HELLO_TIME, TimedStream};
use kexat_sys::{check_peer, monotonic_now};

use crate::vault::Job;

/// The most connections at one time (SA 3.2). One more is closed at once.
pub(crate) const MOST_CONNECTIONS: usize = 32;

/// The pause after an `accept` that failed, for example because the process has too many open files. It
/// would fail again at once and keep a processor busy.
const PAUSE: Duration = Duration::from_millis(100);

/// Accepts connections as long as the process lives, and gives each a thread of its own. Nothing here
/// waits for a peer (ADR 0055, item 2).
pub(crate) fn accept_all(listener: &UnixListener, jobs: &SyncSender<Job>) {
    // Each connection holds a copy, so the number of copies beside this one is that of the connections.
    let places = Arc::new(());
    loop {
        let Ok((stream, _)) = listener.accept() else {
            thread::sleep(PAUSE);
            continue;
        };
        if Arc::strong_count(&places) > MOST_CONNECTIONS {
            continue;
        }
        let (place, jobs) = (Arc::clone(&places), jobs.clone());
        // When the system gives no thread, the connection is closed and the next one gets its chance.
        let _ = thread::Builder::new().spawn(move || {
            // It goes before the stream, so a peer that sees the end finds the place free.
            let _place = place;
            // The time of the hello runs from here, so that the check of the peer counts too.
            let Ok(hello) = TimedStream::new(&stream, monotonic_now, HELLO_TIME) else {
                return;
            };
            if check_peer(&stream).is_ok() {
                serve(&stream, hello, &jobs);
            }
        });
    }
}

/// Serves a connection whose peer has passed the check, until its end. `hello` is the same stream with
/// the time for the hello, which runs already. The caller closes the stream.
fn serve(stream: &UnixStream, hello: TimedStream<'_>, jobs: &SyncSender<Job>) {
    if let Err(error) = requests(stream, hello, jobs)
        && let Ok(mut frame) = limited(stream)
    {
        // The connection ends in every case, so nothing changes when the refusal does not arrive.
        let _ = write_refusal(&mut frame, &error);
    }
}

/// Reads the hello and then one request after the other, and answers each before the next one.
///
/// # Errors
///
/// The reason for the end. That the peer has closed the connection is one too.
fn requests(
    stream: &UnixStream,
    mut hello: TimedStream<'_>,
    jobs: &SyncSender<Job>,
) -> Result<(), FrameError> {
    read_hello(&mut hello)?;
    let state = ask(jobs, Job::State)?;
    write_hello_reply(&mut limited(stream)?, state).map_err(ended)?;
    // The hello has the operation id 1.
    for op_id in 2..=u64::MAX {
        next_request(stream, op_id)?;
        let (outcome, state) = ask(jobs, Job::Setup)?;
        write_setup_reply(&mut limited(stream)?, op_id, state, outcome).map_err(ended)?;
    }
    Ok(())
}

/// Waits without a limit for the first byte of the next request, then reads the rest in the time for a
/// frame (ADR 0060 section 1, Deadlines). Setup is the one request that there is.
///
/// # Errors
///
/// As [`requests`].
fn next_request(stream: &UnixStream, op_id: u64) -> Result<(), FrameError> {
    let mut idle = stream;
    let mut first = [0];
    // The frame before has left its timeout on the socket. macOS refuses this call when the peer has
    // closed the connection: a request that still waits there is dropped, as nobody reads its answer.
    idle.set_read_timeout(None).map_err(ended)?;
    idle.read_exact(&mut first).map_err(ended)?;
    read_setup(&mut first.as_slice().chain(limited(stream)?), op_id)
}

/// The stream with the time for one frame, which starts now.
///
/// # Errors
///
/// The error of the clock, as the end of the stream: without a clock there is no limit.
fn limited(stream: &UnixStream) -> Result<TimedStream<'_>, FrameError> {
    TimedStream::new(stream, monotonic_now, FRAME_TIME).map_err(ended)
}

/// An error of the stream, without its text. No refusal frame follows it.
fn ended(error: io::Error) -> FrameError {
    FrameError::Stream(error.kind())
}

/// Hands a job to the thread of the vault and waits for the answer.
///
/// # Errors
///
/// An error of the stream when that thread has ended, which it does only with the process.
fn ask<T>(jobs: &SyncSender<Job>, job: fn(SyncSender<T>) -> Job) -> Result<T, FrameError> {
    let gone = FrameError::Stream(io::ErrorKind::BrokenPipe);
    let (answer, result) = sync_channel(1);
    jobs.send(job(answer)).map_err(|_| gone)?;
    result.recv().map_err(|_| gone)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::mpsc::Receiver;

    use kexat_ipc::message::{
        ReplyError, SetupError, VaultState, read_hello_reply, read_setup_reply, write_hello,
        write_setup,
    };

    use super::*;

    /// Long enough for every answer, so that a test fails instead of waiting for ever.
    const PATIENCE: Duration = Duration::from_secs(20);

    /// A made-up vault that can be set up once. Gives back how many setups have reached it.
    fn vault(jobs: &Receiver<Job>) -> usize {
        let mut setups: usize = 0;
        let mut state = VaultState::Uninitialized;
        for job in jobs {
            match job {
                Job::State(answer) => answer.send(state).unwrap(),
                Job::Setup(answer) => {
                    let outcome = match state {
                        VaultState::Uninitialized => Ok(()),
                        _ => Err(SetupError::VaultExists),
                    };
                    setups = setups.saturating_add(1);
                    state = VaultState::Unlocked;
                    answer.send((outcome, state)).unwrap();
                }
            }
        }
        setups
    }

    /// Runs `client` against a connection with this limit for the hello. Gives back how many setups have
    /// reached the vault when the connection has ended.
    fn setups(limit: Duration, client: impl FnOnce(&UnixStream)) -> usize {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_read_timeout(Some(PATIENCE)).unwrap();
        let (jobs, inbox) = sync_channel(1);
        let vault = thread::spawn(move || vault(&inbox));
        let served = thread::spawn(move || {
            let hello = TimedStream::new(&theirs, monotonic_now, limit).unwrap();
            serve(&theirs, hello, &jobs);
        });
        client(&ours);
        drop(ours);
        served.join().unwrap();
        vault.join().unwrap()
    }

    /// Greets, and returns the state in the reply.
    fn greet(mut stream: &UnixStream) -> Result<VaultState, ReplyError> {
        write_hello(&mut stream).unwrap();
        read_hello_reply(&mut stream)
    }

    /// Whether the other side closes the connection with nothing more on it. Linux reports the bytes that
    /// the other side has not read as a reset.
    fn is_closed(mut stream: &UnixStream) -> bool {
        match stream.read(&mut [0]) {
            Ok(count) => count == 0,
            Err(error) => error.kind() == io::ErrorKind::ConnectionReset,
        }
    }

    #[test]
    fn a_second_setup_on_one_connection_is_told_that_a_vault_exists() {
        let count = setups(HELLO_TIME, |mut stream| {
            assert_eq!(greet(stream), Ok(VaultState::Uninitialized));
            for (op_id, outcome) in [(2, Ok(())), (3, Err(SetupError::VaultExists))] {
                write_setup(&mut stream, op_id).unwrap();
                let reply = read_setup_reply(&mut stream, op_id);
                assert_eq!(reply, Ok((outcome, VaultState::Unlocked)));
            }
        });
        assert_eq!(count, 2);
    }

    #[test]
    fn another_build_is_refused() {
        let count = setups(HELLO_TIME, |mut stream| {
            let mut frame = Vec::new();
            write_hello(&mut frame).unwrap();
            // The first byte of the build, after the header and the tag and length of the field.
            frame[22] = 1;
            stream.write_all(&frame).unwrap();
            assert_eq!(read_hello_reply(&mut stream), Err(ReplyError::Outdated));
            assert!(is_closed(stream));
        });
        assert_eq!(count, 0);
    }

    #[test]
    fn a_request_that_breaks_a_rule_is_refused_and_does_not_reach_the_vault() {
        // A setup in the place of the hello, a second hello, and a setup with a wrong id.
        for (greets, op_id) in [(false, 1), (true, 1), (true, 3)] {
            let count = setups(HELLO_TIME, |mut stream| {
                if greets {
                    greet(stream).unwrap();
                }
                if greets && op_id == 1 {
                    write_hello(&mut stream).unwrap();
                } else {
                    write_setup(&mut stream, op_id).unwrap();
                }
                let reply = read_setup_reply(&mut stream, op_id);
                assert_eq!(reply, Err(ReplyError::Refused), "{greets} {op_id}");
                assert!(is_closed(stream), "{greets} {op_id}");
            });
            assert_eq!(count, 0, "{greets} {op_id}");
        }
    }

    #[test]
    fn a_silent_peer_is_closed_without_an_answer_when_the_time_of_the_hello_is_over() {
        let limit = Duration::from_millis(200);
        setups(limit, |stream| assert!(is_closed(stream)));
        setups(limit, |mut stream| {
            stream.write_all(&[0]).unwrap();
            assert!(is_closed(stream));
        });
    }

    /// Longer than the limit of the hello, whose timeout stays on the socket.
    #[test]
    fn the_wait_between_two_requests_has_no_limit() {
        let count = setups(Duration::from_secs(1), |mut stream| {
            greet(stream).unwrap();
            thread::sleep(Duration::from_secs(2));
            write_setup(&mut stream, 2).unwrap();
            let reply = read_setup_reply(&mut stream, 2);
            assert_eq!(reply, Ok((Ok(()), VaultState::Unlocked)));
        });
        assert_eq!(count, 1);
    }

    #[test]
    fn a_request_that_stops_after_its_first_byte_ends_the_connection() {
        let count = setups(HELLO_TIME, |mut stream| {
            greet(stream).unwrap();
            stream.write_all(&[0]).unwrap();
            assert!(is_closed(stream));
        });
        assert_eq!(count, 0);
    }

    /// Linux has no check of the peer, so every connection would be refused there.
    #[test]
    #[cfg(target_os = "macos")]
    fn one_connection_too_many_is_closed_until_another_one_ends() {
        use std::time::Instant;

        let home = crate::run_folder::tests::Home::new("many");
        let (listener, _lock) = crate::run_folder::open(&home.0).unwrap();
        let (jobs, inbox) = sync_channel(MOST_CONNECTIONS);
        thread::spawn(move || vault(&inbox));
        thread::spawn(move || accept_all(&listener, &jobs));

        let socket = kexat_ipc::place::socket_path(&home.0).unwrap();
        let connect = || UnixStream::connect(&socket).unwrap();
        let mut streams: Vec<_> = (0..MOST_CONNECTIONS).map(|_| connect()).collect();
        for stream in &streams {
            assert_eq!(greet(stream), Ok(VaultState::Uninitialized));
        }
        let start = Instant::now();
        assert!(is_closed(&connect()));
        assert!(start.elapsed() < HELLO_TIME);

        let ending = streams.pop().unwrap();
        ending.shutdown(std::net::Shutdown::Write).unwrap();
        assert!(is_closed(&ending));
        assert_eq!(greet(&connect()), Ok(VaultState::Uninitialized));
    }
}
