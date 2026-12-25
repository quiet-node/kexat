//! Frames of the courier socket: ADR 0060 sections 1 and 4, and the `ready` frame of this experiment.
//!
//! This crate checks the frame rules only. The rules on the meaning of a value belong to the
//! exchange module: equal hosts, header lines, the path grammar and the injected header rule.
//!
//! The functions read from and write to any stream. Give them a stream with a deadline, for example
//! [`spike_sys::Timed`]: they set no time limit of their own.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod job;
mod reply;
mod wire;

pub use job::{Job, Limits, SendJob, UpdateJob, read_job, read_ready, write_job, write_ready};
pub use reply::{
    Failure, Response, SendReply, UpdateReply, UpstreamReason, read_send_reply, read_update_reply,
    write_send_reply, write_update_reply,
};
pub use wire::{DecodeError, FrameRule, RefusalCode, WriteError, write_refusal};
