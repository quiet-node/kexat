//! The one crate of Kexat that holds `unsafe` code and calls the system through `libc`
//! (AGENTS.md section 7.1, ADR 0044). Each item of `libc` that it calls stands in the list of
//! ADR 0045 (amendment of 2026-12-27, item 2, with the rows that later amendments add).

mod clock;
mod peer;
mod secret;

pub use clock::monotonic_now;
pub use peer::{PeerRefused, check_peer};
pub use secret::{SecretBuf, SecretBufError};
