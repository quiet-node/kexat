//! The one crate of this experiment that holds `unsafe` code (AGENTS.md section 7.1).
//!
//! Every other crate of SA/S-12 and F2/S-6 forbids it. Each function here wraps one system facility
//! and takes and returns safe types only.

#![deny(missing_docs)]
#![deny(clippy::undocumented_unsafe_blocks)]

mod clock;
mod hostile;
mod launch;
#[cfg(target_os = "macos")]
mod peer;
mod process;
#[cfg(target_os = "macos")]
mod sandbox;
mod secret;
mod wait;

pub use clock::now_ms;
pub use hostile::send_signal;
#[cfg(target_os = "macos")]
pub use hostile::{attach, task_port};
pub use launch::take_launch_socket;
#[cfg(target_os = "macos")]
pub use peer::{PeerToken, peer_token, peer_uid};
pub use process::{disable_core_dumps, exit_now};
#[cfg(target_os = "macos")]
pub use sandbox::enter_sandbox;
pub use secret::SecretBuffer;
pub use wait::{Interest, Timed, wait_until};
