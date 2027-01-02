//! Encrypts and opens the master key of the key file in the memory of the caller (ADR 0008, amendment
//! of 2027-01-01).

use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, KeyInit, XChaCha20Poly1305};
use kexat_types::{KEY_LENGTH, MasterKey};

use crate::keys::{Label, WrappingKey};
use crate::seal::{NONCE_LENGTH, OpenError, SealError, TAG_LENGTH};
use crate::stack::run_and_wipe;

/// The length of the fields of the key file before the encrypted master key.
const HEADER_LENGTH: usize = 65;
/// The length of the encrypted master key with its tag.
const SEALED_LENGTH: usize = KEY_LENGTH + TAG_LENGTH;

/// The first 65 bytes of the key file, as they are there: all fields before the encrypted master key.
/// The tag covers them. They have a type of their own, so that no other bytes are passed in their
/// place by mistake (ADR 0045, amendment of 2027-01-01).
pub struct KeyFileHeader<'a>(pub &'a [u8; HEADER_LENGTH]);

/// What the tag covers beside the master key: the label and the header of the file.
pub(crate) fn join_associated_data(header: &KeyFileHeader<'_>) -> Vec<u8> {
    [Label::KeyFile.bytes(), header.0].concat()
}

/// Encrypts the master key that stands in the first 32 bytes of the buffer. The buffer then holds the
/// last 48 bytes of the key file: the ciphertext and the tag.
///
/// The nonce is a new random one for every key file, and the header holds it too. Until the end, and
/// after an error, the buffer holds the master key, so the caller locks and wipes it.
///
/// # Errors
///
/// [`SealError::Refused`] when the package refuses, which it does only for lengths that this crate
/// never passes.
pub fn seal_master_key(
    key: &WrappingKey,
    nonce: &[u8; NONCE_LENGTH],
    header: &KeyFileHeader<'_>,
    buffer: &mut [u8; SEALED_LENGTH],
) -> Result<(), SealError> {
    let associated_data = join_associated_data(header);
    run_and_wipe(|| {
        let (master_key, tag) = buffer.split_last_chunk_mut::<TAG_LENGTH>()?;
        let cipher = XChaCha20Poly1305::new_from_slice(key.bytes).ok()?;
        let made = cipher
            .encrypt_inout_detached(nonce.into(), &associated_data, InOutBuf::from(master_key))
            .ok()?;
        *tag = made.into();
        Some(())
    })
    .ok_or(SealError::Refused)
}

/// Opens the encrypted master key in place and lends it. From then on the buffer holds a secret: the
/// caller works on a copy in locked memory and wipes it.
///
/// The package compares the tag before it decrypts, so no plaintext appears in a refused buffer.
///
/// # Errors
///
/// [`OpenError::Authentication`] when the password was another one or a byte of the key file has
/// changed. Nobody can tell the two apart (ADR 0008).
pub fn open_master_key<'a>(
    key: &WrappingKey,
    nonce: &[u8; NONCE_LENGTH],
    header: &KeyFileHeader<'_>,
    buffer: &'a mut [u8; SEALED_LENGTH],
) -> Result<MasterKey<'a>, OpenError> {
    let associated_data = join_associated_data(header);
    run_and_wipe(|| {
        let (master_key, tag) = buffer.split_last_chunk_mut::<TAG_LENGTH>()?;
        let cipher = XChaCha20Poly1305::new_from_slice(key.bytes).ok()?;
        cipher
            .decrypt_inout_detached(
                nonce.into(),
                &associated_data,
                InOutBuf::from(master_key),
                (&*tag).into(),
            )
            .ok()
    })
    .ok_or(OpenError::Authentication)?;
    let (master_key, _) = buffer
        .split_first_chunk()
        .ok_or(OpenError::Authentication)?;
    Ok(MasterKey::new(master_key))
}
