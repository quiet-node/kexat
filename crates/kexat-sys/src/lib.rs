//! The one crate of Kexat that holds `unsafe` code and calls the system through `libc`
//! (AGENTS.md section 7.1, ADR 0044). Each item of `libc` that it calls stands in the list of
//! ADR 0045, amendment of 2026-12-30 on the `libc` calls of the secret buffer.

mod secret;

pub use secret::{SecretBuf, SecretBufError};
