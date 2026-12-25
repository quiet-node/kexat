//! The core's side of a job connection up to the job itself: who is at the other end, and only then
//! the job (SA 3.14, SA 4.3.1).

use std::io::{self, Read};
use std::num::NonZeroU32;
use std::os::unix::net::UnixStream;

use jobframe::{DecodeError, Job, WriteError, read_ready, write_job};
use spike_sys::{Timed, now_ms};

/// The process that used the other end of the connection last, from its audit token.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PeerToken {
    /// Its effective uid.
    pub uid: u32,
    /// Its process id. Recorded only: nothing is decided on it.
    pub pid: i32,
}

/// The two calls that ask the kernel about the other end. They are apart from the order of the
/// checks because `LOCAL_PEERTOKEN` exists on macOS only, and the order is tested on Linux too.
pub trait PeerSource {
    /// `getpeereid`.
    ///
    /// # Errors
    ///
    /// The error of the call.
    fn uid(&self, socket: &UnixStream) -> io::Result<u32>;

    /// `LOCAL_PEERTOKEN`.
    ///
    /// # Errors
    ///
    /// The error of the call.
    fn token(&self, socket: &UnixStream) -> io::Result<PeerToken>;
}

/// The answers of the macOS kernel.
#[cfg(target_os = "macos")]
pub struct Kernel;

#[cfg(target_os = "macos")]
impl PeerSource for Kernel {
    fn uid(&self, socket: &UnixStream) -> io::Result<u32> {
        spike_sys::peer_uid(socket)
    }

    fn token(&self, socket: &UnixStream) -> io::Result<PeerToken> {
        spike_sys::peer_token(socket).map(|token| PeerToken {
            uid: token.euid,
            pid: token.pid,
        })
    }
}

/// What the checks saw, for the record of item (10). `None` where the hand-off ended earlier.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Checks {
    /// The uid from `getpeereid`, right after the connect.
    pub uid: Option<u32>,
    /// The audit token before the `ready` frame. Recorded only: nothing is decided on it.
    pub early_token: Option<PeerToken>,
    /// The clock when the `ready` frame was complete.
    pub ready_ms: Option<u64>,
    /// The audit token, read after the `ready` frame.
    pub token: Option<PeerToken>,
}

/// Why the other end got no job, or not all of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoJob {
    /// The uid is neither the courier's nor 0.
    Uid,
    /// No whole and correct `ready` frame came before the deadline.
    Ready(DecodeError),
    /// The audit token does not show the courier's uid.
    Token,
    /// Something came after the `ready` frame, or the other end closed.
    NotSilent,
    /// The deadline passed after the checks.
    Deadline,
    /// A call on the socket failed, or the job could not be made.
    Call(io::ErrorKind),
    /// The job was not written, or not all of it.
    Write(WriteError),
}

/// The end of one hand-off.
pub struct HandOff {
    /// What the checks saw.
    pub checks: Checks,
    /// The connection to read the reply from, under the same deadline.
    pub outcome: Result<Timed<UnixStream>, NoJob>,
}

/// Checks the other end of `socket`, a connection just made, and sends it one job.
///
/// The order is the one that the report of this spike gives. Uid 0 from `getpeereid` lets the
/// hand-off go on, because it can be launchd's, but only the courier's own uid in the audit token
/// gets a job. Any doubt means no job, and the socket is closed.
///
/// `make_job` gets the time left until `deadline_ms` and runs only after every check has passed, so
/// no copy of the value exists for a peer that is refused.
pub fn hand_off(
    socket: UnixStream,
    courier_uid: NonZeroU32,
    deadline_ms: u64,
    peer: &impl PeerSource,
    make_job: impl FnOnce(u32) -> io::Result<Job>,
) -> HandOff {
    let mut checks = Checks::default();
    let outcome = check(&socket, courier_uid, deadline_ms, peer, &mut checks)
        .and_then(|()| send(socket, deadline_ms, make_job));
    HandOff { checks, outcome }
}

fn check(
    socket: &UnixStream,
    courier_uid: NonZeroU32,
    deadline_ms: u64,
    peer: &impl PeerSource,
    checks: &mut Checks,
) -> Result<(), NoJob> {
    let uid = peer.uid(socket).map_err(call)?;
    checks.uid = Some(uid);
    if uid != 0 && uid != courier_uid.get() {
        return Err(NoJob::Uid);
    }
    checks.early_token = peer.token(socket).ok();

    socket.set_nonblocking(true).map_err(call)?;
    read_ready(&mut Timed::new(socket, deadline_ms)).map_err(NoJob::Ready)?;
    checks.ready_ms = Some(now_ms());

    let token = peer.token(socket).map_err(call)?;
    checks.token = Some(token);
    if token.uid != courier_uid.get() {
        return Err(NoJob::Token);
    }

    // The courier now waits for the job, so the only right answer is that nothing is there to read.
    let mut socket = socket;
    match socket.read(&mut [0]) {
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
        Err(error) => Err(call(error)),
        Ok(_) => Err(NoJob::NotSilent),
    }
}

fn send(
    socket: UnixStream,
    deadline_ms: u64,
    make_job: impl FnOnce(u32) -> io::Result<Job>,
) -> Result<Timed<UnixStream>, NoJob> {
    let left_ms = deadline_ms.saturating_sub(now_ms());
    if left_ms == 0 {
        return Err(NoJob::Deadline);
    }
    let left_ms = u32::try_from(left_ms).map_err(|_| NoJob::Deadline)?;
    let job = make_job(left_ms).map_err(call)?;
    let mut stream = Timed::new(socket, deadline_ms);
    write_job(&mut stream, &job).map_err(NoJob::Write)?;
    Ok(stream)
}

fn call(error: io::Error) -> NoJob {
    NoJob::Call(error.kind())
}
