use kexat_crypto::{KeyDerivationError, OpenError, RandomError, SealError};
use kexat_files::{PayloadEncodeError, PayloadError};
use kexat_store::StoreError;
use kexat_sys::SecretBufError;

/// Why the vault did not do what it was asked. No error holds a path or a byte of a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultError {
    /// There is a vault already, or something else that has its name.
    Exists,
    /// There is no vault, or no such record, or the record is deleted, or it has no value.
    NotFound,
    /// A field is too long or, where it has to be there, empty, or a record of its kind has no such
    /// field. Nothing is saved.
    Invalid,
    /// The website is no plain host name. Nothing is saved.
    BadHost,
    /// The record has another version by now than the caller expects. Nothing is saved.
    Conflict,
    /// Something of the vault is missing. The number says which check of the key file failed, else
    /// it is 0.
    DataMissing(u32),
    /// The database or a record is damaged, or the key does not fit.
    Damaged,
    /// Another build made the vault, in a format that this build does not know.
    UnknownFormat,
    /// SQLCipher is not the build that Kexat expects. Final for the process.
    Guard,
    /// SQLCipher did not start. Final for the process.
    NotStarted,
    /// Another account could reach a new folder or file of a setup, because the folder around it
    /// hands down an access list or a mode. No vault was made.
    NotPrivate,
    /// The system gives no random bytes. Nothing is saved.
    Random,
    /// The system refused memory, a read or a write. After a refused save, only a new open shows
    /// what the file holds.
    Storage,
}

impl VaultError {
    /// The state reason and the state detail of a vault that does not open for this error (ADR 0060,
    /// "State detail").
    #[must_use]
    pub const fn reason(self) -> (u16, u32) {
        match self {
            Self::DataMissing(detail) => (4, detail),
            Self::Damaged => (5, 0),
            Self::UnknownFormat => (10, 0),
            Self::Guard => (11, 0),
            Self::NotStarted => (13, 0),
            Self::Exists
            | Self::NotFound
            | Self::Invalid
            | Self::BadHost
            | Self::Conflict
            | Self::NotPrivate
            | Self::Random
            | Self::Storage => (12, 0),
        }
    }
}

impl From<StoreError> for VaultError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Exists => Self::Exists,
            StoreError::NotFound => Self::NotFound,
            StoreError::DataMissing(detail) => Self::DataMissing(detail),
            StoreError::Damaged => Self::Damaged,
            StoreError::UnknownFormat => Self::UnknownFormat,
            StoreError::Conflict => Self::Conflict,
            StoreError::Guard => Self::Guard,
            StoreError::NotStarted => Self::NotStarted,
            StoreError::NotPrivate => Self::NotPrivate,
            StoreError::Storage => Self::Storage,
        }
    }
}

impl From<SecretBufError> for VaultError {
    fn from(_: SecretBufError) -> Self {
        Self::Storage
    }
}

impl From<KeyDerivationError> for VaultError {
    fn from(_: KeyDerivationError) -> Self {
        Self::Storage
    }
}

impl From<RandomError> for VaultError {
    fn from(_: RandomError) -> Self {
        Self::Random
    }
}

impl From<PayloadEncodeError> for VaultError {
    fn from(_: PayloadEncodeError) -> Self {
        Self::Invalid
    }
}

impl From<SealError> for VaultError {
    fn from(error: SealError) -> Self {
        match error {
            SealError::Random => Self::Random,
            SealError::PlaintextCap => Self::Invalid,
            SealError::BufferLength | SealError::Refused => Self::Storage,
        }
    }
}

impl From<OpenError> for VaultError {
    fn from(_: OpenError) -> Self {
        Self::Damaged
    }
}

impl From<PayloadError> for VaultError {
    fn from(_: PayloadError) -> Self {
        Self::Damaged
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_has_the_number_of_adr_0060() {
        for (error, reason) in [
            (VaultError::DataMissing(9), (4, 9)),
            (VaultError::Damaged, (5, 0)),
            (VaultError::UnknownFormat, (10, 0)),
            (VaultError::Guard, (11, 0)),
            (VaultError::Storage, (12, 0)),
            (VaultError::NotStarted, (13, 0)),
        ] {
            assert_eq!(error.reason(), reason, "{error:?}");
        }
    }
}
