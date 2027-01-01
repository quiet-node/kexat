//! The one crate of Kexat that holds `unsafe` code and calls the system through `libc`
//! (AGENTS.md section 7.1, ADR 0044). Each item of `libc` that it calls, and each function of macOS
//! that it declares itself, stands in the list of ADR 0045 (amendment of 2026-12-27, item 2, with
//! the rows that later amendments add). The one call of SQLite is that of ADR 0044, amendment of
//! 2026-12-26.

mod private_file;
mod secret;
#[cfg(feature = "sqlite")]
mod sqlite;

pub use private_file::{NotPrivate, PrivateKind, check_private, open_private};
pub use secret::{SecretBuf, SecretBufError};
#[cfg(feature = "sqlite-start-seam")]
pub use sqlite::kexat_sqlite_test_start as sqlite_seam;
#[cfg(feature = "sqlite")]
pub use sqlite::start_sqlite;
