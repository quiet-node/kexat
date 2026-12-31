//! What `kexatd` does with a vault (IMPLEMENTATION_PLAN 3.6). So far: make and open one, save a
//! login, list the logins and give out a password. The crate joins the storage with the
//! cryptography, so that no program handles a key.

#![forbid(unsafe_code)]

mod error;
mod vault;

pub use error::VaultError;
pub use vault::{Row, Vault};
