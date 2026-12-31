use kexat_crypto::fill_random;
use kexat_sys::SecretBuf;

use crate::VaultError;

const ALPHABET: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const LENGTH: usize = 20;
/// How many bytes are tried for one character. A working random source never comes near it.
const TRIES: usize = 64;

/// Draws a password of 20 letters and digits (PRD FR-59; ADR 0052, amendment of 2026-12-27).
///
/// # Errors
///
/// [`VaultError::Random`] when the random source fails or is broken, [`VaultError::Storage`] when
/// there is no memory for the password.
pub(crate) fn generate() -> Result<SecretBuf, VaultError> {
    draw(|byte| Ok(fill_random(byte)?))
}

/// Draws a password with the bytes that `fill` writes. Only a test passes something else than the
/// random source.
fn draw(
    mut fill: impl FnMut(&mut [u8]) -> Result<(), VaultError>,
) -> Result<SecretBuf, VaultError> {
    let mut password = SecretBuf::new(LENGTH)?;
    // The byte that a character is made from tells the character, so it is kept as one.
    let mut byte = SecretBuf::new(1)?;
    for place in password.expose_mut() {
        character(place, byte.expose_mut(), &mut fill)?;
    }
    Ok(password)
}

/// Draws one character straight into its place. A byte from 248 on is refused, because 248 is the largest multiple of 62 in a
/// byte: with the rest, the first characters would be more likely than the others.
fn character(
    place: &mut u8,
    byte: &mut [u8],
    fill: &mut impl FnMut(&mut [u8]) -> Result<(), VaultError>,
) -> Result<(), VaultError> {
    for _ in 0..TRIES {
        fill(byte)?;
        if let [drawn @ 0..248] = *byte {
            *place = *ALPHABET
                .get(usize::from(drawn % 62))
                .ok_or(VaultError::Random)?;
            return Ok(());
        }
    }
    Err(VaultError::Random)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws with these bytes, and with zeros when they are used up.
    fn drawn(bytes: &[u8]) -> Result<Vec<u8>, VaultError> {
        let mut bytes = bytes.iter();
        let password = draw(|byte| {
            byte.fill(*bytes.next().unwrap_or(&0));
            Ok(())
        })?;
        Ok(password.expose().to_vec())
    }

    #[test]
    fn every_character_belongs_to_four_bytes_and_the_last_eight_bytes_to_none() {
        let mut count = [0; 256];
        for byte in 0..=247 {
            let password = drawn(&[byte; LENGTH]).unwrap();
            assert_eq!(password, [ALPHABET[usize::from(byte) % 62]; LENGTH]);
            count[usize::from(password[0])] += 1;
        }
        assert_eq!(count.iter().filter(|count| **count == 4).count(), 62);
        for byte in 248..=255 {
            assert_eq!(drawn(&[byte, 1]).unwrap()[..2], *b"BA");
        }
    }

    #[test]
    fn a_broken_random_source_gives_no_password() {
        assert_eq!(drawn(&[255; TRIES]), Err(VaultError::Random));
        assert!(drawn(&[255; TRIES - 1]).is_ok());
        let mut calls = 0;
        let failing = |_: &mut [u8]| {
            calls += 1;
            if calls < 5 {
                Ok(())
            } else {
                Err(VaultError::Random)
            }
        };
        assert_eq!(draw(failing).err(), Some(VaultError::Random));
    }

    #[test]
    fn two_passwords_differ() {
        let [first, second] = [generate().unwrap(), generate().unwrap()];
        assert_eq!(first.expose().len(), 20);
        assert!(first.expose().iter().all(u8::is_ascii_alphanumeric));
        assert!(first.expose() != second.expose());
    }
}
