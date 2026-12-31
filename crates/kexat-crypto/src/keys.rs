use hkdf::Hkdf;
use kexat_types::VaultId;
use sha2::Sha256;

use crate::stack::run_and_wipe;

/// The length of the master key and of every key that comes from it.
pub const KEY_LENGTH: usize = 32;

/// The master key of a vault (MK), in memory that the caller locks and wipes.
///
/// It cannot be printed or copied:
///
/// ```
/// # use kexat_crypto::MasterKey;
/// fn open(_: MasterKey) {}
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_crypto::MasterKey;
/// fn open(key: MasterKey) {
///     format!("{key:?}");
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_crypto::MasterKey;
/// fn copy<T: Clone>(_: T) {}
/// fn open(key: MasterKey) {
///     copy(key);
/// }
/// ```
pub struct MasterKey<'a>(&'a [u8; KEY_LENGTH]);

impl<'a> MasterKey<'a> {
    /// Marks the bytes as the master key.
    #[must_use]
    pub const fn new(bytes: &'a [u8; KEY_LENGTH]) -> Self {
        Self(bytes)
    }
}

/// A key that comes from the master key. Each has one use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultKey {
    /// The key of the database files (K_db).
    Database,
    /// The key that seals the values (K_val).
    Value,
    /// The key of the anchor MAC (K_anchor).
    Anchor,
}

impl VaultKey {
    /// The registered label of the key with the zero byte that ends it (ADR 0016).
    pub(crate) const fn label(self) -> &'static [u8] {
        match self {
            Self::Database => b"sqlcipher-key/v1\0",
            Self::Value => b"item-payload/v1\0",
            Self::Anchor => b"anchor-mac/v1\0",
        }
    }
}

/// The package refused to derive a key. It does so only for a key that is too long, which
/// [`KEY_LENGTH`] is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyDerivationError;

/// Derives one key of a vault with HKDF-SHA256 and writes it into `output`: the master key is the
/// input key, the vault id is the salt, and the label of the key is the info (ADR 0016, amendment of
/// 2026-12-22).
///
/// # Errors
///
/// [`KeyDerivationError`] when the package refuses. `output` then holds no key.
pub fn derive_key(
    master_key: &MasterKey,
    vault_id: VaultId,
    key: VaultKey,
    output: &mut [u8; KEY_LENGTH],
) -> Result<(), KeyDerivationError> {
    run_and_wipe(|| {
        Hkdf::<Sha256>::new(Some(vault_id.as_bytes()), master_key.0)
            .expand(key.label(), output)
            .map_err(|_| KeyDerivationError)
    })
}
