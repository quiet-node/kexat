//! The other side of each spike socket: agents and the owner that ask the core for work, a program
//! that sits on the courier's socket, a program that pushes a job to the courier, and one that makes
//! a request itself, to compare its time.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::process::{self, Command};
use std::thread;
use std::time::Duration;

use job_file::JobFile;
use jobframe::{read_send_reply, write_job, write_ready};
use spike_sys::{Interest, SecretBuffer, Timed, now_ms, wait_until};
use test_channel::TestChannel;

/// Longer than any job may take (SA 4.9.1), so that a missing answer of the core shows as such.
const ANSWER_MS: u64 = 70_000;
const ANSWER_CAP: u64 = 256;
/// How long a planted peer listens for bytes that must not come. A choice of this spike.
const PEER_MS: u64 = 5_000;
/// How long the peers of the reused process id wait for the script or the core. Longer than the core
/// waits for `ready` (SA 4.9.1).
const REUSE_MS: u64 = 60_000;
/// The cap of the value field (ADR 0060 section 4).
const VALUE_CAP: u64 = 64 * 1024;

/// One line of a load plan.
struct Request<'a> {
    at_ms: u64,
    socket: &'a str,
    command: &'a str,
}

impl<'a> Request<'a> {
    fn read(line: &'a str) -> Option<Self> {
        let mut parts = line.splitn(3, ' ');
        Some(Self {
            at_ms: parts.next()?.parse().ok()?,
            socket: parts.next()?,
            command: parts.next()?,
        })
    }
}

/// Sends every request of `plan` to the sockets in the folder `run`, each at its own time, and
/// writes one line for each in the order of the plan: the times of sending and of the answer, the
/// socket, the command and the answer, with tabs between them.
///
/// A line of the plan is `<milliseconds after the start> <socket file> <command>`.
///
/// # Errors
///
/// `InvalidData` for a line that is no request, before any is sent, or the error of `out`.
pub fn load(run: &Path, plan: &str, out: &mut impl Write) -> io::Result<()> {
    let requests: Vec<Request<'_>> = plan
        .lines()
        .map(Request::read)
        .collect::<Option<_>>()
        .ok_or(ErrorKind::InvalidData)?;
    let start_ms = now_ms();
    thread::scope(|scope| {
        let running: Vec<_> = requests
            .iter()
            .map(|request| {
                scope.spawn(move || {
                    let due_ms = start_ms.saturating_add(request.at_ms);
                    thread::sleep(Duration::from_millis(due_ms.saturating_sub(now_ms())));
                    let sent_ms = now_ms();
                    let answer = ask(&run.join(request.socket), request.command)
                        .unwrap_or_else(|error| format!("error {:?}", error.kind()));
                    (sent_ms, now_ms(), answer)
                })
            })
            .collect();
        for (request, thread) in requests.iter().zip(running) {
            let (sent_ms, answer_ms, answer) = thread.join().map_err(|_| ErrorKind::Other)?;
            let Request {
                socket, command, ..
            } = request;
            writeln!(
                out,
                "{sent_ms}\t{answer_ms}\t{socket}\t{command}\t{}",
                answer.trim_end()
            )?;
        }
        Ok(())
    })
}

fn ask(socket: &Path, command: &str) -> io::Result<String> {
    let mut stream = connect(socket, ANSWER_MS)?;
    stream.write_all(format!("{command}\n").as_bytes())?;
    let mut answer = String::new();
    stream.take(ANSWER_CAP).read_to_string(&mut answer)?;
    Ok(answer)
}

fn connect(socket: &Path, limit_ms: u64) -> io::Result<Timed<UnixStream>> {
    let socket = UnixStream::connect(socket)?;
    socket.set_nonblocking(true)?;
    Ok(Timed::new(socket, now_ms().saturating_add(limit_ms)))
}

/// Takes the place of the courier at `path` for `connections` connections: says `ready` as a
/// courier does and counts what the core sends. Writes one line for each: the time of its end, the
/// bytes, and `closed` or the error that ended it.
///
/// # Errors
///
/// Returns the error of the socket at `path`, of an accept or of `out`.
pub fn squat(path: &Path, connections: usize, out: &mut impl Write) -> io::Result<()> {
    let listener = UnixListener::bind(path)?;
    for socket in listener.incoming().take(connections) {
        planted(socket?, out)?;
    }
    Ok(())
}

/// Takes the place of the courier for one connection that launchd accepted, and writes the same
/// line as [`squat`]. The core then sees launchd as the listener, and only the audit token shows
/// the wrong account.
///
/// # Errors
///
/// Returns the error of `socket` or of `out`.
pub fn planted(socket: UnixStream, out: &mut impl Write) -> io::Result<()> {
    socket.set_nonblocking(true)?;
    let mut stream = Timed::new(socket, now_ms().saturating_add(PEER_MS));
    // A core that has refused this account already closed its end. The count shows it.
    let _ = write_ready(&mut stream);
    count(stream, out)
}

/// Takes the place of the courier at `path` for one connection, says `ready` and leaves the
/// connection to another process, so that the core's audit token names a process that has ended.
///
/// Writes `listening` with its own process id, then `accepted` once `keeper` runs with the
/// connection as its standard input. It says `ready` when the file `go` exists.
///
/// The kernel keeps, for each end of a connection, the id of the last process that read from it or
/// wrote to it, and `LOCAL_PEERTOKEN` looks up that id when it is asked (XNU `uipc_usrreq.c` and
/// `uipc_socket.c`, xnu-12377.1.9, read 2026-12-25).
///
/// # Errors
///
/// `TimedOut` when `go` does not appear, or the error of the socket, of `keeper` or of `out`.
pub fn leave(path: &Path, go: &Path, keeper: &mut Command, out: &mut impl Write) -> io::Result<()> {
    let listener = UnixListener::bind(path)?;
    writeln!(out, "listening {}", process::id())?;
    let (socket, _) = listener.accept()?;
    let deadline_ms = now_ms().saturating_add(REUSE_MS);
    keeper.stdin(OwnedFd::from(socket.try_clone()?)).spawn()?;
    writeln!(out, "accepted")?;
    while !go.exists() {
        if now_ms() >= deadline_ms {
            return Err(ErrorKind::TimedOut.into());
        }
        thread::sleep(Duration::from_millis(10));
    }
    socket.set_nonblocking(true)?;
    write_ready(&mut Timed::new(socket, deadline_ms)).map_err(|_| ErrorKind::BrokenPipe.into())
}

/// Keeps the connection that [`leave`] left, and writes the same line as [`squat`].
///
/// It reads nothing before the core has sent bytes or closed its end: a read would make this
/// process the one that the audit token names.
///
/// # Errors
///
/// Returns the error of `socket` or of `out`.
pub fn keep(socket: UnixStream, out: &mut impl Write) -> io::Result<()> {
    socket.set_nonblocking(true)?;
    let deadline_ms = now_ms().saturating_add(REUSE_MS);
    wait_until(socket.as_fd(), Interest::Read, deadline_ms)?;
    count(Timed::new(socket, now_ms().saturating_add(PEER_MS)), out)
}

/// Sends the update job of the file text `job` to the courier's socket at `path` without waiting for
/// `ready`, and counts what comes back. Writes the same line as [`squat`].
///
/// # Errors
///
/// `InvalidData` for a file that is no update job, or the error of the socket or of `out`.
pub fn push(path: &Path, job: &str, out: &mut impl Write) -> io::Result<()> {
    let file = JobFile::read(job).map_err(|_| ErrorKind::InvalidData)?;
    let total_ms = file.total_ms();
    let job = file
        .into_job(total_ms, || Err(ErrorKind::Unsupported.into()))
        .map_err(|_| ErrorKind::InvalidData)?;
    let mut stream = connect(path, PEER_MS)?;
    // A courier that has refused this account already closed its end. The count shows it.
    let _ = write_job(&mut stream, &job);
    count(stream, out)
}

/// Makes the request of the send job `job` in this process, through the same exchange code as the
/// courier but with no core, no launch and no queue, and writes the milliseconds it took and the
/// answer. This is the direct request of item (8). The name lookup and the TLS handshake are new for
/// each process, so one process makes one request.
///
/// # Errors
///
/// `InvalidData` for a file that is no send job or a value of no length, or the error of the value
/// file, of the socket pair or of `out`.
pub fn direct(
    job: &str,
    value: &Path,
    channel: &TestChannel,
    out: &mut impl Write,
) -> io::Result<()> {
    let file = JobFile::read(job).map_err(|_| ErrorKind::InvalidData)?;
    if !file.is_send() {
        return Err(ErrorKind::InvalidData.into());
    }
    let total_ms = file.total_ms();
    let job = file
        .into_job(total_ms, || read_value(value))
        .map_err(|_| ErrorKind::InvalidData)?;
    let (near, far) = UnixStream::pair()?;
    near.set_nonblocking(true)?;
    let start_ms = now_ms();
    let mut near = Timed::new(near, start_ms.saturating_add(ANSWER_MS));
    let (end_ms, answer) = thread::scope(|scope| {
        let reader = scope.spawn(move || {
            let reply = read_send_reply(&mut near);
            (now_ms(), reply)
        });
        // The answer that is read tells how it ended.
        let _ = exchange::run::run(job, &far, start_ms, channel);
        drop(far);
        reader.join().map_err(|_| io::Error::from(ErrorKind::Other))
    })?;
    let took_ms = end_ms.saturating_sub(start_ms);
    match answer {
        Ok(Ok(response)) => writeln!(out, "{took_ms}\tstatus {}", response.status),
        Ok(Err(failure)) => writeln!(out, "{took_ms}\tfailure {failure:?}"),
        Err(_) => writeln!(out, "{took_ms}\terror"),
    }
}

fn read_value(path: &Path) -> io::Result<SecretBuffer> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    if len == 0 || len > VALUE_CAP {
        return Err(ErrorKind::InvalidData.into());
    }
    let len = usize::try_from(len).map_err(|_| ErrorKind::InvalidData)?;
    let mut value = SecretBuffer::new(len)?;
    file.read_exact(value.bytes_mut())?;
    Ok(value)
}

/// Counts the bytes until the other side closes or the time is over.
fn count(mut stream: impl Read, out: &mut impl Write) -> io::Result<()> {
    let mut bytes = 0_usize;
    let mut part = [0; 4096];
    let end = loop {
        match stream.read(&mut part) {
            Ok(0) => break "closed".to_owned(),
            Ok(len) => bytes = bytes.saturating_add(len),
            Err(error) => break format!("{:?}", error.kind()),
        }
    };
    // One call, because two planted jobs can write to the same record.
    out.write_all(format!("{}\t{bytes}\t{end}\n", now_ms()).as_bytes())
}
