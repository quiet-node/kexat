//! Derives the keys of a vault from its master key (ADR 0016).

use hkdf::Hkdf;
use kexat_types::{KEY_LENGTH, MasterKey, VaultId};
use sha2::Sha256;

use crate::stack::run_and_wipe;

/// A registered label (ADR 0016).
#[derive(Clone, Copy)]
pub(crate) enum Label {
    /// The key of the database files (K_db).
    Database,
    /// The key that seals the values (K_val), and the seal itself.
    Value,
}

impl Label {
    /// The label with the zero byte that ends it.
    pub(crate) const fn bytes(self) -> &'static [u8] {
        match self {
            Self::Database => b"sqlcipher-key/v1\0",
            Self::Value => b"item-payload/v1\0",
        }
    }
}

/// The package refused to derive a key. It does so only for a key that is too long, which
/// [`KEY_LENGTH`] is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyDerivationError;

/// The key that seals and opens the values of one vault (K_val), in memory that the caller locks and
/// wipes.
///
/// Only [`derive_value_key`] makes one, so the key of the database cannot stand in for it. Like
/// [`MasterKey`], it has no `Debug`, no `Clone` and no `PartialEq`. Of these examples, only the first
/// compiles:
///
/// ```
/// # use kexat_crypto::ValueKey;
/// # use kexat_types::VaultId;
/// fn take(key: ValueKey, vault_id: VaultId, bytes: &[u8; 32]) {}
/// ```
///
/// ```compile_fail,E0451
/// # use kexat_crypto::ValueKey;
/// # use kexat_types::VaultId;
/// fn take(key: ValueKey, vault_id: VaultId, bytes: &[u8; 32]) {
///     ValueKey { vault_id, bytes };
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_crypto::ValueKey;
/// # use kexat_types::VaultId;
/// fn take(key: ValueKey, vault_id: VaultId, bytes: &[u8; 32]) {
///     format!("{key:?}");
/// }
/// ```
pub struct ValueKey<'a> {
    pub(crate) vault_id: VaultId,
    pub(crate) bytes: &'a [u8; KEY_LENGTH],
}

/// Derives the key of the database files (K_db) and writes it into `output`, memory that the caller
/// locks and wipes.
///
/// # Errors
///
/// [`KeyDerivationError`] when the package refuses. The bytes of `output` then mean nothing.
pub fn derive_database_key(
    master_key: &MasterKey,
    vault_id: VaultId,
    output: &mut [u8; KEY_LENGTH],
) -> Result<(), KeyDerivationError> {
    derive(master_key, vault_id, Label::Database, output)
}

/// Derives the key that seals the values (K_val) into `output` and lends it for that use.
///
/// # Errors
///
/// [`KeyDerivationError`] when the package refuses. The bytes of `output` then mean nothing.
pub fn derive_value_key<'a>(
    master_key: &MasterKey,
    vault_id: VaultId,
    output: &'a mut [u8; KEY_LENGTH],
) -> Result<ValueKey<'a>, KeyDerivationError> {
    derive(master_key, vault_id, Label::Value, output)?;
    Ok(ValueKey {
        vault_id,
        bytes: output,
    })
}

/// HKDF-SHA256: the master key is the input key, the vault id is the salt, and the label is the info
/// (ADR 0016, amendment of 2026-12-22).
fn derive(
    master_key: &MasterKey,
    vault_id: VaultId,
    label: Label,
    output: &mut [u8; KEY_LENGTH],
) -> Result<(), KeyDerivationError> {
    run_and_wipe(|| {
        Hkdf::<Sha256>::new(Some(vault_id.as_bytes()), master_key.expose())
            .expand(label.bytes(), output)
            .ok()
    })
    .ok_or(KeyDerivationError)
}
