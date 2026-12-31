//! One function for each row of the list, named after the row. Where Rust has two ways to write one use, both stand here.
use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, KeyInit, Tag, XChaCha20Poly1305, XNonce};
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

pub(crate) struct Failed;

pub(crate) fn random_bytes(out: &mut [u8; 32]) -> Result<(), Failed> {
    getrandom::fill(out).map_err(|_| Failed)
}

pub(crate) fn key_derivation(key: &[u8; 32], salt: &[u8; 32], info: &[u8], out: &mut [u8; 32]) -> Result<(), Failed> {
    hkdf::Hkdf::<sha2::Sha256>::new(Some(salt), key).expand(info, out).map_err(|_| Failed)
}

pub(crate) fn sha_256(data: &[u8], out: &mut [u8; 32]) {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    hash.update(data);
    sha2::Sha256::new().finalize_into(From::from(&mut *out));
    hash.finalize_into(out.into());
}

pub(crate) fn hmac_sha256(key: &[u8; 32], data: &[u8], out: &mut [u8; 32]) -> Result<(), Failed> {
    use hmac::{Mac, digest::FixedOutput};
    let mut mac = <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(key).map_err(|_| Failed)?;
    mac.update(data);
    let mut other = <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(key).map_err(|_| Failed)?;
    other.update(data);
    other.finalize_into(From::from(&mut *out));
    mac.finalize_into(out.into());
    Ok(())
}

pub(crate) fn comparison(a: &[u8; 32], b: &[u8; 32]) -> bool {
    bool::from(a[..].ct_eq(&b[..])) && a[..].ct_eq(&b[..]).into() && ConstantTimeEq::ct_eq(&a[..], &b[..]).into()
}

pub(crate) fn seal(key: &[u8; 32], nonce: &[u8; 24], data: &[u8], buffer: &mut [u8]) -> Result<[u8; 16], Failed> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| Failed)?;
    let tag = cipher.encrypt_inout_detached(nonce.into(), data, InOutBuf::from(&mut *buffer)).map_err(|_| Failed)?;
    let _: [u8; 16] = From::from(tag);
    let tag: Tag = cipher.encrypt_inout_detached(<&XNonce>::from(nonce), data, buffer.into()).map_err(|_| Failed)?;
    Ok(tag.into())
}

pub(crate) fn open(key: &[u8; 32], nonce: &[u8; 24], data: &[u8], buffer: &mut [u8], tag: &[u8; 16]) -> Result<(), Failed> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| Failed)?;
    cipher.decrypt_inout_detached(<&XNonce>::from(nonce), data, InOutBuf::from(&mut *buffer), <&Tag>::from(tag)).map_err(|_| Failed)?;
    cipher.decrypt_inout_detached(nonce.into(), data, buffer.into(), tag.into()).map_err(|_| Failed)
}

pub(crate) fn wipe_after_a_computation(bytes: &mut [u8]) {
    bytes.zeroize();
    Zeroize::zeroize(bytes);
    zeroize::zeroize_stack::<4096>();
}

pub(crate) fn wipe_of_a_buffer(bytes: &mut [u8]) {
    bytes.zeroize();
}
