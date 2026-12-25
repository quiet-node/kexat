//! Refusals in a row leave no open file behind. This test has a file of its own, because it counts
//! the open files of the whole process.

use std::io::{self, Write};
use std::num::NonZeroU32;
use std::os::unix::net::UnixStream;

use jobframe::write_ready;
use spike_core::{NoJob, PeerSource, PeerToken, SessionId, Setting, Slots, hand_off};
use spike_sys::now_ms;

/// A peer that either check refuses: the first one at `uid`, or the token, which never shows the
/// courier.
struct Squatter {
    uid: u32,
}

impl PeerSource for Squatter {
    fn uid(&self, _: &UnixStream) -> io::Result<u32> {
        Ok(self.uid)
    }

    fn token(&self, _: &UnixStream) -> io::Result<PeerToken> {
        Ok(PeerToken { uid: 0, pid: 1 })
    }
}

fn open_files() -> usize {
    std::fs::read_dir("/dev/fd").unwrap().count()
}

#[test]
fn a_thousand_refusals_leave_no_open_file_and_no_slot_in_use() {
    for (uid, reason) in [(501, NoJob::Uid), (0, NoJob::Token)] {
        refuse_a_thousand_times(&Squatter { uid }, reason);
    }
}

fn refuse_a_thousand_times(squatter: &Squatter, reason: NoJob) {
    let slots = Slots::new(Setting::new(3, 1, 1).unwrap());
    let before = open_files();
    for _ in 0..1_000 {
        let _slot = slots.take(SessionId(1)).unwrap();
        let (core, mut peer) = UnixStream::pair().unwrap();
        write_ready(&mut peer).unwrap();
        peer.flush().unwrap();
        let courier = NonZeroU32::new(460).unwrap();
        let handed = hand_off(core, courier, now_ms() + 5_000, squatter, |_| {
            panic!("a job was made for a refused peer")
        });
        assert_eq!(handed.outcome.err(), Some(reason));
    }
    assert_eq!(open_files(), before);
    assert!(slots.take(SessionId(1)).is_ok());
}
