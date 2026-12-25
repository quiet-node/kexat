//! The order of the courier's steps, seen from the core's end of the socket.

use std::cell::Cell;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::num::NonZeroU32;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use courier::serve;
use exchange::run::Outcome;
use jobframe::{
    DecodeError, Job, Limits, RefusalCode, UpdateJob, read_ready, read_update_reply, write_job,
};
use spike_sys::now_ms;
use test_channel::{ExitReason, TestChannel};

const CORE: u32 = 450;

fn job() -> Job {
    Job::UpdateCheck(UpdateJob {
        host: b"update.example".to_vec(),
        port: 443,
        path: b"/version".to_vec(),
        limits: Limits {
            total_ms: 5_000,
            idle_ms: 1_000,
        },
    })
}

fn job_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    write_job(&mut bytes, &job()).unwrap();
    bytes
}

/// What one run of the courier did.
struct Run {
    reason: ExitReason,
    sandboxed: bool,
    /// The clock that the exchange module got, or `None` when it got no job.
    start_ms: Option<u64>,
    events: Vec<String>,
}

/// Serves one connection in this thread while `core` runs at the other end of it.
fn run(
    name: &str,
    uid: io::Result<u32>,
    sandbox: io::Result<()>,
    outcome: Outcome,
    core: impl FnOnce(UnixStream) + Send + 'static,
) -> Run {
    let log = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("serve-{name}.log"));
    File::create(&log).unwrap();
    let channel = TestChannel::open(&log).unwrap();
    let (end, socket) = UnixStream::pair().unwrap();
    let core = thread::spawn(move || core(end));

    let sandboxed = Cell::new(false);
    let start_ms = Cell::new(None);
    let reason = serve(
        &socket,
        NonZeroU32::new(CORE).unwrap(),
        &channel,
        |_| uid,
        || {
            sandboxed.set(true);
            sandbox
        },
        |got, _, start, _| {
            assert!(matches!(got, Job::UpdateCheck(got) if got.host == b"update.example"));
            start_ms.set(Some(start));
            outcome
        },
    );
    drop(socket);
    core.join().unwrap();
    let events = fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(|line| line.splitn(3, ' ').nth(2).unwrap().to_owned())
        .collect();
    Run {
        reason,
        sandboxed: sandboxed.get(),
        start_ms: start_ms.get(),
        events,
    }
}

/// The other end gets no byte.
fn gets_nothing(mut end: UnixStream) {
    let mut got = Vec::new();
    end.read_to_end(&mut got).unwrap();
    assert!(got.is_empty());
}

#[test]
fn a_peer_that_is_not_the_core_gets_nothing() {
    for (name, uid) in [
        ("other", Ok(501)),
        ("root", Ok(0)),
        ("unknown", Err(ErrorKind::NotConnected.into())),
    ] {
        let run = run(name, uid, Ok(()), Outcome::ReplyWritten, gets_nothing);
        assert_eq!(run.reason, ExitReason::BadPeer, "{name}");
        assert!(!run.sandboxed && run.start_ms.is_none() && run.events.is_empty());
    }
}

#[test]
fn no_job_is_asked_for_outside_the_sandbox() {
    let failed = Err(ErrorKind::PermissionDenied.into());
    let run = run(
        "sandbox",
        Ok(CORE),
        failed,
        Outcome::ReplyWritten,
        gets_nothing,
    );
    assert_eq!(run.reason, ExitReason::Sandbox);
    assert!(run.start_ms.is_none() && run.events.is_empty());
}

#[test]
fn the_job_comes_after_the_ready_frame() {
    for (name, outcome, reason) in [
        ("done", Outcome::ReplyWritten, ExitReason::Done),
        ("no-reply", Outcome::NoReply, ExitReason::NoReply),
    ] {
        let run = run(name, Ok(CORE), Ok(()), outcome, |mut end| {
            read_ready(&mut end).unwrap();
            end.write_all(&job_bytes()).unwrap();
            // Nothing follows the ready frame: the reply is the exchange module's.
            gets_nothing(end);
        });
        assert_eq!(run.reason, reason);
        assert!(run.sandboxed && run.start_ms.is_some());
        assert_eq!(run.events, ["ready", "job"]);
    }
}

#[test]
fn the_time_of_the_job_starts_at_its_first_byte() {
    let before_rest = std::sync::Arc::new(std::sync::Mutex::new((0, 0)));
    let times = before_rest.clone();
    let run = run(
        "first-byte",
        Ok(CORE),
        Ok(()),
        Outcome::NoReply,
        move |mut end| {
            read_ready(&mut end).unwrap();
            thread::sleep(Duration::from_millis(50));
            let first = now_ms();
            let bytes = job_bytes();
            end.write_all(&bytes[..1]).unwrap();
            thread::sleep(Duration::from_millis(200));
            *times.lock().unwrap() = (first, now_ms());
            end.write_all(&bytes[1..]).unwrap();
        },
    );
    let (first, rest) = *before_rest.lock().unwrap();
    assert!((first..rest).contains(&run.start_ms.unwrap()));
}

#[test]
fn a_frame_that_breaks_a_rule_is_refused() {
    let run = run("broken", Ok(CORE), Ok(()), Outcome::NoReply, |mut end| {
        read_ready(&mut end).unwrap();
        let mut bytes = job_bytes();
        // The low byte of `proto`.
        bytes[5] = 2;
        end.write_all(&bytes).unwrap();
        assert_eq!(
            read_update_reply(&mut end).err(),
            Some(DecodeError::Refused(RefusalCode::ClientOutdated))
        );
    });
    assert_eq!(run.reason, ExitReason::BadFrame);
    assert!(run.start_ms.is_none());
    assert_eq!(run.events, ["ready", "refused"]);
}

#[test]
fn half_a_job_ends_the_courier() {
    let closed = run("closed", Ok(CORE), Ok(()), Outcome::NoReply, |mut end| {
        read_ready(&mut end).unwrap();
        end.write_all(&job_bytes()[..20]).unwrap();
        end.shutdown(Shutdown::Write).unwrap();
        gets_nothing(end);
    });
    let started = now_ms();
    let silent = run("silent", Ok(CORE), Ok(()), Outcome::NoReply, |mut end| {
        read_ready(&mut end).unwrap();
        end.write_all(&job_bytes()[..20]).unwrap();
        gets_nothing(end);
    });
    let took = now_ms() - started;
    for run in [closed, silent] {
        assert_eq!(run.reason, ExitReason::NoJob);
        assert!(run.start_ms.is_none());
        assert_eq!(run.events, ["ready"]);
    }
    assert!((2_000..5_000).contains(&took), "{took} ms");
}
