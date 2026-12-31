//! Throwaway proof: the real private-file check and start of SQLCipher beside a stand-in for the secret buffer, which neither locks nor wipes. Holds made-up values only.

mod private_file;
mod secret;
#[cfg(feature = "sqlite")]
mod sqlite;

pub use private_file::{NotPrivate, PrivateKind, check_private, open_private};
pub use secret::{SecretBuf, SecretBufError};
#[cfg(feature = "sqlite-start-seam")]
pub use sqlite::seam as sqlite_seam;
#[cfg(feature = "sqlite")]
pub use sqlite::start_sqlite;
