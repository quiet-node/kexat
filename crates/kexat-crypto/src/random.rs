//! The one source of random bytes: the system.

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
