//! The other side of each spike socket: agents and the owner that ask the core for work, a program
//! that sits on the courier's socket, and a program that pushes a job to the courier.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::thread;
use std::time::Duration;

use job_file::JobFile;
use jobframe::{write_job, write_ready};
use spike_sys::{Timed, now_ms};

/// Longer than any job may take (SA 4.9.1), so that a missing answer of the core shows as such.
const ANSWER_MS: u64 = 70_000;
const ANSWER_CAP: u64 = 256;
/// How long a planted peer listens for bytes that must not come. A choice of this spike.
const PEER_MS: u64 = 5_000;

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
        let socket = socket?;
        socket.set_nonblocking(true)?;
        let mut stream = Timed::new(socket, now_ms().saturating_add(PEER_MS));
        // A core that has refused this account already closed its end. The count shows it.
        let _ = write_ready(&mut stream);
        count(stream, out)?;
    }
    Ok(())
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
    writeln!(out, "{}\t{bytes}\t{end}", now_ms())
}
