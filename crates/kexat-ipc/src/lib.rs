#![forbid(unsafe_code)]
//! The messages between `kexat` and `kexatd` over the local socket (ADR 0060 sections 1 to 3).
//!
//! This crate reads and writes messages and makes no file, folder or connection. The program that uses
//! it has to:
//! - make the run folder with the mode 0700 and refuse one that is a link,
//! - give [`place::socket_path`] the home folder as an absolute path,
//! - call `check_peer` of `kexat-sys` on each side before its first byte,
//! - start [`stream::HELLO_TIME`] when the connection is accepted,
//! - lend [`message::read_request`] three pieces of locked memory for the secrets, and
//!   [`message::read_reveal_reply`] one, which are wiped when they are dropped,
//! - close the connection after an error in a frame or of the stream, after the refusal frame if
//!   there is one.

pub mod frame;
pub mod message;
pub mod place;
pub mod stream;

#[cfg(test)]
mod tests;

/// The build number of this release (ADR 0060 section 3 and its amendment of 2026-12-31, point 3).
pub const BUILD: u32 = 1;
