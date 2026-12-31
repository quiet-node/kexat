//! The calls into the packages under test. No other module of this crate names a package.
//!
//! They are the calls that ADR 0045 (amendment of 2026-12-27) allows product code, so that the
//! vectors reach the same functions.

use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, KeyInit, XChaCha20Poly1305};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

const TAG_SIZE: usize = 16;

pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part);
    }
    hash.finalize().into()
}

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut mac = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key).unwrap();
    mac.update(message);
    mac.finalize().into_bytes().into()
}

/// Returns `None` when the package refuses the size.
pub fn hkdf_sha256(salt: &[u8], input_key: &[u8], info: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut output = vec![0; size];
    let derivation = Hkdf::<Sha256>::new(Some(salt), input_key);
    derivation.expand(info, &mut output).ok()?;
    Some(output)
}

/// Returns the ciphertext and the tag, or `None` when the package takes no key or nonce of this size.
fn seal_with<C: AeadInOut + KeyInit>(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    plaintext: &[u8],
) -> Option<Vec<u8>> {
    let cipher = C::new_from_slice(key).ok()?;
    let mut sealed = plaintext.to_vec();
    let tag = cipher
        .encrypt_inout_detached(
            nonce.try_into().ok()?,
            associated_data,
            InOutBuf::from(&mut sealed[..]),
        )
        .unwrap();
    sealed.extend_from_slice(&tag);
    Some(sealed)
}

pub fn xchacha_seal(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    plaintext: &[u8],
) -> Option<Vec<u8>> {
    seal_with::<XChaCha20Poly1305>(key, nonce, associated_data, plaintext)
}

pub fn chacha_seal(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    plaintext: &[u8],
) -> Option<Vec<u8>> {
    seal_with::<ChaCha20Poly1305>(key, nonce, associated_data, plaintext)
}

/// Returns the plaintext, or `None` when the package refuses the input.
pub fn xchacha_open(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    sealed: &[u8],
) -> Option<Vec<u8>> {
    let (ciphertext, tag) = sealed.split_at_checked(sealed.len().checked_sub(TAG_SIZE)?)?;
    let cipher = XChaCha20Poly1305::new_from_slice(key).ok()?;
    let mut plaintext = ciphertext.to_vec();
    cipher
        .decrypt_inout_detached(
            nonce.try_into().ok()?,
            associated_data,
            InOutBuf::from(&mut plaintext[..]),
            tag.try_into().ok()?,
        )
        .ok()?;
    Some(plaintext)
}
