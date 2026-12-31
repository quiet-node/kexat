use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, KeyInit, XChaCha20Poly1305};
use kexat_types::{BorrowedSecret, ItemId, KEY_LENGTH, VaultId, VersionId};

use crate::random::fill_random;
use crate::stack::run_and_wipe;

/// The longest plaintext of a sealed value (ADR 0013).
pub const MAX_PLAINTEXT_LENGTH: usize = 1_048_576;

/// How many bytes a stored form has more than its plaintext: the format byte, the nonce and the tag.
pub const SEAL_OVERHEAD: usize = 1 + NONCE_LENGTH + TAG_LENGTH;

const MAX_STORED_LENGTH: usize = MAX_PLAINTEXT_LENGTH + SEAL_OVERHEAD;
const NONCE_LENGTH: usize = 24;
const TAG_LENGTH: usize = 16;

/// The only format of release 0.1: XChaCha20-Poly1305 with a random nonce.
const FORMAT: u8 = 2;

/// The registered label of the seal with the zero byte that ends it (ADR 0016).
const LABEL: &[u8] = b"item-payload/v1\0";

/// The key that seals the values of a vault (K_val), in memory that the caller locks and wipes.
///
/// It cannot be printed or copied, as [`MasterKey`](kexat_types::MasterKey).
pub struct ValueKey<'a>(&'a [u8; KEY_LENGTH]);

impl<'a> ValueKey<'a> {
    /// Marks the bytes as the key that [`derive_key`](crate::derive_key) made for
    /// [`VaultKey::Value`](crate::VaultKey::Value).
    #[must_use]
    pub const fn new(bytes: &'a [u8; KEY_LENGTH]) -> Self {
        Self(bytes)
    }
}

/// The place of a value: the vault, the item and the version it belongs to. A sealed value opens
/// only in its own place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValuePlace {
    /// The vault.
    pub vault_id: VaultId,
    /// The item.
    pub item_id: ItemId,
    /// The version of the item.
    pub version_id: VersionId,
}

/// What the tag covers beside the value (ADR 0013, amendment of 2026-12-22, and PD-180).
pub(crate) struct AssociatedData(pub(crate) Vec<u8>);

impl AssociatedData {
    pub(crate) fn new(place: &ValuePlace, format: u8) -> Self {
        Self(
            [
                LABEL,
                place.vault_id.as_bytes(),
                place.item_id.as_bytes(),
                place.version_id.as_bytes(),
                &[format],
            ]
            .concat(),
        )
    }
}

/// The reason why no value was sealed. The buffer is then not a stored form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealError {
    /// The buffer is shorter than [`SEAL_OVERHEAD`].
    BufferLength,
    /// The plaintext is longer than [`MAX_PLAINTEXT_LENGTH`].
    PlaintextCap,
    /// The system gave no random bytes for the nonce.
    Random,
    /// The package refused to seal. It does so only for lengths that this crate never passes.
    Refused,
}

/// The reason why a stored form was not opened. The buffer then holds no plaintext.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// The stored form is too short or too long.
    SealLength,
    /// The first byte names no format of release 0.1.
    SealFormat,
    /// The key, the place or a byte of the stored form is not the one of the seal.
    Authentication,
}

/// The parts of a stored form: format byte, nonce, ciphertext of the length of the plaintext, tag.
pub(crate) struct StoredForm<'a> {
    pub(crate) format: &'a mut u8,
    pub(crate) nonce: &'a mut [u8; NONCE_LENGTH],
    pub(crate) value: &'a mut [u8],
    pub(crate) tag: &'a mut [u8; TAG_LENGTH],
}

impl<'a> StoredForm<'a> {
    /// `None` when the bytes are fewer than [`SEAL_OVERHEAD`].
    pub(crate) fn split(stored: &'a mut [u8]) -> Option<Self> {
        let (format, rest) = stored.split_first_mut()?;
        let (nonce, rest) = rest.split_first_chunk_mut()?;
        let (value, tag) = rest.split_last_chunk_mut()?;
        Some(Self {
            format,
            nonce,
            value,
            tag,
        })
    }
}

/// The part of a buffer where the plaintext has to stand before [`seal_value`] seals it in place.
///
/// The buffer has the length of the plaintext and [`SEAL_OVERHEAD`] bytes more.
///
/// # Errors
///
/// [`SealError::BufferLength`] and [`SealError::PlaintextCap`] for a buffer of another length than a
/// stored form can have.
pub fn plaintext_part(buffer: &mut [u8]) -> Result<&mut [u8], SealError> {
    if buffer.len() > MAX_STORED_LENGTH {
        return Err(SealError::PlaintextCap);
    }
    StoredForm::split(buffer)
        .map(|form| form.value)
        .ok_or(SealError::BufferLength)
}

/// Seals the plaintext that stands in the [`plaintext_part`] of the buffer, with a new random nonce.
/// The buffer then holds the stored form (ADR 0013).
///
/// Until then the buffer holds a secret, so the caller locks and wipes it.
///
/// # Errors
///
/// [`SealError`] when the buffer has a wrong length or the system gives no random bytes.
pub fn seal_value(key: &ValueKey, place: &ValuePlace, buffer: &mut [u8]) -> Result<(), SealError> {
    seal_with_nonce(key, place, buffer, |nonce| fill_random(nonce))
}

/// Seals with the nonce that `fill_nonce` writes. Only a test passes other bytes than random ones.
pub(crate) fn seal_with_nonce<E>(
    key: &ValueKey,
    place: &ValuePlace,
    buffer: &mut [u8],
    fill_nonce: impl FnOnce(&mut [u8; NONCE_LENGTH]) -> Result<(), E>,
) -> Result<(), SealError> {
    if buffer.len() > MAX_STORED_LENGTH {
        return Err(SealError::PlaintextCap);
    }
    let form = StoredForm::split(buffer).ok_or(SealError::BufferLength)?;
    fill_nonce(form.nonce).map_err(|_| SealError::Random)?;
    *form.format = FORMAT;
    let associated_data = AssociatedData::new(place, FORMAT);
    run_and_wipe(|| {
        let cipher = XChaCha20Poly1305::new_from_slice(key.0).map_err(|_| SealError::Refused)?;
        let tag = cipher
            .encrypt_inout_detached(
                (&*form.nonce).into(),
                &associated_data.0,
                InOutBuf::from(form.value),
            )
            .map_err(|_| SealError::Refused)?;
        *form.tag = tag.into();
        Ok(())
    })
}

/// Opens a stored form in place and lends the plaintext, which then stands in the buffer.
///
/// The length and the format byte are checked before the key is used. The package compares the tag
/// before it decrypts, so a refused buffer never holds plaintext.
///
/// # Errors
///
/// [`OpenError`] when the bytes are not a stored form that was sealed with this key for this place.
pub fn open_value<'a>(
    key: &ValueKey,
    place: &ValuePlace,
    stored: &'a mut [u8],
) -> Result<BorrowedSecret<'a>, OpenError> {
    if stored.len() > MAX_STORED_LENGTH {
        return Err(OpenError::SealLength);
    }
    let form = StoredForm::split(stored).ok_or(OpenError::SealLength)?;
    if *form.format != FORMAT {
        return Err(OpenError::SealFormat);
    }
    let associated_data = AssociatedData::new(place, *form.format);
    run_and_wipe(|| {
        let cipher =
            XChaCha20Poly1305::new_from_slice(key.0).map_err(|_| OpenError::Authentication)?;
        cipher
            .decrypt_inout_detached(
                (&*form.nonce).into(),
                &associated_data.0,
                InOutBuf::from(&mut *form.value),
                (&*form.tag).into(),
            )
            .map_err(|_| OpenError::Authentication)
    })?;
    Ok(BorrowedSecret::new(form.value))
}
