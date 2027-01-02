//! The cryptography of the vault. So far: random bytes, the keys of the database and of the
//! values, the seal of a value, the keys from the master password and the encryption of the master key
//! in the key file, and the comparison of decrypted bytes.
//!
//! The crate calls only what ADR 0045 lists (amendment of 2026-12-27, item 2), and it hands out no
//! type of an outside package. It allocates no memory for a secret, except the working memory of
//! Argon2id, which it wipes: the caller lends the memory for every key and value, and locks and wipes
//! it (AGENTS.md section 7.2).

#![forbid(unsafe_code)]

mod compare;
mod keys;
mod master_key;
mod password;
mod random;
mod seal;
mod stack;
#[cfg(test)]
mod vectors;

pub use compare::equal_bytes;
pub use keys::{
    KeyDerivationError, ValueKey, WrappingKey, derive_database_key, derive_value_key,
    derive_wrapping_key,
};
pub use master_key::{KeyFileHeader, open_master_key, seal_master_key};
pub use password::{PasswordKey, PasswordKeyError, derive_password_key};
pub use random::{RandomError, fill_random};
pub use seal::{
    MAX_PLAINTEXT_LENGTH, OpenError, SEAL_OVERHEAD, SealError, ValuePlace, open_value,
    plaintext_part, seal_value,
};
