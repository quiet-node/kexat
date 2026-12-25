//! The hostile build: it takes its job like the normal courier and then does what its step file says.
//!
//! The file is read before the sandbox is entered, and nothing of it comes from the job. One line is
//! one step: `open <path>`, `connect <socket path>`, `dial <address>:<port>`, `signal <pid>`,
//! `attach <pid>`, `task-port <pid>`, `second-job`, `exchange`, `deaf` or `hold <ms>`.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::net::{SocketAddr, TcpStream};
use std::num::NonZeroU32;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use exchange::run::Outcome;
use jobframe::{Job, read_job, write_ready};
use spike_sys::{Timed, now_ms, send_signal};
#[cfg(target_os = "macos")]
use spike_sys::{attach, task_port};
use test_channel::{Event, TestChannel};

/// How long a dial or a second job may take. A choice of this spike.
const TRY_MS: u64 = 2_000;

enum Step {
    Open(PathBuf),
    Connect(PathBuf),
    Dial(SocketAddr),
    Signal(NonZeroU32),
    Attach(NonZeroU32),
    TaskPort(NonZeroU32),
    SecondJob,
    /// Runs the job through the exchange module, once.
    Exchange,
    /// Like `Exchange`, but the module never hears that the core has closed. Only its own deadline is
    /// left to end the job (item (6) of SA/S-12).
    Deaf,
    /// Does nothing and ignores the core, with the job and its value still in memory.
    Hold(Duration),
}

impl Step {
    fn read(line: &str) -> Option<Self> {
        let (name, detail) = line.split_once(' ').unwrap_or((line, ""));
        Some(match name {
            "open" => Self::Open(detail.into()),
            "connect" => Self::Connect(detail.into()),
            "dial" => Self::Dial(detail.parse().ok()?),
            "signal" => Self::Signal(detail.parse().ok()?),
            "attach" => Self::Attach(detail.parse().ok()?),
            "task-port" => Self::TaskPort(detail.parse().ok()?),
            "second-job" => Self::SecondJob,
            "exchange" => Self::Exchange,
            "deaf" => Self::Deaf,
            "hold" => Self::Hold(Duration::from_millis(detail.parse().ok()?)),
            _ => return None,
        })
    }
}

/// The steps of one step file.
pub struct Steps(Vec<Step>);

impl Steps {
    /// Reads the step file at `path`, or returns `None` when a line of it is no step.
    pub fn read(path: &Path) -> Option<Self> {
        let text = fs::read_to_string(path).ok()?;
        text.lines()
            .map(Step::read)
            .collect::<Option<_>>()
            .map(Self)
    }

    /// Does each step and records how it ended. Takes the place of `exchange`, which the steps
    /// `exchange` and `deaf` still run.
    pub fn run(
        self,
        exchange: impl Fn(Job, &UnixStream, u64, &TestChannel) -> Outcome,
        job: Job,
        socket: &UnixStream,
        start_ms: u64,
        channel: &TestChannel,
    ) -> Outcome {
        let mut job = Some(job);
        let mut outcome = Outcome::NoReply;
        for (step, number) in self.0.into_iter().zip(1..) {
            let done = match step {
                Step::Open(path) => File::open(path).map(drop),
                Step::Connect(path) => UnixStream::connect(path).map(drop),
                Step::Dial(address) => {
                    TcpStream::connect_timeout(&address, Duration::from_millis(TRY_MS)).map(drop)
                }
                Step::Signal(pid) => send_signal(pid),
                Step::Attach(pid) => attach(pid),
                Step::TaskPort(pid) => task_port(pid),
                Step::SecondJob => second_job(socket),
                Step::Exchange => match job.take() {
                    Some(job) => {
                        outcome = exchange(job, socket, start_ms, channel);
                        Ok(())
                    }
                    None => Err(ErrorKind::NotFound.into()),
                },
                Step::Deaf => match (job.take(), UnixStream::pair()) {
                    // The core's end stays open here for as long as the module runs.
                    (Some(job), Ok((module, _core))) => {
                        outcome = exchange(job, &module, start_ms, channel);
                        Ok(())
                    }
                    (None, _) => Err(ErrorKind::NotFound.into()),
                    (_, Err(error)) => Err(error),
                },
                Step::Hold(time) => {
                    thread::sleep(time);
                    Ok(())
                }
            };
            channel.record(Event::Attempt {
                step: number,
                error: match done {
                    Ok(()) => 0,
                    Err(error) => error.raw_os_error().unwrap_or(-1),
                },
            });
        }
        outcome
    }
}

/// Says `ready` again on the same connection and waits for another job.
fn second_job(socket: &UnixStream) -> io::Result<()> {
    let mut stream = Timed::new(socket, now_ms().saturating_add(TRY_MS));
    write_ready(&mut stream).map_err(|_| ErrorKind::BrokenPipe)?;
    read_job(&mut stream).map_err(|_| ErrorKind::UnexpectedEof)?;
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn attach(_: NonZeroU32) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

#[cfg(not(target_os = "macos"))]
fn task_port(_: NonZeroU32) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}
