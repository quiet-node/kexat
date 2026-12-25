//! One exchange: a job goes in, one request goes out, one reply goes back.
//!
//! Two threads share the work (ADR 0057). The exchange thread resolves, connects, sends and reads.
//! The watcher reads the job connection. When the core closes it, or at the total deadline, the
//! watcher wipes and ends the process, however long the exchange thread is stuck.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::os::unix::net::UnixStream;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use jobframe::{
    Failure, Job, Limits, SendReply, UpdateReply, UpstreamReason, write_send_reply,
    write_update_reply,
};
use spike_sys::{SecretBuffer, Timed, now_ms};
use test_channel::{Event, ExitReason, TestChannel};
use zeroize::Zeroizing;

use crate::address::is_public;
use crate::reply::assemble;
use crate::request::{Injected, Request};
use crate::response::{Decoder, Kind, Progress};
use crate::scrub::Scrubber;

/// How long after the total deadline the exchange thread gives up by itself. The watcher ends the
/// process at the deadline, so this is reached only when the watcher could not.
const LAST_RESORT_MS: u64 = 500;
const READ_SIZE: usize = 16 * 1024;

/// How an exchange ended. Every secret buffer is wiped by then.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The whole reply was written.
    ReplyWritten,
    /// No whole reply was written.
    NoReply,
}

/// Runs `job`, with the system's name lookup, and writes the reply to `socket`.
///
/// `start_ms` is the time of [`now_ms`] at which the job's total time started. The process ends in
/// this call, with no reply, when the core closes `socket` or sends more bytes on it, and at the
/// total deadline. The call leaves `socket` in non-blocking mode.
pub fn run(job: Job, socket: &UnixStream, start_ms: u64, channel: &TestChannel) -> Outcome {
    run_with_resolver(job, socket, start_ms, channel, |host, port| {
        Ok((host, port).to_socket_addrs()?.collect())
    })
}

/// [`run`] with another name lookup, so that a test can stall it or choose its answer.
pub fn run_with_resolver(
    job: Job,
    socket: &UnixStream,
    start_ms: u64,
    channel: &TestChannel,
    resolve: impl Fn(&str, u16) -> io::Result<Vec<SocketAddr>>,
) -> Outcome {
    let (plan, value) = Plan::from_job(job);
    let deadline_ms = start_ms.saturating_add(u64::from(plan.limits.total_ms));
    let exchange = Exchange {
        socket,
        channel,
        deadline_ms,
        upstream: OnceLock::new(),
        held: Mutex::new(Held {
            stage: Stage::Working,
            value,
            scrubber: None,
            head: None,
            decoder: Some(Decoder::new(plan.kind)),
        }),
        plan,
    };
    thread::scope(|scope| {
        let watcher = socket
            .set_nonblocking(true)
            .and_then(|()| thread::Builder::new().spawn_scoped(scope, || exchange.watch_core()));
        let result = match watcher {
            Ok(_) => exchange.work(resolve),
            Err(_) => Err(Stop::NoReply),
        };
        let outcome = exchange.finish(result);
        // Ends the watcher's read. The core still gets every byte that was written.
        let _ = socket.shutdown(Shutdown::Read);
        outcome
    })
}

/// The job without its secret value.
struct Plan {
    kind: Kind,
    hosts_match: bool,
    host: Vec<u8>,
    port: u16,
    is_recorded_private: bool,
    method: Vec<u8>,
    target: Vec<u8>,
    headers: Vec<u8>,
    injected_name: Vec<u8>,
    injected_prefix: Vec<u8>,
    body: Option<Vec<u8>>,
    limits: Limits,
}

impl Plan {
    fn from_job(job: Job) -> (Self, Option<SecretBuffer>) {
        match job {
            Job::Send(job) => {
                let plan = Self {
                    kind: Kind::Send {
                        head_request: job.method == b"HEAD",
                    },
                    hosts_match: job.recorded_host == job.request_host,
                    host: job.recorded_host,
                    port: job.port,
                    is_recorded_private: job.recorded_private,
                    method: job.method,
                    target: job.path,
                    headers: job.headers,
                    injected_name: job.injected_name,
                    injected_prefix: job.injected_prefix,
                    body: job.body,
                    limits: job.limits,
                };
                (plan, Some(job.secret))
            }
            Job::UpdateCheck(job) => {
                let plan = Self {
                    kind: Kind::UpdateCheck,
                    hosts_match: true,
                    host: job.host,
                    port: job.port,
                    is_recorded_private: false,
                    method: b"GET".to_vec(),
                    target: job.path,
                    headers: Vec::new(),
                    injected_name: Vec::new(),
                    injected_prefix: Vec::new(),
                    body: None,
                    limits: job.limits,
                };
                (plan, None)
            }
        }
    }

    fn injected<'a>(&'a self, value: &'a SecretBuffer) -> Injected<'a> {
        Injected {
            name: &self.injected_name,
            prefix: &self.injected_prefix,
            value: value.bytes(),
        }
    }

    fn request<'a>(&'a self, value: Option<&'a SecretBuffer>) -> Request<'a> {
        Request {
            method: &self.method,
            host: &self.host,
            port: self.port,
            target: &self.target,
            headers: &self.headers,
            injected: value.map(|value| self.injected(value)),
            body: self.body.as_deref(),
        }
    }
}

enum Reply {
    Send(SendReply),
    Update(UpdateReply),
}

/// Why the work ends without a response.
enum Stop {
    /// The core gets this failure.
    Reply(Failure),
    /// The courier itself failed, so the core gets nothing (ADR 0060, reason 8).
    NoReply,
}

impl From<Failure> for Stop {
    fn from(failure: Failure) -> Self {
        Self::Reply(failure)
    }
}

impl From<UpstreamReason> for Stop {
    fn from(reason: UpstreamReason) -> Self {
        Self::Reply(Failure::Upstream(reason))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Working,
    /// Everything is wiped, and the reply is being written.
    Replying,
    Finished,
}

/// What both threads touch. The lock is held for work in memory only, never for a socket call
/// (ADR 0057), so the watcher always gets it soon. The one exception exists only in this
/// experiment: the short line on the test channel that follows a wipe.
struct Held {
    stage: Stage,
    value: Option<SecretBuffer>,
    scrubber: Option<Scrubber>,
    head: Option<SecretBuffer>,
    /// Holds the response, which can echo the value, until the scrub.
    decoder: Option<Decoder>,
}

impl Held {
    fn wipe_head(&mut self, channel: &TestChannel) {
        if let Some(mut head) = self.head.take() {
            head.wipe();
            channel.record(Event::WipedHead);
        }
    }

    fn wipe(&mut self, channel: &TestChannel) {
        if let Some(mut value) = self.value.take() {
            value.wipe();
            channel.record(Event::WipedValue);
        }
        if let Some(mut scrubber) = self.scrubber.take() {
            scrubber.wipe();
            channel.record(Event::WipedPatterns);
        }
        self.wipe_head(channel);
    }
}

struct Exchange<'a> {
    plan: Plan,
    socket: &'a UnixStream,
    channel: &'a TestChannel,
    deadline_ms: u64,
    /// A second handle of the upstream socket, for the watcher.
    upstream: OnceLock<TcpStream>,
    held: Mutex<Held>,
}

impl Exchange<'_> {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for the end of the job connection or the total deadline, then ends the process.
    fn watch_core(&self) {
        let mut byte = [0];
        let reason = match Timed::new(self.socket, self.deadline_ms).read(&mut byte) {
            Err(error) if error.kind() == ErrorKind::TimedOut => ExitReason::Deadline,
            _ => ExitReason::CoreClosed,
        };
        self.close_upstream();
        let mut held = self.held();
        // A core that has the whole reply closes the connection. That is no reason to end early,
        // and a reply to a closed connection fails by itself.
        let is_over = held.stage == Stage::Finished
            || (held.stage == Stage::Replying && reason == ExitReason::CoreClosed);
        if !is_over {
            held.wipe(self.channel);
            self.channel.record(Event::Exit(reason));
            // The lock is still held, so the exchange thread uses nothing after the wipe.
            spike_sys::exit_now();
        }
    }

    fn close_upstream(&self) {
        if let Some(upstream) = self.upstream.get() {
            let _ = upstream.shutdown(Shutdown::Both);
        }
    }

    /// Does everything up to the reply.
    fn work(
        &self,
        resolve: impl Fn(&str, u16) -> io::Result<Vec<SocketAddr>>,
    ) -> Result<Reply, Stop> {
        self.prepare()?;
        let addresses = self.addresses(resolve)?;
        let upstream = self.connect(&addresses)?;
        self.send(&upstream)?;
        self.receive(&upstream)
    }

    /// Checks the job and builds the search patterns, before any name is resolved.
    fn prepare(&self) -> Result<(), Stop> {
        if !self.plan.hosts_match {
            return Err(Failure::HostsDiffer.into());
        }
        let mut held = self.held();
        self.plan.request(held.value.as_ref()).check()?;
        if let Some(value) = &held.value {
            let scrubber = Scrubber::new(&self.plan.injected(value)).map_err(|_| Stop::NoReply)?;
            held.scrubber = Some(scrubber);
        }
        Ok(())
    }

    /// Resolves the name once and returns the addresses that this job may connect to.
    fn addresses(
        &self,
        resolve: impl Fn(&str, u16) -> io::Result<Vec<SocketAddr>>,
    ) -> Result<Vec<SocketAddr>, Stop> {
        let host = str::from_utf8(&self.plan.host).map_err(|_| Failure::ForbiddenRequest)?;
        let host = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(host);
        self.channel.record(Event::Resolve);
        let mut addresses =
            resolve(host, self.plan.port).map_err(|_| UpstreamReason::NameResolution)?;
        if addresses.is_empty() {
            return Err(UpstreamReason::NameResolution.into());
        }
        if !self.plan.is_recorded_private {
            addresses.retain(|address| is_public(address.ip()));
        }
        if addresses.is_empty() {
            return Err(Failure::PrivateAddress.into());
        }
        Ok(addresses)
    }

    /// Connects to the first address that accepts.
    fn connect(&self, addresses: &[SocketAddr]) -> Result<TcpStream, Stop> {
        self.channel.record(Event::Connect);
        for address in addresses {
            let left = self.last_resort_ms().saturating_sub(now_ms());
            if left == 0 {
                return Err(Stop::NoReply);
            }
            if let Ok(upstream) = TcpStream::connect_timeout(address, Duration::from_millis(left)) {
                let second = upstream
                    .set_nonblocking(true)
                    .and_then(|()| upstream.try_clone());
                self.upstream
                    .set(second.map_err(|_| Stop::NoReply)?)
                    .map_err(|_| Stop::NoReply)?;
                return Ok(upstream);
            }
        }
        Err(UpstreamReason::Connect.into())
    }

    /// Sends the whole request.
    fn send(&self, upstream: &TcpStream) -> Result<(), Stop> {
        let head = self.serialise_head()?;
        self.write_upstream(upstream, &head)?;
        drop(head);
        self.write_upstream(upstream, self.plan.body.as_deref().unwrap_or_default())?;
        self.channel.record(Event::Sent);
        Ok(())
    }

    /// Writes the request head into its secret buffer, hands it over and wipes the buffer.
    ///
    /// The returned copy stands for the TLS records that ADR 0057 hands over. Without TLS it is
    /// plain text, so it is wiped when it is dropped.
    fn serialise_head(&self) -> Result<Zeroizing<Vec<u8>>, Stop> {
        let mut held = self.held();
        let request = self.plan.request(held.value.as_ref()).check()?;
        let mut head = SecretBuffer::new(request.head_len()).map_err(|_| Stop::NoReply)?;
        let written = request.write_head(head.bytes_mut());
        let head = held.head.insert(head);
        let handed_over = Zeroizing::new(head.bytes().to_vec());
        held.wipe_head(self.channel);
        written.map_err(|_| Stop::NoReply)?;
        Ok(handed_over)
    }

    fn write_upstream(&self, upstream: &TcpStream, bytes: &[u8]) -> Result<(), Stop> {
        let mut rest = bytes;
        while !rest.is_empty() {
            let written = self
                .timed(upstream)
                .write(rest)
                .map_err(|error| self.upstream_stop(&error))?;
            if written == 0 {
                return Err(UpstreamReason::ClosedEarly.into());
            }
            rest = rest.get(written..).unwrap_or_default();
        }
        Ok(())
    }

    /// Reads the response to its end and turns it into the reply.
    fn receive(&self, upstream: &TcpStream) -> Result<Reply, Stop> {
        // Like the copy of the head: without TLS this holds plain text outside the lock.
        let mut buffer = Zeroizing::new(vec![0; READ_SIZE]);
        loop {
            let read = self
                .timed(upstream)
                .read(&mut buffer)
                .map_err(|error| self.upstream_stop(&error))?;
            let mut held = self.held();
            let decoder = held.decoder.as_mut().ok_or(Stop::NoReply)?;
            let progress = decoder.feed(buffer.get(..read).unwrap_or_default())?;
            if read != 0 && progress == Progress::More {
                continue;
            }
            self.close_upstream();
            let decoder = held.decoder.take().ok_or(Stop::NoReply)?;
            let decoded = decoder.finish(true)?;
            return match self.plan.kind {
                Kind::Send { .. } => {
                    let scrubber = held.scrubber.as_ref().ok_or(Stop::NoReply)?;
                    Ok(Reply::Send(Ok(assemble(decoded, scrubber)?)))
                }
                Kind::UpdateCheck => Ok(Reply::Update(Ok(decoded.body))),
            };
        }
    }

    /// Wipes, then writes the reply.
    fn finish(&self, result: Result<Reply, Stop>) -> Outcome {
        self.close_upstream();
        let mut held = self.held();
        held.wipe(self.channel);
        held.stage = Stage::Replying;
        drop(held);

        let mut core = Timed::new(self.socket, self.last_resort_ms());
        let reply = match (result, self.plan.kind) {
            (Ok(reply), _) => Some(reply),
            (Err(Stop::NoReply), _) => None,
            (Err(Stop::Reply(failure)), Kind::Send { .. }) => Some(Reply::Send(Err(failure))),
            (Err(Stop::Reply(failure)), Kind::UpdateCheck) => Some(Reply::Update(Err(failure))),
        };
        let is_written = match reply {
            Some(Reply::Send(reply)) => write_send_reply(&mut core, &reply).is_ok(),
            Some(Reply::Update(reply)) => write_update_reply(&mut core, &reply).is_ok(),
            None => false,
        };

        self.held().stage = Stage::Finished;
        if is_written {
            self.channel.record(Event::Reply);
            Outcome::ReplyWritten
        } else {
            Outcome::NoReply
        }
    }

    fn last_resort_ms(&self) -> u64 {
        self.deadline_ms.saturating_add(LAST_RESORT_MS)
    }

    /// `upstream` for one read or write. The idle limit starts again with each of them.
    fn timed<'s>(&self, upstream: &'s TcpStream) -> Timed<&'s TcpStream> {
        let idle_ms = now_ms().saturating_add(u64::from(self.plan.limits.idle_ms));
        Timed::new(upstream, idle_ms.min(self.last_resort_ms()))
    }

    fn upstream_stop(&self, error: &io::Error) -> Stop {
        if error.kind() != ErrorKind::TimedOut {
            UpstreamReason::ClosedEarly.into()
        } else if now_ms() < self.last_resort_ms() {
            UpstreamReason::Deadline.into()
        } else {
            Stop::NoReply
        }
    }
}
