//! The test channel: one line per event, for the scripts that judge a run.
//!
//! An event has no place for a value, a header, a path, a host or a length, so no line can hold one.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::fmt::{self, Display, Formatter};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Something that the courier did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// The process started.
    Start,
    /// The `ready` frame was written.
    Ready,
    /// The whole job was read.
    Job,
    /// A refusal frame was written.
    Refused,
    /// The name lookup started.
    Resolve,
    /// The connection started.
    Connect,
    /// The TLS handshake started.
    Tls,
    /// The whole request was written.
    Sent,
    /// The wipe of the secret value is complete.
    WipedValue,
    /// The wipe of the search patterns made from it is complete.
    WipedPatterns,
    /// The wipe of the request head is complete.
    WipedHead,
    /// The whole reply was written.
    Reply,
    /// The process ends now.
    Exit(ExitReason),
    /// A hostile build has done one step of its step file.
    Attempt {
        /// The line of the step.
        step: u32,
        /// The number of the system's error, 0 when the step went through, or -1 for an error
        /// without a number.
        error: i32,
    },
}

/// Why the courier ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExitReason {
    /// A reply was written.
    Done,
    /// The exchange ended without a reply.
    NoReply,
    /// The core closed the connection or sent more bytes.
    CoreClosed,
    /// The total deadline passed.
    Deadline,
    /// The other end is not the core.
    BadPeer,
    /// The job breaks a frame rule.
    BadFrame,
    /// No whole job arrived in time.
    NoJob,
    /// The sandbox could not be entered.
    Sandbox,
}

impl Display for Event {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Attempt { step, error } => return write!(out, "attempt {step} {error}"),
            Self::Start => "start",
            Self::Ready => "ready",
            Self::Job => "job",
            Self::Refused => "refused",
            Self::Resolve => "resolve",
            Self::Connect => "connect",
            Self::Tls => "tls",
            Self::Sent => "sent",
            Self::WipedValue => "wiped value",
            Self::WipedPatterns => "wiped patterns",
            Self::WipedHead => "wiped head",
            Self::Reply => "reply",
            Self::Exit(ExitReason::Done) => "exit done",
            Self::Exit(ExitReason::NoReply) => "exit no-reply",
            Self::Exit(ExitReason::CoreClosed) => "exit core-closed",
            Self::Exit(ExitReason::Deadline) => "exit deadline",
            Self::Exit(ExitReason::BadPeer) => "exit bad-peer",
            Self::Exit(ExitReason::BadFrame) => "exit bad-frame",
            Self::Exit(ExitReason::NoJob) => "exit no-job",
            Self::Exit(ExitReason::Sandbox) => "exit sandbox",
        })
    }
}

/// The open file that events go to. Threads can share it by reference.
pub struct TestChannel {
    file: File,
}

impl TestChannel {
    /// Opens the file at `path`, which must exist, for appending. Call it before the sandbox.
    ///
    /// # Errors
    ///
    /// Returns the system error when the file cannot be opened.
    pub fn open(path: &Path) -> io::Result<Self> {
        Ok(Self {
            file: OpenOptions::new().append(true).open(path)?,
        })
    }

    /// Appends `<clock ms> <pid> <event>` in one write.
    ///
    /// A failed write is not reported, because it must never hold up a wipe. The line is then
    /// missing, and the case fails when it is judged.
    pub fn record(&self, event: Event) {
        let line = format!("{} {} {event}\n", spike_sys::now_ms(), std::process::id(),);
        let _ = (&self.file).write(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, ExitReason, TestChannel};

    #[test]
    fn each_event_is_one_line_with_time_and_process() {
        let path = std::env::temp_dir().join(format!("test-channel-{}", std::process::id()));
        std::fs::write(&path, "").unwrap();
        let channel = TestChannel::open(&path).unwrap();
        let before = spike_sys::now_ms();
        channel.record(Event::WipedValue);
        channel.record(Event::Exit(ExitReason::CoreClosed));
        channel.record(Event::Attempt { step: 3, error: -1 });
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();

        let lines: Vec<Vec<&str>> = text
            .lines()
            .map(|line| line.splitn(3, ' ').collect())
            .collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0][2], "wiped value");
        assert_eq!(lines[1][2], "exit core-closed");
        assert_eq!(lines[2][2], "attempt 3 -1");
        for line in lines {
            assert!(line[0].parse::<u64>().unwrap() >= before);
            assert_eq!(line[1], std::process::id().to_string());
        }
    }

    #[test]
    fn missing_file_is_not_created() {
        let path = std::env::temp_dir().join(format!("no-channel-{}", std::process::id()));
        assert!(TestChannel::open(&path).is_err());
        assert!(!path.exists());
    }
}
