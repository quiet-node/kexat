//! The courier of this spike around its exchange module: one process, one job (PD-69).

#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(feature = "hostile")]
pub mod hostile;

use std::io;
use std::num::NonZeroU32;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use exchange::run::Outcome;
use jobframe::{DecodeError, Job, read_job, write_ready, write_refusal};
use spike_sys::{Interest, Timed, now_ms, wait_until};
use test_channel::{Event, ExitReason, TestChannel};

/// How long the whole job may take to arrive after the `ready` frame. A choice of this spike: no
/// record sets it.
const JOB_ARRIVAL_MS: u64 = 2_000;

/// Runs the courier as launchd starts it, from the socket to the end of the process.
///
/// `profile` is the sandbox of this build and `exchange` its exchange module, so that a build with
/// another client uses this same order.
#[cfg(target_os = "macos")]
pub fn start(
    profile: &std::ffi::CStr,
    exchange: impl Fn(Job, &UnixStream, u64, &TestChannel) -> Outcome,
) -> ! {
    use std::path::Path;

    use spike_sys::{disable_core_dumps, enter_sandbox, exit_now, peer_uid, take_launch_socket};

    const ACCOUNTS: &str = "/Library/Application Support/KexatSpike/.accounts";
    const TEST_CHANNEL: &str = "/Library/Application Support/KexatSpike/test/courier.log";
    #[cfg(feature = "hostile")]
    const STEPS: &str = "/Library/Application Support/KexatSpike/test/steps";

    // An end before `serve` leaves no `exit` line: the judging script reads that as a broken install.
    let Ok(socket) = take_launch_socket() else {
        exit_now()
    };
    let Ok(channel) = TestChannel::open(Path::new(TEST_CHANNEL)) else {
        exit_now()
    };
    channel.record(Event::Start);
    if disable_core_dumps().is_err() {
        exit_now()
    }
    let Ok(accounts) = accounts::read(Path::new(ACCOUNTS)) else {
        exit_now()
    };
    #[cfg(feature = "hostile")]
    let exchange = {
        let Some(steps) = hostile::Steps::read(Path::new(STEPS)) else {
            exit_now()
        };
        |job, socket: &_, start_ms, channel: &_| steps.run(exchange, job, socket, start_ms, channel)
    };
    let reason = serve(
        &socket,
        accounts.core,
        &channel,
        peer_uid,
        || enter_sandbox(profile),
        exchange,
    );
    channel.record(Event::Exit(reason));
    exit_now()
}

/// Serves the one job of this process on `socket` and returns why the process must now end.
///
/// The order matters. The other end is checked before any byte goes out, the sandbox is entered
/// before any byte comes in, and the `ready` frame tells the core that both are done.
///
/// `peer_uid` asks the kernel about the other end, and `enter_sandbox` cannot be undone. `exchange`
/// gets the job and the clock at its first byte, and wipes the value before it returns. It can also
/// end the process itself.
pub fn serve(
    socket: &UnixStream,
    core_uid: NonZeroU32,
    channel: &TestChannel,
    peer_uid: impl FnOnce(&UnixStream) -> io::Result<u32>,
    enter_sandbox: impl FnOnce() -> io::Result<()>,
    exchange: impl FnOnce(Job, &UnixStream, u64, &TestChannel) -> Outcome,
) -> ExitReason {
    if !peer_uid(socket).is_ok_and(|uid| uid == core_uid.get()) {
        return ExitReason::BadPeer;
    }
    if enter_sandbox().is_err() {
        return ExitReason::Sandbox;
    }
    let deadline_ms = now_ms().saturating_add(JOB_ARRIVAL_MS);
    if socket.set_nonblocking(true).is_err()
        || write_ready(&mut Timed::new(socket, deadline_ms)).is_err()
    {
        return ExitReason::NoJob;
    }
    channel.record(Event::Ready);

    // The total deadline of the job counts from its first byte, so the clock is read before the job.
    if wait_until(socket.as_fd(), Interest::Read, deadline_ms).is_err() {
        return ExitReason::NoJob;
    }
    let start_ms = now_ms();
    let job = match read_job(&mut Timed::new(socket, deadline_ms)) {
        Ok(job) => job,
        Err(error) => return refuse(socket, deadline_ms, channel, &error),
    };
    channel.record(Event::Job);
    match exchange(job, socket, start_ms, channel) {
        Outcome::ReplyWritten => ExitReason::Done,
        Outcome::NoReply => ExitReason::NoReply,
    }
}

/// Answers a job that breaks a frame rule. The decoder has already wiped what it had read.
fn refuse(
    socket: &UnixStream,
    deadline_ms: u64,
    channel: &TestChannel,
    error: &DecodeError,
) -> ExitReason {
    let Some((code, op_id)) = error.refusal() else {
        return ExitReason::NoJob;
    };
    if write_refusal(&mut Timed::new(socket, deadline_ms), code, op_id).is_ok() {
        channel.record(Event::Refused);
    }
    ExitReason::BadFrame
}
