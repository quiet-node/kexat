//! The stand-in for the vault's core in spike SA/S-12: it holds one generated value, limits the
//! couriers that run at once and hands each of them one job.
//!
//! Spike code only. No product crate may depend on it (ADR 0047).
#![forbid(unsafe_code)]

mod handoff;
mod service;
mod slots;

#[cfg(target_os = "macos")]
pub use handoff::Kernel;
pub use handoff::{Checks, HandOff, NoJob, PeerSource, PeerToken, hand_off};
pub use service::serve;
pub use slots::{Busy, SessionId, Setting, Slot, Slots};
