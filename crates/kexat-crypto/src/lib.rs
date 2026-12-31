//! The cryptography of the vault. So far: the three keys that come from the master key.
//!
//! The crate calls only what ADR 0045 lists (amendment of 2026-12-27, item 2), and it hands out no
//! type of an outside package. It allocates no memory for a secret: the caller lends the memory for
//! every key and value, and locks and wipes it (AGENTS.md section 7.2).

#![forbid(unsafe_code)]

mod keys;
mod stack;
#[cfg(test)]
mod vectors;

pub use keys::{KEY_LENGTH, KeyDerivationError, MasterKey, VaultKey, derive_key};
