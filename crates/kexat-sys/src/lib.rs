//! The one crate of Kexat that holds `unsafe` code and calls the system through `libc`
//! (AGENTS.md section 7.1, ADR 0044). Each item of `libc` that it calls, and each function of macOS
//! that it declares itself, stands in the list of ADR 0045 (amendment of 2026-12-27, item 2, with
//! the rows that later amendments add). The two functions of SQLite that it calls are those of ADR
//! 0044, amendment of 2026-12-26; the second is for one test program only.

mod clock;
mod core_dump;
mod hidden_input;
#[cfg(feature = "sqlite-test-allocator")]
pub mod kexat_sqlite_test_allocator;
mod peer;
mod private_file;
mod secret;
#[cfg(feature = "sqlite")]
mod sqlite;

pub use clock::monotonic_now;
pub use core_dump::forbid_core_dumps;
pub use hidden_input::{HiddenError, LONGEST_HIDDEN, read_hidden};
pub use peer::{PeerRefused, check_peer};
pub use private_file::{NotPrivate, PrivateKind, belongs_to_me, check_private, open_private};
pub use secret::{SecretBuf, SecretBufError, probe};
#[cfg(feature = "sqlite-start-seam")]
pub use sqlite::kexat_sqlite_test_start as sqlite_seam;
#[cfg(feature = "sqlite")]
pub use sqlite::start_sqlite;
