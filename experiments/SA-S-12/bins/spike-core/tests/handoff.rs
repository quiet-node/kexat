//! Only a peer that passes every check gets a job. Every other one gets 0 bytes, no copy of the
//! value is made for it, and its socket and slot are free again.

use std::cell::{Cell, RefCell};
use std::io::{self, ErrorKind, Read, Write};
use std::num::NonZeroU32;
use std::os::unix::net::UnixStream;

use jobframe::{DecodeError, FrameRule, Job, Limits, SendJob, read_job, write_ready};
use spike_core::{
    Checks, HandOff, NoJob, PeerSource, PeerToken, SessionId, Setting, Slots, hand_off,
};
use spike_sys::{SecretBuffer, now_ms};

const COURIER: u32 = 460;
const OTHER: u32 = 501;
/// Made up for these tests. It guards nothing.
const THROWAWAY: &[u8] = b"throwaway-value";

/// The answers that the kernel gives in one case.
struct Kernel {
    uid: Result<u32, ErrorKind>,
    /// The token's uid at the first call, before the `ready` frame.
    early: Result<u32, ErrorKind>,
    /// The token's uid at every later call.
    token: Result<u32, ErrorKind>,
    asked: Cell<bool>,
}

/// A kernel that shows the same token before and after the `ready` frame.
fn kernel(uid: Result<u32, ErrorKind>, token: Result<u32, ErrorKind>) -> Kernel {
    Kernel {
        uid,
        early: token,
        token,
        asked: Cell::new(false),
    }
}

/// What the genuine courier behind a socket of launchd shows.
fn genuine() -> Kernel {
    kernel(Ok(0), Ok(COURIER))
}

impl PeerSource for Kernel {
    fn uid(&self, _: &UnixStream) -> io::Result<u32> {
        self.uid.map_err(io::Error::from)
    }

    fn token(&self, _: &UnixStream) -> io::Result<PeerToken> {
        let answer = if self.asked.replace(true) {
            self.token
        } else {
            self.early
        };
        answer.map(token_of).map_err(io::Error::from)
    }
}

fn token_of(uid: u32) -> PeerToken {
    PeerToken { uid, pid: 7 }
}

fn job(total_ms: u32) -> io::Result<Job> {
    let mut secret = SecretBuffer::new(THROWAWAY.len())?;
    secret.bytes_mut().copy_from_slice(THROWAWAY);
    Ok(Job::Send(SendJob {
        recorded_host: b"a.test".to_vec(),
        request_host: b"a.test".to_vec(),
        port: 443,
        recorded_private: false,
        method: b"GET".to_vec(),
        path: b"/".to_vec(),
        headers: Vec::new(),
        injected_name: b"Authorization".to_vec(),
        injected_prefix: b"Bearer ".to_vec(),
        secret,
        body: None,
        limits: Limits {
            total_ms,
            idle_ms: 1_000,
        },
    }))
}

fn ready() -> Vec<u8> {
    let mut frame = Vec::new();
    write_ready(&mut frame).unwrap();
    frame
}

fn courier_uid() -> NonZeroU32 {
    NonZeroU32::new(COURIER).unwrap()
}

/// Runs one hand-off that must be refused. The peer has written `sent`, and has closed its end when
/// `closes`. Checks what the peer got and that nothing is still held.
fn refused(kernel: &Kernel, sent: &[u8], closes: bool, wait_ms: u64) -> (NoJob, Checks) {
    let slots = Slots::new(Setting::new(3, 1, 1).unwrap());
    let (core, mut peer) = UnixStream::pair().unwrap();
    peer.write_all(sent).unwrap();
    let kept = (!closes).then_some(peer);

    let made = Cell::new(false);
    let slot = slots.take(SessionId(1)).unwrap();
    let HandOff { checks, outcome } =
        hand_off(core, courier_uid(), now_ms() + wait_ms, kernel, |total| {
            made.set(true);
            job(total)
        });
    let reason = outcome.err().unwrap();
    drop(slot);

    assert!(!made.get(), "a copy of the value was made: {reason:?}");
    if let Some(mut peer) = kept {
        // The read ends only because the core has closed its end.
        let mut got = Vec::new();
        match peer.read_to_end(&mut got) {
            Ok(_) => {}
            // Linux reports bytes that the core left unread this way.
            Err(error) => assert_eq!(error.kind(), ErrorKind::ConnectionReset),
        }
        assert_eq!(got, b"", "{reason:?}");
    }
    assert!(slots.take(SessionId(1)).is_ok());
    (reason, checks)
}

#[test]
fn the_genuine_courier_gets_the_job_whether_the_first_check_shows_root_or_its_own_uid() {
    for uid in [0, COURIER] {
        let (core, mut peer) = UnixStream::pair().unwrap();
        peer.write_all(&ready()).unwrap();
        let kernel = kernel(Ok(uid), Ok(COURIER));
        let start = now_ms();
        let HandOff { checks, outcome } =
            hand_off(core, courier_uid(), start + 5_000, &kernel, job);
        assert!(outcome.is_ok());
        assert_eq!(checks.uid, Some(uid));
        assert!(checks.ready_ms.is_some_and(|ms| ms >= start));
        assert_eq!(checks.token, Some(token_of(COURIER)));

        let Ok(Job::Send(got)) = read_job(&mut peer) else {
            panic!("no job arrived");
        };
        assert!(got.secret.bytes() == THROWAWAY);
        assert!((1..=5_000).contains(&got.limits.total_ms));
    }
}

#[test]
fn another_uid_is_refused_before_its_ready_frame_is_read() {
    let kernel = kernel(Ok(OTHER), Ok(COURIER));
    let (reason, checks) = refused(&kernel, &ready(), false, 5_000);
    assert_eq!(reason, NoJob::Uid);
    assert_eq!(checks.uid, Some(OTHER));
    assert_eq!((checks.early_token, checks.token), (None, None));
    assert_eq!(checks.ready_ms, None);
}

#[test]
fn root_alone_or_another_uid_in_the_token_is_refused() {
    for token in [0, OTHER] {
        for uid in [0, COURIER] {
            let kernel = kernel(Ok(uid), Ok(token));
            assert_eq!(refused(&kernel, &ready(), false, 5_000).0, NoJob::Token);
        }
    }
}

#[test]
fn only_the_token_after_the_ready_frame_decides() {
    let changed = |early, token| Kernel {
        early,
        ..kernel(Ok(0), Ok(token))
    };
    for early in [Ok(0), Err(ErrorKind::NotConnected)] {
        let (core, mut peer) = UnixStream::pair().unwrap();
        peer.write_all(&ready()).unwrap();
        let deadline_ms = now_ms() + 5_000;
        let handed = hand_off(
            core,
            courier_uid(),
            deadline_ms,
            &changed(early, COURIER),
            job,
        );
        assert!(handed.outcome.is_ok());
        assert_eq!(handed.checks.early_token, early.ok().map(token_of));
    }

    let (reason, checks) = refused(&changed(Ok(COURIER), OTHER), &ready(), false, 5_000);
    assert_eq!(reason, NoJob::Token);
    assert_eq!(checks.early_token, Some(token_of(COURIER)));
}

#[test]
fn a_check_that_fails_is_a_refusal() {
    let error = ErrorKind::NotConnected;
    let no_uid = kernel(Err(error), Ok(COURIER));
    let no_token = kernel(Ok(0), Err(error));
    for kernel in [no_uid, no_token] {
        let (reason, _) = refused(&kernel, &ready(), false, 5_000);
        assert_eq!(reason, NoJob::Call(error));
    }
}

#[test]
fn a_missing_or_partial_ready_frame_ends_at_the_deadline() {
    for length in [0, 1, 15] {
        let start = now_ms();
        let (reason, checks) = refused(&genuine(), &ready()[..length], false, 50);
        assert_eq!(
            reason,
            NoJob::Ready(DecodeError::Stream(ErrorKind::TimedOut))
        );
        assert!(now_ms() - start >= 50);
        assert_eq!(checks.early_token, Some(token_of(COURIER)));
        assert_eq!(checks.token, None);
    }
}

#[test]
fn a_wrong_ready_frame_is_refused() {
    let mut other_kind = ready();
    other_kind[7] ^= 0xff;
    let (reason, _) = refused(&genuine(), &other_kind, false, 5_000);
    assert!(matches!(
        reason,
        NoJob::Ready(DecodeError::Broken {
            rule: FrameRule::Kind,
            ..
        })
    ));

    let mut with_payload = ready();
    with_payload[3] = 1;
    with_payload.push(0);
    let (reason, _) = refused(&genuine(), &with_payload, false, 5_000);
    assert!(matches!(reason, NoJob::Ready(DecodeError::Broken { .. })));
}

#[test]
fn more_bytes_after_the_ready_frame_are_refused() {
    let twice = [ready(), ready()].concat();
    let one_more = [ready(), vec![0]].concat();
    for sent in [twice, one_more] {
        assert_eq!(refused(&genuine(), &sent, false, 5_000).0, NoJob::NotSilent);
    }
}

#[test]
fn a_peer_that_closed_is_refused() {
    assert_eq!(
        refused(&genuine(), &ready(), true, 5_000).0,
        NoJob::NotSilent
    );
    assert_eq!(
        refused(&genuine(), b"", true, 5_000).0,
        NoJob::Ready(DecodeError::Stream(ErrorKind::UnexpectedEof))
    );
}

/// A courier that passes the token check and has ended when the core goes on.
struct Dies {
    peer: RefCell<Option<UnixStream>>,
    asked: Cell<bool>,
}

impl PeerSource for Dies {
    fn uid(&self, _: &UnixStream) -> io::Result<u32> {
        Ok(0)
    }

    fn token(&self, _: &UnixStream) -> io::Result<PeerToken> {
        // The first call comes before the `ready` frame.
        if self.asked.replace(true) {
            self.peer.take();
        }
        Ok(token_of(COURIER))
    }
}

#[test]
fn a_courier_that_dies_right_after_the_token_check_gets_no_job() {
    let (core, mut peer) = UnixStream::pair().unwrap();
    peer.write_all(&ready()).unwrap();
    let courier = Dies {
        peer: RefCell::new(Some(peer)),
        asked: Cell::new(false),
    };
    let handed = hand_off(core, courier_uid(), now_ms() + 5_000, &courier, |_| {
        panic!("a copy of the value was made")
    });
    assert_eq!(handed.outcome.err(), Some(NoJob::NotSilent));
    assert_eq!(handed.checks.token, Some(token_of(COURIER)));
}

#[test]
fn a_courier_that_dies_just_before_the_write_ends_the_hand_off() {
    let (core, mut peer) = UnixStream::pair().unwrap();
    peer.write_all(&ready()).unwrap();
    let handed = hand_off(core, courier_uid(), now_ms() + 5_000, &genuine(), |total| {
        drop(peer);
        job(total)
    });
    assert!(matches!(handed.outcome, Err(NoJob::Write(_))));
}

/// The stand-in for launchd is a second descriptor of the courier's end that nobody reads.
#[test]
fn when_another_process_keeps_the_socket_of_a_dead_courier_only_the_deadline_ends_the_wait() {
    let (core, mut peer) = UnixStream::pair().unwrap();
    peer.write_all(&ready()).unwrap();
    let kept = peer.try_clone().unwrap();
    let start = now_ms();
    let handed = hand_off(core, courier_uid(), start + 200, &genuine(), |total| {
        drop(peer);
        job(total)
    });
    let mut core = handed.outcome.ok().unwrap();
    let error = core.read(&mut [0]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::TimedOut);
    assert!(now_ms() - start >= 200);
    drop(kept);
}

#[test]
fn a_job_that_cannot_be_made_or_is_not_valid_sends_nothing() {
    type MakeJob = fn(u32) -> io::Result<Job>;
    let cannot: MakeJob = |_| Err(ErrorKind::OutOfMemory.into());
    let not_valid: MakeJob = |_| job(0);
    for make_job in [cannot, not_valid] {
        let (core, mut peer) = UnixStream::pair().unwrap();
        peer.write_all(&ready()).unwrap();
        let deadline_ms = now_ms() + 5_000;
        let handed = hand_off(core, courier_uid(), deadline_ms, &genuine(), make_job);
        assert!(matches!(
            handed.outcome,
            Err(NoJob::Call(ErrorKind::OutOfMemory) | NoJob::Write(_))
        ));
        let mut got = Vec::new();
        peer.read_to_end(&mut got).unwrap();
        assert_eq!(got, b"");
    }
}
