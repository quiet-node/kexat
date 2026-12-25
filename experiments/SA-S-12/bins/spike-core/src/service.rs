//! What the spike core does for its clients: requests of agents, the update check, and the
//! stand-ins for backup and restore.
//!
//! The vault is one file with one generated value, and nothing in it is encrypted. Item (4) needs
//! the phases to happen, not the real formats.

use std::fmt::{self, Display, Formatter};
use std::fs::{self, File, Permissions};
use std::io::{self, ErrorKind, Read, Write};
use std::num::NonZeroU32;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use job_file::{JobFile, JobFileError};
use jobframe::{Failure, UpstreamReason, WriteError, read_send_reply, read_update_reply};
use spike_sys::{SecretBuffer, Timed, now_ms};

use crate::{Busy, Checks, NoJob, PeerSource, PeerToken, SessionId, Setting, Slots, hand_off};

/// The cap of a secret value (ADR 0060 section 4).
const VALUE_CAP: u64 = 64 * 1024;
const COMMAND_CAP: usize = 96;
const CLIENT_MS: u64 = 5_000;

/// The sockets of the core that a client may connect to (SA 4.3).
#[derive(Clone, Copy)]
enum SocketName {
    /// Takes `update <job>`, `backup` and `restore`.
    Owner,
    /// Takes `<session> <job>`.
    Agent,
    /// Only counts who connects.
    SshAgent,
    /// Only counts who connects.
    Fill,
}

impl SocketName {
    const ALL: [Self; 4] = [Self::Owner, Self::Agent, Self::SshAgent, Self::Fill];

    fn file_name(self) -> &'static str {
        match self {
            Self::Owner => "owner.sock",
            Self::Agent => "agent.sock",
            Self::SshAgent => "ssh-agent.sock",
            Self::Fill => "fill.sock",
        }
    }
}

/// The end of one command. Its text is the client's reply and the last column of the record.
enum Outcome {
    Status(u16),
    UpdateBody(usize),
    Failure(Failure),
    /// `upstream_error` 8: the courier ended without a reply (ADR 0060 section 4).
    CourierEnded,
    Busy(Busy),
    Copied,
    BadCommand,
}

impl Display for Outcome {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status(status) => write!(out, "status {status}"),
            Self::UpdateBody(len) => write!(out, "update {len}"),
            Self::Failure(failure) => write!(out, "failure {failure:?}"),
            Self::CourierEnded => out.write_str("failure Upstream(CourierEnded)"),
            Self::Busy(busy) => write!(out, "busy {busy:?}"),
            Self::Copied => out.write_str("copied"),
            Self::BadCommand => out.write_str("bad-command"),
        }
    }
}

/// The times and checks of one courier job. A column that the job did not reach holds `-`.
#[derive(Default)]
struct Trace {
    slot_ms: Option<u64>,
    connected_ms: Option<u64>,
    checks: Checks,
    stop: Option<NoJob>,
}

/// Serves the four sockets under `root/run` for as long as the process lives.
///
/// `root/core.setting` holds one line: the couriers that may run at once, the share of one session,
/// the waiting limit in milliseconds, and the uid of the one account that the sockets serve.
///
/// # Errors
///
/// `InvalidData` for a wrong setting, or the error of a file or socket at the start.
pub fn serve(root: &Path, courier_uid: NonZeroU32, peer: impl PeerSource + Sync) -> io::Result<()> {
    let setting = fs::read_to_string(root.join("core.setting"))?;
    let (setting, client_uid) = read_setting(&setting).ok_or(ErrorKind::InvalidData)?;
    let core = Core {
        root: root.to_owned(),
        courier_uid,
        client_uid,
        slots: Slots::new(setting),
        peer,
        log: File::options()
            .append(true)
            .open(root.join("test/core.log"))?,
        commands: AtomicU32::new(1),
    };
    let mut listeners = Vec::new();
    for name in SocketName::ALL {
        let path = root.join("run").join(name.file_name());
        // A core that was killed leaves its sockets behind.
        match fs::remove_file(&path) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => listeners.push((name, UnixListener::bind(&path)?)),
        }
        // The core's own check of the uid must be what refuses a client, so the file lets all in.
        fs::set_permissions(&path, Permissions::from_mode(0o666))?;
    }
    thread::scope(|scope| {
        for (name, listener) in &listeners {
            let core = &core;
            scope.spawn(move || {
                for socket in listener.incoming() {
                    match socket {
                        Ok(socket) => {
                            scope.spawn(move || core.serve(*name, socket));
                        }
                        // Out of descriptors: the next try is no use before a connection has ended.
                        Err(_) => thread::sleep(Duration::from_millis(10)),
                    }
                }
            });
        }
    });
    Ok(())
}

fn read_setting(text: &str) -> Option<(Setting, u32)> {
    let mut numbers = text.split_whitespace();
    let couriers = numbers.next()?.parse().ok()?;
    let share = numbers.next()?.parse().ok()?;
    let waiting_limit_ms = numbers.next()?.parse().ok()?;
    let client_uid = numbers.next()?.parse().ok()?;
    let setting = Setting::new(couriers, share, waiting_limit_ms)?;
    numbers.next().is_none().then_some((setting, client_uid))
}

/// The spike core. Its files lie at fixed places under one folder.
struct Core<P> {
    root: PathBuf,
    courier_uid: NonZeroU32,
    client_uid: u32,
    slots: Slots,
    peer: P,
    log: File,
    commands: AtomicU32,
}

impl<P: PeerSource> Core<P> {
    /// Serves one connection to `name`: at most one command and its reply.
    fn serve(&self, name: SocketName, socket: UnixStream) {
        let uid = self.peer.uid(&socket);
        let admitted = uid.as_ref().is_ok_and(|uid| *uid == self.client_uid);
        self.record(format_args!(
            "accept\t{}\t{}\t{}",
            name.file_name(),
            column(uid.ok()),
            if admitted { "admitted" } else { "refused" }
        ));
        if !admitted || matches!(name, SocketName::SshAgent | SocketName::Fill) {
            return;
        }
        let Some(command) = read_command(&socket) else {
            return;
        };
        let outcome = match name {
            SocketName::Agent => self.agent_command(&command),
            _ => self.owner_command(&command),
        };
        // The client may be gone. The record already holds the outcome.
        let deadline_ms = now_ms().saturating_add(CLIENT_MS);
        let _ = Timed::new(socket, deadline_ms).write_all(format!("{outcome}\n").as_bytes());
    }

    fn agent_command(&self, command: &str) -> Outcome {
        let Some((session, job)) = command.split_once(' ') else {
            return Outcome::BadCommand;
        };
        let Ok(session) = session.parse() else {
            return Outcome::BadCommand;
        };
        let asked_ms = now_ms();
        self.courier_job(session, job, asked_ms, true, || {
            self.slots.take(SessionId(session))
        })
    }

    fn owner_command(&self, command: &str) -> Outcome {
        let (from, to) = match command {
            "backup" => ("data/value", "backup/value"),
            "restore" => ("backup/value", "data/value"),
            _ => {
                let Some(job) = command.strip_prefix("update ") else {
                    return Outcome::BadCommand;
                };
                return self.courier_job(0, job, now_ms(), false, || {
                    self.slots.take_update().ok_or(Busy::Requests)
                });
            }
        };
        let copied = fs::copy(self.root.join(from), self.root.join(to));
        let outcome = match copied {
            Ok(_) => Outcome::Copied,
            Err(_) => Outcome::BadCommand,
        };
        self.record(format_args!("{command}\t{outcome}"));
        outcome
    }

    /// Runs the job of one job file, and writes its record. The deadline counts from `asked_ms`, so
    /// the wait for a slot is part of it (SA 4.9.1).
    fn courier_job<S>(
        &self,
        session: u32,
        name: &str,
        asked_ms: u64,
        is_send: bool,
        take_slot: impl FnOnce() -> Result<S, Busy>,
    ) -> Outcome {
        let Some(file) = self.job_file(name).filter(|file| file.is_send() == is_send) else {
            return Outcome::BadCommand;
        };
        let mut trace = Trace::default();
        let outcome = match take_slot() {
            Ok(_slot) => {
                trace.slot_ms = Some(now_ms());
                self.run(file, asked_ms, &mut trace)
            }
            Err(busy) => Outcome::Busy(busy),
        };
        self.record(format_args!(
            "job\t{}\t{session}\t{name}\t{asked_ms}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{outcome}",
            self.commands.fetch_add(1, Ordering::Relaxed),
            column(trace.slot_ms),
            column(trace.connected_ms),
            column(trace.checks.uid),
            column(trace.checks.early_token),
            column(trace.checks.ready_ms),
            column(trace.checks.token),
            column(trace.stop.map(|stop| format!("{stop:?}"))),
        ));
        outcome
    }

    fn run(&self, file: JobFile, asked_ms: u64, trace: &mut Trace) -> Outcome {
        let deadline_ms = asked_ms.saturating_add(file.total_ms().into());
        let is_send = file.is_send();
        let socket = match UnixStream::connect(self.root.join("courier/job.sock")) {
            Ok(socket) => socket,
            Err(error) => {
                trace.stop = Some(NoJob::Call(error.kind()));
                return Outcome::CourierEnded;
            }
        };
        trace.connected_ms = Some(now_ms());
        let hand_off = hand_off(
            socket,
            self.courier_uid,
            deadline_ms,
            &self.peer,
            |left_ms| {
                file.into_job(left_ms, || self.value())
                    .map_err(|error| match error {
                        JobFileError::Value(kind) => kind.into(),
                        _ => ErrorKind::InvalidData.into(),
                    })
            },
        );
        trace.checks = hand_off.checks;
        let mut stream = match hand_off.outcome {
            Ok(stream) => stream,
            Err(NoJob::Write(WriteError::InjectedHeader)) => {
                return Outcome::Failure(Failure::ForbiddenRequest);
            }
            Err(stop) => {
                trace.stop = Some(stop);
                return ended(deadline_ms);
            }
        };
        let reply = if is_send {
            read_send_reply(&mut stream)
                .map(|reply| reply.map(|response| Outcome::Status(response.status)))
        } else {
            read_update_reply(&mut stream)
                .map(|reply| reply.map(|body| Outcome::UpdateBody(body.len())))
        };
        match reply {
            Ok(reply) => reply.unwrap_or_else(Outcome::Failure),
            Err(_) => ended(deadline_ms),
        }
    }

    fn job_file(&self, name: &str) -> Option<JobFile> {
        // Only a plain name, so that no command names a file outside the folder.
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        if name.is_empty() || !name.bytes().all(plain) {
            return None;
        }
        let text = fs::read_to_string(self.root.join("jobs").join(name)).ok()?;
        JobFile::read(&text).ok()
    }

    /// Reads the value for one job. The core keeps no copy between jobs.
    fn value(&self) -> io::Result<SecretBuffer> {
        let mut file = File::open(self.root.join("data/value"))?;
        let len = file.metadata()?.len();
        if len == 0 || len > VALUE_CAP {
            return Err(ErrorKind::InvalidData.into());
        }
        let len = usize::try_from(len).map_err(|_| ErrorKind::InvalidData)?;
        let mut value = SecretBuffer::new(len)?;
        file.read_exact(value.bytes_mut())?;
        Ok(value)
    }

    /// Writes one line with one call, so that lines of two threads never mix.
    fn record(&self, columns: fmt::Arguments<'_>) {
        // A lost line leaves the case undecided when it is judged. The service itself goes on.
        let _ = (&self.log).write(format!("{}\t{columns}\n", now_ms()).as_bytes());
    }
}

/// How a job without a reply ends (ADR 0060 section 4).
fn ended(deadline_ms: u64) -> Outcome {
    if now_ms() >= deadline_ms {
        Outcome::Failure(Failure::Upstream(UpstreamReason::Deadline))
    } else {
        Outcome::CourierEnded
    }
}

fn read_command(socket: &UnixStream) -> Option<String> {
    socket.set_nonblocking(true).ok()?;
    let mut stream = Timed::new(socket, now_ms().saturating_add(CLIENT_MS));
    let mut line = Vec::new();
    loop {
        let mut byte = [0];
        stream.read_exact(&mut byte).ok()?;
        if byte == *b"\n" {
            return String::from_utf8(line).ok();
        }
        if line.len() == COMMAND_CAP {
            return None;
        }
        line.extend(byte);
    }
}

fn column(value: Option<impl Display>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

impl Display for PeerToken {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        write!(out, "{}:{}", self.uid, self.pid)
    }
}
