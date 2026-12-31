//! One function for each row of the list, named after the row.
use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, KeyInit, XChaCha20Poly1305};
use hmac::Mac;
use hmac::digest::FixedOutput;
use sha2::Digest;
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

pub(crate) struct Failed;

pub(crate) fn random_bytes(out: &mut [u8; 32]) -> Result<(), Failed> {
    getrandom::fill(out).map_err(|_| Failed)
}

pub(crate) fn key_derivation(key: &[u8; 32], salt: &[u8; 32], info: &[u8], out: &mut [u8; 32]) -> Result<(), Failed> {
    hkdf::Hkdf::<sha2::Sha256>::new(Some(salt), key).expand(info, out).map_err(|_| Failed)
}

pub(crate) fn sha256(data: &[u8], out: &mut [u8; 32]) {
    let mut hash = sha2::Sha256::new();
    hash.update(data);
    hash.finalize_into(out.into());
}

pub(crate) fn hmac_sha256(key: &[u8; 32], data: &[u8], out: &mut [u8; 32]) -> Result<(), Failed> {
    let mut mac = <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(key).map_err(|_| Failed)?;
    mac.update(data);
    mac.finalize_into(out.into());
    Ok(())
}

pub(crate) fn comparison(a: &[u8; 32], b: &[u8; 32]) -> bool {
    bool::from(a[..].ct_eq(&b[..])) && a[..].ct_eq(&b[..]).into()
}

pub(crate) fn seal(key: &[u8; 32], nonce: &[u8; 24], data: &[u8], buffer: &mut [u8]) -> Result<[u8; 16], Failed> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| Failed)?;
    let tag = cipher.encrypt_inout_detached(nonce.into(), data, InOutBuf::from(buffer)).map_err(|_| Failed)?;
    Ok(tag.into())
}

pub(crate) fn open(key: &[u8; 32], nonce: &[u8; 24], data: &[u8], buffer: &mut [u8], tag: &[u8; 16]) -> Result<(), Failed> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| Failed)?;
    cipher.decrypt_inout_detached(nonce.into(), data, buffer.into(), tag.into()).map_err(|_| Failed)
}

pub(crate) fn seal_chacha(key: &[u8; 32], nonce: &[u8; 12], data: &[u8], buffer: &mut [u8]) -> Result<[u8; 16], Failed> {
    let cipher = ChaCha20Poly1305::new_from_slice(key).map_err(|_| Failed)?;
    let tag = cipher.encrypt_inout_detached(nonce.into(), data, InOutBuf::from(buffer)).map_err(|_| Failed)?;
    Ok(tag.into())
}

pub(crate) fn wipe(bytes: &mut [u8]) {
    bytes.zeroize();
    zeroize::zeroize_stack::<4096>();
}
