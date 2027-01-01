//! The one source of random bytes: the system.

// A build flag with this name makes `getrandom` take another source. These are all the values that
// release 0.4.4 knows: compare them again when the release changes.
#[expect(
    unexpected_cfgs,
    reason = "the flag belongs to getrandom, so this crate does not declare it"
)]
const _: () = assert!(
    !cfg!(any(
        getrandom_backend = "custom",
        getrandom_backend = "efi_rng",
        getrandom_backend = "extern_impl",
        getrandom_backend = "linux_getrandom",
        getrandom_backend = "linux_raw",
        getrandom_backend = "rdrand",
        getrandom_backend = "rndr",
        getrandom_backend = "unsupported",
        getrandom_backend = "windows_legacy",
    )),
    "Kexat is built without the flag getrandom_backend"
);

/// The reason why there are no random bytes. The caller then uses no byte of the buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomError {
    /// The buffer is empty.
    EmptyBuffer,
    /// The system gave no random bytes.
    System,
}

/// Fills the buffer with random bytes of the system, for a new key, identifier or nonce. No other
/// source stands in when the system fails (ADR 0045, amendment of 2026-12-27, item 2).
///
/// # Errors
///
/// [`RandomError`] when the buffer is empty or the system fails.
pub fn fill_random(buffer: &mut [u8]) -> Result<(), RandomError> {
    if buffer.is_empty() {
        return Err(RandomError::EmptyBuffer);
    }
    getrandom::fill(buffer).map_err(|_| RandomError::System)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The system reports success for a buffer of no bytes, which would pass for a drawn key.
    #[test]
    fn an_empty_buffer_is_refused() {
        assert_eq!(fill_random(&mut []), Err(RandomError::EmptyBuffer));
    }
}
