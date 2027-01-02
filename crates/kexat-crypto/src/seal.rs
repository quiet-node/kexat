//! Seals and opens one value in the memory of the caller (ADR 0013).

use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, KeyInit, XChaCha20Poly1305};
use kexat_types::{BorrowedSecret, ItemId, VaultId, VersionId};

use crate::keys::{Label, ValueKey};
use crate::random::{RandomError, fill_random};
use crate::stack::run_and_wipe;

/// The longest plaintext of a sealed value (ADR 0013).
pub const MAX_PLAINTEXT_LENGTH: usize = 1_048_576;

/// How many bytes a stored form has more than its plaintext: the format byte, the nonce and the tag.
pub const SEAL_OVERHEAD: usize = 1 + NONCE_LENGTH + TAG_LENGTH;

/// The longest stored form.
const MAX_STORED_LENGTH: usize = MAX_PLAINTEXT_LENGTH + SEAL_OVERHEAD;
/// The length of a nonce of XChaCha20-Poly1305.
pub(crate) const NONCE_LENGTH: usize = 24;
/// The length of a tag of Poly1305.
pub(crate) const TAG_LENGTH: usize = 16;

/// The only format of release 0.1: XChaCha20-Poly1305 with a random nonce.
const FORMAT: u8 = 2;

/// The first byte of a buffer in which a plaintext can stand. No format has this number, so such a
/// buffer never passes for a stored form.
const NOT_SEALED: u8 = 0;

/// The place of a value in its vault: the item and the version it belongs to. A sealed value opens
/// only in its own place, and only with the key of its own vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValuePlace {
    /// The item.
    pub item_id: ItemId,
    /// The version of the item.
    pub version_id: VersionId,
}

/// What the tag covers beside the value: five fields, each of a fixed width, in the order of the
/// record (ADR 0013, amendment of 2026-12-22, and PD-180).
pub(crate) fn join_associated_data(vault_id: VaultId, place: &ValuePlace) -> Vec<u8> {
    [
        Label::Value.bytes(),
        vault_id.as_bytes(),
        place.item_id.as_bytes(),
        place.version_id.as_bytes(),
        &[FORMAT],
    ]
    .concat()
}

/// The reason why no value was sealed. Except after [`SealError::AlreadySealed`], the buffer is then
/// no stored form, and the plaintext can still stand in it: the caller stores none of it and wipes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealError {
    /// The buffer is shorter than [`SEAL_OVERHEAD`].
    BufferLength,
    /// The plaintext is longer than [`MAX_PLAINTEXT_LENGTH`].
    PlaintextCap,
    /// The first byte of the buffer is that of a seal, so the value in it is sealed already. The
    /// buffer is as it was.
    AlreadySealed,
    /// The system gave no random bytes for the nonce.
    Random,
    /// The package refused to seal. It does so only for lengths that this crate never passes.
    Refused,
}

/// The reason why a stored form, or the encrypted master key of a key file, was not opened. The buffer
/// is then as it was. For a key file only [`OpenError::Authentication`] occurs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// The stored form is too short or too long.
    SealLength,
    /// The first byte names no format of release 0.1.
    SealFormat,
    /// The key, the place or a byte of the stored form is not the one of the seal. For a key file: the
    /// key or a byte of the file is not the one of the encryption.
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
    /// Splits a buffer. Every length is checked here and only here, so sealing and opening accept the
    /// same ones.
    pub(crate) fn split(buffer: &'a mut [u8]) -> Result<Self, SealError> {
        if buffer.len() > MAX_STORED_LENGTH {
            return Err(SealError::PlaintextCap);
        }
        let too_short = SealError::BufferLength;
        let (format, rest) = buffer.split_first_mut().ok_or(too_short)?;
        let (nonce, rest) = rest.split_first_chunk_mut().ok_or(too_short)?;
        let (value, tag) = rest.split_last_chunk_mut().ok_or(too_short)?;
        Ok(Self {
            format,
            nonce,
            value,
            tag,
        })
    }
}

/// The part of a buffer where the plaintext has to stand before [`seal_value`] seals it in place.
///
/// The buffer has the length of the plaintext and [`SEAL_OVERHEAD`] bytes more. From then on it is no
/// stored form, also when it was one.
///
/// # Errors
///
/// [`SealError::BufferLength`] and [`SealError::PlaintextCap`] for a buffer of another length than a
/// stored form can have.
pub fn plaintext_part(buffer: &mut [u8]) -> Result<&mut [u8], SealError> {
    let form = StoredForm::split(buffer)?;
    *form.format = NOT_SEALED;
    Ok(form.value)
}

/// Seals the plaintext that stands in the [`plaintext_part`] of the buffer, with a new random nonce.
/// The buffer then holds the stored form (ADR 0013).
///
/// Until then the buffer holds a secret, also after an error, so the caller locks and wipes it.
///
/// A sealed buffer is refused, because a second seal would write over the nonce and the tag without
/// which the value never opens again. To seal a new plaintext in the same buffer, the caller takes the
/// [`plaintext_part`] first, which clears the byte of the earlier seal.
///
/// # Errors
///
/// [`SealError`] when the buffer has a wrong length or is sealed already, or the system gives no
/// random bytes.
pub fn seal_value(key: &ValueKey, place: &ValuePlace, buffer: &mut [u8]) -> Result<(), SealError> {
    seal_with_nonce(key, place, buffer, fill_random)
}

/// Seals with the nonce that `fill_nonce` writes. Only a test passes other bytes than random ones.
pub(crate) fn seal_with_nonce(
    key: &ValueKey,
    place: &ValuePlace,
    buffer: &mut [u8],
    fill_nonce: impl FnOnce(&mut [u8]) -> Result<(), RandomError>,
) -> Result<(), SealError> {
    let form = StoredForm::split(buffer)?;
    // Behind this byte stands a stored form and no plaintext: `plaintext_part` and `open_value` clear
    // it before they lend one.
    if *form.format == FORMAT {
        return Err(SealError::AlreadySealed);
    }
    // Before every other step, so that no error leaves a byte of another number before a plaintext.
    *form.format = NOT_SEALED;
    fill_nonce(form.nonce).map_err(|_| SealError::Random)?;
    let associated_data = join_associated_data(key.vault_id, place);
    run_and_wipe(|| {
        let cipher = XChaCha20Poly1305::new_from_slice(key.bytes).ok()?;
        let tag = cipher
            .encrypt_inout_detached(
                (&*form.nonce).into(),
                &associated_data,
                InOutBuf::from(form.value),
            )
            .ok()?;
        *form.tag = tag.into();
        // Last, so that only a finished seal has the byte.
        *form.format = FORMAT;
        Some(())
    })
    .ok_or(SealError::Refused)
}

/// Opens a stored form in place and lends the plaintext.
///
/// From then on the buffer holds a secret and is no stored form any more: the caller works on a copy
/// of the row in locked memory, wipes it and never stores it.
///
/// The length and the format byte are checked before the key is used. The package compares the tag
/// before it decrypts, so no plaintext appears in a refused buffer.
///
/// # Errors
///
/// [`OpenError`] when the bytes are not a stored form that was sealed with this key for this place.
pub fn open_value<'a>(
    key: &ValueKey,
    place: &ValuePlace,
    stored: &'a mut [u8],
) -> Result<BorrowedSecret<'a>, OpenError> {
    let form = StoredForm::split(stored).map_err(|_| OpenError::SealLength)?;
    if *form.format != FORMAT {
        return Err(OpenError::SealFormat);
    }
    let associated_data = join_associated_data(key.vault_id, place);
    run_and_wipe(|| {
        let cipher = XChaCha20Poly1305::new_from_slice(key.bytes).ok()?;
        cipher
            .decrypt_inout_detached(
                (&*form.nonce).into(),
                &associated_data,
                InOutBuf::from(&mut *form.value),
                (&*form.tag).into(),
            )
            .ok()
    })
    .ok_or(OpenError::Authentication)?;
    *form.format = NOT_SEALED;
    Ok(BorrowedSecret::new(form.value))
}
