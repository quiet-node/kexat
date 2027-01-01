#![forbid(unsafe_code)]
//! The messages between the programs of Kexat over the local socket: hello and setup (ADR 0060 sections 1 to 3).

pub mod frame;
pub mod message;
pub mod place;
pub mod stream;

#[cfg(test)]
mod tests;

/// The build number of this release, one number for all three programs (ADR 0060 section 2).
pub const BUILD: u32 = 1;
