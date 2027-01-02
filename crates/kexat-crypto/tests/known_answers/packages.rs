//! The calls into the packages under test. No other module of this test names a package.
//!
//! HKDF, XChaCha20-Poly1305 and Argon2id go through the functions that product code calls (ADR 0045,
//! amendments of 2026-12-27 and 2027-01-01). SHA-256, HMAC and ChaCha20-Poly1305 are parts of the first
//! two, and only this test calls them by themselves. The example of RFC 9106 has a secret value and
//! associated data, so Argon2id also gets those here, which product code never passes.

use argon2::{Algorithm, Argon2, AssociatedData, Block, ParamsBuilder, Version};
use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, KeyInit, XChaCha20Poly1305};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

// Without this feature `chacha20` takes its portable code on AArch64, and the vectors would say
// nothing about the code that Kexat ships (ADR 0013, amendment of 2026-12-31).
#[cfg(all(target_arch = "aarch64", not(target_feature = "neon")))]
compile_error!("chacha20 is tested with the NEON code that Kexat ships");

// A build flag with this name also makes `chacha20` take its portable code, on every machine.
#[expect(
    unexpected_cfgs,
    reason = "the flag belongs to chacha20, so this crate does not declare it"
)]
const _: () = assert!(
    !cfg!(chacha20_backend = "soft"),
    "chacha20 is tested without the flag chacha20_backend"
);

/// The ciphertext and the tag, apart as the packages and the published files have them.
pub type Sealed = (Vec<u8>, Vec<u8>);

/// The hash of the parts one after the other.
pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part);
    }
    hash.finalize().into()
}

/// The whole tag of 32 bytes, for a key of any size.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut mac = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key).unwrap();
    mac.update(message);
    mac.finalize().into_bytes().into()
}

/// Extracts and expands in one call.
/// Returns `None` when the package refuses the size.
pub fn hkdf_sha256(salt: &[u8], input_key: &[u8], info: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut output = vec![0; size];
    let derivation = Hkdf::<Sha256>::new(Some(salt), input_key);
    derivation.expand(info, &mut output).ok()?;
    Some(output)
}

/// Argon2id in version 0x13, with an output of 32 bytes.
pub fn argon2id(
    password: &[u8],
    salt: &[u8],
    [memory_kib, passes, lanes]: [u32; 3],
    secret: &[u8],
    associated_data: &[u8],
) -> [u8; 32] {
    let parameters = ParamsBuilder::new()
        .m_cost(memory_kib)
        .t_cost(passes)
        .p_cost(lanes)
        .output_len(32)
        .data(AssociatedData::new(associated_data).unwrap())
        .build()
        .unwrap();
    let (mut blocks, mut output) = (vec![Block::new(); parameters.block_count()], [0; 32]);
    Argon2::new_with_secret(secret, Algorithm::Argon2id, Version::V0x13, parameters)
        .unwrap()
        .hash_password_into_with_memory(password, salt, &mut output, &mut blocks)
        .unwrap();
    output
}

/// Seals with either construction.
/// Returns `None` when the package takes no key or nonce of this size.
fn seal_with<C: AeadInOut + KeyInit>(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    plaintext: &[u8],
) -> Option<Sealed> {
    let cipher = C::new_from_slice(key).ok()?;
    let mut ciphertext = plaintext.to_vec();
    let tag = cipher
        .encrypt_inout_detached(
            nonce.try_into().ok()?,
            associated_data,
            InOutBuf::from(&mut ciphertext[..]),
        )
        .unwrap();
    Some((ciphertext, tag.to_vec()))
}

/// XChaCha20-Poly1305, the construction of the value seal: a nonce of 24 bytes.
pub fn xchacha_seal(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    plaintext: &[u8],
) -> Option<Sealed> {
    seal_with::<XChaCha20Poly1305>(key, nonce, associated_data, plaintext)
}

/// ChaCha20-Poly1305 of RFC 8439: a nonce of 12 bytes.
pub fn chacha_seal(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    plaintext: &[u8],
) -> Option<Sealed> {
    seal_with::<ChaCha20Poly1305>(key, nonce, associated_data, plaintext)
}

/// Returns the plaintext, or `None` when the package refuses the input.
fn open_with<C: AeadInOut + KeyInit>(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    ciphertext: &[u8],
    tag: &[u8],
) -> Option<Vec<u8>> {
    let cipher = C::new_from_slice(key).ok()?;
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

/// Opens what `xchacha_seal` makes.
pub fn xchacha_open(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    ciphertext: &[u8],
    tag: &[u8],
) -> Option<Vec<u8>> {
    open_with::<XChaCha20Poly1305>(key, nonce, associated_data, ciphertext, tag)
}

/// Opens what `chacha_seal` makes.
pub fn chacha_open(
    key: &[u8],
    nonce: &[u8],
    associated_data: &[u8],
    ciphertext: &[u8],
    tag: &[u8],
) -> Option<Vec<u8>> {
    open_with::<ChaCha20Poly1305>(key, nonce, associated_data, ciphertext, tag)
}
