//! Makes the first key from the master password, with Argon2id (ADR 0008 and ADR 0045, amendments of
//! 2027-01-01).

use argon2::{Algorithm, Argon2, Block, Params, Version};
use kexat_types::{KEY_LENGTH, MasterPassword};
use zeroize::Zeroize;

use crate::stack::run_and_wipe;

/// The working memory in KiB, which is also the number of its blocks: each block has 1 KiB.
const MEMORY_KIB: u32 = 65_536;
/// How many blocks of working memory the package asks for.
const MEMORY_BLOCKS: usize = 65_536;
/// How many times the memory is filled.
const PASSES: u32 = 3;
/// How many parts of the memory are filled side by side. The package computes them one after the
/// other, with the same result.
const LANES: u32 = 4;

/// The reason why there is no key from a password. It says nothing about the password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordKeyError {
    /// The system gave no working memory.
    NoMemory,
    /// The package refused its input. It does so only for lengths and parameters that this crate never
    /// passes.
    Refused,
}

/// The key that Argon2id makes from the master password (P), in memory that the caller locks and
/// wipes. Its one use is to derive the [`WrappingKey`](crate::WrappingKey).
///
/// Only [`derive_password_key`] makes one. Like [`MasterKey`](kexat_types::MasterKey), it has no
/// `Debug`, no `Clone` and no `PartialEq`. Of these examples, only the first compiles:
///
/// ```
/// # use kexat_crypto::PasswordKey;
/// fn take(key: PasswordKey, bytes: &[u8; 32]) {}
/// ```
///
/// ```compile_fail,E0451
/// # use kexat_crypto::PasswordKey;
/// fn take(key: PasswordKey, bytes: &[u8; 32]) {
///     PasswordKey { bytes };
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_crypto::PasswordKey;
/// fn take(key: PasswordKey, bytes: &[u8; 32]) {
///     format!("{key:?}");
/// }
/// ```
pub struct PasswordKey<'a> {
    pub(crate) bytes: &'a [u8; KEY_LENGTH],
}

/// Runs Argon2id on the master password and the salt of the key file, writes the key into `memory` and
/// lends it. This takes 64 MiB and a noticeable time, on purpose: every guess costs the same.
///
/// The working memory is not locked, so the system can write parts of it to the disk while Argon2id
/// runs (ADR 0045, amendment "Argon2id for the master password", point 6).
///
/// # Errors
///
/// [`PasswordKeyError`] when the system gives no memory or the package refuses. The bytes of `memory`
/// then mean nothing.
pub fn derive_password_key<'a>(
    password: &MasterPassword,
    salt: &[u8; 16],
    memory: &'a mut [u8; KEY_LENGTH],
) -> Result<PasswordKey<'a>, PasswordKeyError> {
    let parameters = Params::new(MEMORY_KIB, PASSES, LANES, Some(KEY_LENGTH))
        .map_err(|_| PasswordKeyError::Refused)?;
    let mut blocks = Vec::new();
    // `vec!` would end the program when there is no memory.
    blocks
        .try_reserve_exact(MEMORY_BLOCKS)
        .map_err(|_| PasswordKeyError::NoMemory)?;
    blocks.resize(MEMORY_BLOCKS, Block::new());
    run_and_wipe(|| {
        let result = Argon2::new(Algorithm::Argon2id, Version::V0x13, parameters)
            .hash_password_into_with_memory(password.expose(), salt, memory, &mut blocks);
        // Before the look at the result, so that an error does not leave the memory as it is. The
        // package wipes its own values only.
        for block in &mut blocks {
            block.zeroize();
        }
        result.ok()
    })
    .ok_or(PasswordKeyError::Refused)?;
    Ok(PasswordKey { bytes: memory })
}
