use std::ops::RangeInclusive;

use kexat_files::{ApiKeyPayload, LoginPayload, PayloadEncodeError, PayloadError, SeedRecord};
use kexat_sys::SecretBuf;
use kexat_types::{BorrowedSecret, RecordKind};

use crate::{NewSeed, VaultError};

// What a record of 0.0.1 may have, in bytes (ADR 0060, the field tables of 0.0.1).
const NAME: RangeInclusive<usize> = 1..=256;
const USERNAME: RangeInclusive<usize> = 1..=256;
const VALUE: RangeInclusive<usize> = 1..=1024;

/// What one version of a record seals, of either kind.
pub(crate) enum Payload<'a> {
    Login(LoginPayload<'a>),
    ApiKey(ApiKeyPayload<'a>),
}

/// What a new version has different from the one that it is made from.
#[derive(Default)]
pub(crate) struct Change<'a> {
    pub(crate) name: Option<&'a str>,
    pub(crate) username: Option<&'a str>,
    pub(crate) value: Option<&'a SecretBuf>,
    pub(crate) seed: Option<&'a NewSeed<'a>>,
}

impl<'a> Payload<'a> {
    /// Takes apart the opened value of a row that states this kind.
    pub(crate) fn decode(
        kind: RecordKind,
        opened: &BorrowedSecret<'a>,
    ) -> Result<Self, PayloadError> {
        match kind {
            RecordKind::Login => LoginPayload::decode(kind, opened).map(Self::Login),
            RecordKind::ApiKey => ApiKeyPayload::decode(kind, opened).map(Self::ApiKey),
        }
    }

    pub(crate) fn kind(&self) -> RecordKind {
        match self {
            Self::Login(_) => RecordKind::Login,
            Self::ApiKey(_) => RecordKind::ApiKey,
        }
    }

    pub(crate) fn name(&self) -> &'a str {
        match self {
            Self::Login(login) => login.name,
            Self::ApiKey(key) => key.name,
        }
    }

    pub(crate) fn username(&self) -> Option<&'a str> {
        match self {
            Self::Login(login) => login.username,
            Self::ApiKey(_) => None,
        }
    }

    /// The password or the API key.
    pub(crate) fn value(&self) -> Option<&BorrowedSecret<'a>> {
        match self {
            Self::Login(login) => login.password.as_ref(),
            Self::ApiKey(key) => Some(&key.value),
        }
    }

    /// Puts the new parts in place. All others stay, the seed of login codes included.
    ///
    /// # Errors
    ///
    /// [`VaultError::Invalid`] for a username or a seed of an API key and for a seed that
    /// [`SeedRecord::new`] refuses.
    pub(crate) fn change(mut self, change: &Change<'a>) -> Result<Self, VaultError> {
        let value = change.value.map(borrowed);
        match &mut self {
            Self::Login(login) => {
                login.name = change.name.unwrap_or(login.name);
                if let Some(username) = change.username {
                    login.username = stored_username(username);
                }
                if value.is_some() {
                    login.password = value;
                }
                if let Some(seed) = change.seed {
                    let record = SeedRecord::new(
                        seed.algorithm,
                        seed.digits,
                        seed.period,
                        borrowed(seed.seed),
                    )
                    .map_err(|_| VaultError::Invalid)?;
                    login.seed = Some(record);
                }
            }
            Self::ApiKey(key) => {
                if change.username.is_some() || change.seed.is_some() {
                    return Err(VaultError::Invalid);
                }
                key.name = change.name.unwrap_or(key.name);
                if let Some(value) = value {
                    key.value = value;
                }
            }
        }
        Ok(self)
    }

    /// Whether every field has a length that a record of 0.0.1 may have.
    pub(crate) fn is_within_bounds(&self) -> bool {
        NAME.contains(&self.name().len())
            && self
                .username()
                .is_none_or(|username| USERNAME.contains(&username.len()))
            && self
                .value()
                .is_none_or(|value| VALUE.contains(&value.expose().len()))
    }

    /// The number of bytes that [`Payload::encode`] writes.
    pub(crate) fn encoded_length(&self) -> Result<usize, PayloadEncodeError> {
        match self {
            Self::Login(login) => login.encoded_length(),
            Self::ApiKey(key) => key.encoded_length(),
        }
    }

    /// Writes the payload into the buffer of a value, which it fills exactly. A `row` of another kind
    /// is refused.
    pub(crate) fn encode(
        &self,
        row: RecordKind,
        buffer: &mut [u8],
    ) -> Result<(), PayloadEncodeError> {
        match self {
            Self::Login(login) => login.encode(row, buffer),
            Self::ApiKey(key) => key.encode(row, buffer),
        }
    }
}

/// An empty username is saved as none (ADR 0051).
pub(crate) fn stored_username(username: &str) -> Option<&str> {
    Some(username).filter(|username| !username.is_empty())
}

/// Lends the secret of a buffer to a payload.
pub(crate) fn borrowed(secret: &SecretBuf) -> BorrowedSecret<'_> {
    BorrowedSecret::new(secret.expose())
}
