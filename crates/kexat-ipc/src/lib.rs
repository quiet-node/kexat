//! The messages between `kexat` and `kexatd` of version 0.0.1 (ADR 0060, sections 1 to 3).
//!
//! `kexat` writes with [`write_call`] and reads with [`read_reply`]; `kexatd` reads with
//! [`read_request`] and writes with [`write_answer`] and [`write_refusal`]. These functions work on
//! any [`Read`](std::io::Read) and [`Write`](std::io::Write); [`TimedStream`] gives a socket its
//! deadlines.
//!
//! A password is the last field of its message. The writers send it from the memory of the caller,
//! and the readers stop in front of it, so that the caller reads it straight into locked memory. The
//! crate never holds it.

#![forbid(unsafe_code)]

mod frame;
mod message;
mod place;
mod stream;
#[cfg(test)]
mod tests;
mod text;

pub use frame::{FrameError, write_refusal};
pub use message::{
    Answer, Call, Kind, MOST_ROWS, Refusal, Reply, Request, Row, VaultState, Version, read_reply,
    read_request, write_answer, write_call,
};
pub use place::{FOLDER, RUN_FOLDER, SOCKET, VAULT_FOLDER, lock_folder, private_folder};
pub use stream::{Deadline, FRAME_TIME, HELLO_TIME, TimedStream};
pub use text::{InvalidText, LONGEST_PASSWORD, Text, is_password};

/// The build number. `kexat` and `kexatd` work together only when it is the same in both.
pub const BUILD: u32 = 3;

/// The exit code of `kexatd` when another one holds the lock.
pub const EXIT_RUNNING: u8 = 3;

/// The exit code of `kexatd` when it cannot use the trial folder or make its socket there.
pub const EXIT_FOLDER: u8 = 4;
