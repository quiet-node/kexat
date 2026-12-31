/// The reason why there are no random bytes. The caller then uses no byte of the buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomError {
    /// The buffer is empty.
    EmptyBuffer,
    /// The system gave no random bytes.
    System,
}

/// Fills the buffer with random bytes of the system, for a new key, identifier or nonce.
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

    #[test]
    fn two_draws_differ_and_an_empty_buffer_is_refused() {
        let (mut first, mut second) = ([0; 32], [0; 32]);
        fill_random(&mut first).unwrap();
        fill_random(&mut second).unwrap();
        assert_ne!(first, second);
        assert_eq!(fill_random(&mut []), Err(RandomError::EmptyBuffer));
    }
}
