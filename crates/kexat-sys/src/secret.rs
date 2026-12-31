/// Stand-in for the error of the secret buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecretBufError;

/// Stand-in for the secret buffer: same calls, no lock and no wipe.
pub struct SecretBuf(Box<[u8]>);

impl SecretBuf {
    /// A buffer of zero bytes.
    ///
    /// # Errors
    /// [`SecretBufError`] for a length of zero.
    pub fn new(len: usize) -> Result<Self, SecretBufError> {
        if len == 0 {
            return Err(SecretBufError);
        }
        Ok(Self(vec![0; len].into()))
    }

    /// Lends the bytes.
    #[must_use]
    pub fn expose(&self) -> &[u8] {
        &self.0
    }

    /// Lends the bytes to write them.
    pub fn expose_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}
