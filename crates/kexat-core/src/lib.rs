//! What `kexatd` does with a vault (IMPLEMENTATION_PLAN 3.6). So far: make and open one,
//! save, change, delete and restore logins and API keys, list them and give out a value. The crate
//! joins the storage with the cryptography, so that no program handles a key.

#![forbid(unsafe_code)]

mod error;
mod password;
mod payload;
mod vault;
mod website;

pub use error::VaultError;
pub use vault::{New, NewSeed, Row, Value, Vault};
