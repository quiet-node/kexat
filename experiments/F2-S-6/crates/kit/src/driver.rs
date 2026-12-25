//! Plays the core for one courier process: starts it, hands it one job over a socket pair and
//! watches what it does.

use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use job_file::JobFile;
use jobframe::{
    Failure, UpstreamReason, read_ready, read_send_reply, read_update_reply, write_job,
};
use spike_sys::{SecretBuffer, Timed, now_ms};

use crate::cases::{Case, Core, End};
use crate::render;
use crate::server::{Connection, Follow, serve};
use crate::steps::Step;

/// How long a new process may take to write its `ready` frame.
const READY_MS: u64 = 10_000;
/// How long after the total deadline of its job a process is killed.
const KILL_AFTER_MS: u64 = 5_000;
/// How often the driver looks whether the process has ended.
const POLL: Duration = Duration::from_millis(2);
/// More than the longest reply frame, which is 1 MiB and 128 KiB.
const REPLY_CAP: u64 = 2 << 20;

/// How to start a courier.
pub struct Courier {
    /// A program that takes the path of an event log and the name of a resolver, and finds its job
    /// socket at standard input.
    pub program: PathBuf,
    /// `names` for the module [`crate::names`] or `system` for the system resolver.
    pub resolver: String,
}

/// What was seen of one case.
pub struct Observed {
    /// The code and the reason of the reply, or `None` when none came.
    pub answer: Option<(u16, u16)>,
    /// A reply without a failure, in the form of [`crate::render`].
    pub reply: Option<String>,
    /// The port of the server.
    pub port: u16,
    /// The bytes of each connection, in the order of arrival.
    pub requests: Vec<Vec<u8>>,
    /// The total time that the job had.
    pub total_ms: u64,
    /// From the job to the end of the process, or `None` when it had to be killed.
    pub end_ms: Option<u64>,
    /// All events, with commas between them.
    pub events: String,
}

/// Runs one case. The courier writes its events to `log`, and `follow` is the server's side of each
/// connection.
///
/// A case that has to reach its deadline gets at most `deadline_ms` of total time, so that a test
/// need not wait for the 55 seconds of its job.
///
/// # Errors
///
/// Returns an error when the run itself went wrong, a broken reply included. The case has then no
/// result.
pub fn run(
    case: &Case,
    courier: &Courier,
    log: &Path,
    deadline_ms: u32,
    follow: &impl Follow,
) -> Result<Observed, Box<dyn Error>> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    let Some(steps) = &case.server else {
        // The system does not give a port out again at once, so nothing listens on it.
        drop(listener);
        return talk(case, courier, log, deadline_ms, port);
    };
    with_server(&listener, steps, follow, || {
        talk(case, courier, log, deadline_ms, port)
    })
}

/// Runs `talk` beside a server and adds the requests that the server has seen.
fn with_server(
    listener: &TcpListener,
    steps: &[Step],
    follow: &impl Follow,
    talk: impl FnOnce() -> Result<Observed, Box<dyn Error>>,
) -> Result<Observed, Box<dyn Error>> {
    let stop = AtomicBool::new(false);
    let ended = Mutex::new(Vec::new());
    let (observed, served) = thread::scope(|scope| {
        let server = scope.spawn(|| {
            serve(listener, steps, &stop, follow, |connection| {
                ended
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(connection);
            })
        });
        let observed = talk();
        stop.store(true, Ordering::SeqCst);
        (observed, server.join())
    });
    let mut observed = observed?;
    served.map_err(|_| "the server panicked")??;
    let mut connections: Vec<Connection> =
        ended.into_inner().unwrap_or_else(PoisonError::into_inner);
    connections.sort_by_key(|connection| connection.number);
    observed.requests = connections
        .into_iter()
        .map(|connection| connection.received)
        .collect();
    Ok(observed)
}

/// A process that does not outlive this value, so that a server never waits for it in vain.
struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        // Both fail only when the process has already ended.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Process {
    fn has_ended_by(&mut self, deadline_ms: u64) -> io::Result<bool> {
        while self.0.try_wait()?.is_none() {
            if now_ms() >= deadline_ms {
                return Ok(false);
            }
            thread::sleep(POLL);
        }
        Ok(true)
    }
}

fn talk(
    case: &Case,
    courier: &Courier,
    log: &Path,
    deadline_ms: u32,
    port: u16,
) -> Result<Observed, Box<dyn Error>> {
    let file = JobFile::read(&case.job.replace("@PORT", &format!("{port:04x}")))
        .map_err(|fault| format!("job file: {fault:?}"))?;
    let is_send = file.is_send();
    let total_ms = match case.expected.end {
        End::Deadline => file.total_ms().min(deadline_ms),
        End::Any | End::Within(_) => file.total_ms(),
    };
    let job = file
        .into_job(total_ms, || secret(&case.value))
        .map_err(|fault| format!("job file: {fault:?}"))?;

    File::create(log)?;
    let (core, far_end) = UnixStream::pair()?;
    core.set_nonblocking(true)?;
    // The command is dropped at the end of this statement and with it the last copy of the far end
    // in this process. Otherwise the end of the courier would not close the connection.
    let mut process = Process(
        Command::new(&courier.program)
            .arg(log)
            .arg(&courier.resolver)
            .stdin(OwnedFd::from(far_end))
            .stdout(Stdio::null())
            .spawn()?,
    );
    let ready_by = now_ms().saturating_add(READY_MS);
    read_ready(&mut Timed::new(&core, ready_by)).map_err(|fault| format!("ready: {fault:?}"))?;

    let total_ms = u64::from(total_ms);
    let start_ms = now_ms();
    let kill_at = start_ms
        .saturating_add(total_ms)
        .saturating_add(KILL_AFTER_MS);
    write_job(&mut Timed::new(&core, kill_at), &job).map_err(|fault| format!("job: {fault:?}"))?;
    drop(job);

    let mut frame = Vec::new();
    // Closes the core's end for `Core::Close` and keeps it for every other behaviour.
    let core = match case.core {
        Core::Read => {
            frame = read_frame(&core, kill_at)?;
            Some(core)
        }
        Core::Close(time) => {
            thread::sleep(time);
            None
        }
        Core::Extra(time) => {
            thread::sleep(time);
            Timed::new(&core, kill_at).write_all(&[0])?;
            Some(core)
        }
        Core::Deaf => Some(core),
    };
    let has_ended = process.has_ended_by(kill_at)?;
    let end_ms = has_ended.then(|| now_ms().saturating_sub(start_ms));
    drop(core);

    let (answer, reply) = decode(&frame, is_send)?;
    Ok(Observed {
        answer,
        reply,
        port,
        requests: Vec::new(),
        total_ms,
        end_ms,
        events: events(&fs::read_to_string(log)?)?,
    })
}

fn secret(value: &[u8]) -> io::Result<SecretBuffer> {
    let mut buffer = SecretBuffer::new(value.len())?;
    buffer.bytes_mut().copy_from_slice(value);
    Ok(buffer)
}

/// Reads all that the courier sends. A courier that is still there at `kill_at` is killed later, so
/// that is no error here.
fn read_frame(core: &UnixStream, kill_at: u64) -> io::Result<Vec<u8>> {
    let mut frame = Vec::new();
    match Timed::new(core, kill_at)
        .take(REPLY_CAP)
        .read_to_end(&mut frame)
    {
        Err(error) if error.kind() != io::ErrorKind::TimedOut => Err(error),
        _ => Ok(frame),
    }
}

type Answer = (Option<(u16, u16)>, Option<String>);

/// Reads the one reply that `frame` holds, if it holds any byte.
fn decode(mut frame: &[u8], is_send: bool) -> Result<Answer, String> {
    if frame.is_empty() {
        return Ok((None, None));
    }
    let broken = |fault| format!("reply: {fault:?}");
    let (failure, text) = if is_send {
        let reply = read_send_reply(&mut frame).map_err(broken)?;
        let text = render::send_reply(&reply);
        (reply.err(), text)
    } else {
        let reply = read_update_reply(&mut frame).map_err(broken)?;
        let text = render::update_reply(&reply);
        (reply.err(), text)
    };
    if !frame.is_empty() {
        return Err("reply: bytes after the frame".to_owned());
    }
    Ok((Some(failure.map_or((0, 0), numbers)), text))
}

/// The code and the reason of `failure` in ADR 0060.
fn numbers(failure: Failure) -> (u16, u16) {
    match failure {
        Failure::HostsDiffer => (2, 0),
        Failure::Upstream(reason) => (
            9,
            match reason {
                UpstreamReason::NameResolution => 1,
                UpstreamReason::Connect => 2,
                UpstreamReason::Tls => 3,
                UpstreamReason::Deadline => 4,
                UpstreamReason::ClosedEarly => 5,
                UpstreamReason::Malformed => 6,
                UpstreamReason::HeadTooLarge => 7,
                UpstreamReason::UnexpectedStatus => 9,
                UpstreamReason::BodyTooLarge => 10,
            },
        ),
        Failure::ForbiddenRequest => (12, 0),
        Failure::Unscannable => (13, 0),
        Failure::PrivateAddress => (21, 0),
    }
}

/// The events of a log with lines of the form `<ms> <pid> <event>`.
fn events(log: &str) -> Result<String, String> {
    let events: Option<Vec<&str>> = log.lines().map(|line| line.splitn(3, ' ').nth(2)).collect();
    Ok(events.ok_or("a broken line in the event log")?.join(","))
}

#[cfg(test)]
mod tests {
    use jobframe::{Failure, UpstreamReason, write_send_reply};

    use super::{decode, events};

    #[test]
    fn a_failure_is_read_as_its_numbers() {
        let mut frame = Vec::new();
        let failure = Err(Failure::Upstream(UpstreamReason::Deadline));
        assert!(write_send_reply(&mut frame, &failure).is_ok());
        assert_eq!(decode(&frame, true), Ok((Some((9, 4)), None)));
        frame.push(0);
        assert!(decode(&frame, true).is_err());
        assert_eq!(decode(&[], true), Ok((None, None)));
    }

    #[test]
    fn events_lose_their_time_and_process() {
        let log = "5 77 start\n9 77 wiped value\n";
        assert_eq!(events(log).as_deref(), Ok("start,wiped value"));
        assert!(events("5 77\n").is_err());
    }
}
