use hkdf::Hkdf;
use kexat_types::{KEY_LENGTH, MasterKey, VaultId};
use sha2::Sha256;

use crate::stack::run_and_wipe;

/// The registered label of the key of the database files (K_db) with the zero byte that ends it
/// (ADR 0016).
pub(crate) const DATABASE_LABEL: &[u8] = b"sqlcipher-key/v1\0";

/// The registered label of the key that seals the values (K_val), and of the seal itself (ADR 0016).
pub(crate) const VALUE_LABEL: &[u8] = b"item-payload/v1\0";

/// The package refused to derive a key. It does so only for a key that is too long, which
/// [`KEY_LENGTH`] is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyDerivationError;

/// The key that seals and opens the values of one vault (K_val), in memory that the caller locks and
/// wipes.
///
/// Only [`derive_value_key`] makes one, so no other key can seal a value by mistake:
///
/// ```compile_fail,E0451
/// # use kexat_crypto::ValueKey;
/// # use kexat_types::VaultId;
/// fn take(vault_id: VaultId, bytes: &[u8; 32]) -> ValueKey<'_> {
///     ValueKey { vault_id, bytes }
/// }
/// ```
///
/// It cannot be printed or copied, as [`MasterKey`].
pub struct ValueKey<'a> {
    pub(crate) vault_id: VaultId,
    pub(crate) bytes: &'a [u8; KEY_LENGTH],
}

/// Derives the key of the database files (K_db) and writes it into `output`.
///
/// # Errors
///
/// [`KeyDerivationError`] when the package refuses. `output` is then not a key.
pub fn derive_database_key(
    master_key: &MasterKey,
    vault_id: VaultId,
    output: &mut [u8; KEY_LENGTH],
) -> Result<(), KeyDerivationError> {
    derive(master_key, vault_id, DATABASE_LABEL, output)
}

/// Derives the key that seals the values (K_val) into `output` and lends it for that use.
///
/// # Errors
///
/// [`KeyDerivationError`] when the package refuses. `output` is then not a key.
pub fn derive_value_key<'a>(
    master_key: &MasterKey,
    vault_id: VaultId,
    output: &'a mut [u8; KEY_LENGTH],
) -> Result<ValueKey<'a>, KeyDerivationError> {
    derive(master_key, vault_id, VALUE_LABEL, output)?;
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
    label: &[u8],
    output: &mut [u8; KEY_LENGTH],
) -> Result<(), KeyDerivationError> {
    run_and_wipe(|| {
        Hkdf::<Sha256>::new(Some(vault_id.as_bytes()), master_key.expose())
            .expand(label, output)
            .ok()
    })
    .ok_or(KeyDerivationError)
}
