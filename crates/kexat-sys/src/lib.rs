//! Throwaway proof: the private-file check and the start of SQLCipher beside the secret buffer. Holds made-up values only.

mod clock;
mod core_dump;
mod peer;
mod private_file;
mod secret;
#[cfg(feature = "sqlite")]
mod sqlite;

pub use clock::monotonic_now;
pub use core_dump::forbid_core_dumps;
pub use peer::{own_uid, peer_uid};
pub use private_file::{NotPrivate, PrivateKind, check_private, open_private};
pub use secret::{SecretBuf, SecretBufError};
#[cfg(feature = "sqlite-start-seam")]
pub use sqlite::seam as sqlite_seam;
#[cfg(feature = "sqlite")]
pub use sqlite::start_sqlite;
