use std::{
    ops::RangeInclusive,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use kexat_crypto::{
    SEAL_OVERHEAD, ValueKey, ValuePlace, derive_database_key, derive_value_key, fill_random,
    open_value, plaintext_part, seal_value,
};
use kexat_files::LoginPayload;
use kexat_store::{
    CreatedBy, NewRecord, OpenVault, Origin, Store, StoreError, StoredVersion, VaultRow,
};
use kexat_sys::SecretBuf;
use kexat_types::{
    BorrowedSecret, InvalidValue, ItemId, KEY_LENGTH, KeyEpoch, MasterKey, RecordKind, VaultId,
    VersionId,
};

use crate::VaultError;

// What a new login may have, in bytes (ADR 0060, the call tables of 0.0.1).
const NAME: RangeInclusive<usize> = 1..=256;
const USERNAME: RangeInclusive<usize> = 0..=256;
const PASSWORD: RangeInclusive<usize> = 1..=1024;

/// What a list shows of a login. It holds no password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The identifier.
    pub id: ItemId,
    /// The name.
    pub name: String,
    /// The username, empty when the login has none.
    pub username: String,
}

/// An open vault. One thread owns it (ADR 0055, item 5).
///
/// It holds the master key and derives the key of the values anew for each call, so that this key is
/// in memory only while it is used.
pub struct Vault {
    store: Store,
    vault_id: VaultId,
    key_epoch: KeyEpoch,
    master_key: SecretBuf,
}

impl Vault {
    /// Makes a new vault with a new random master key in `folder`, an absolute path, and opens it.
    /// The caller holds a lock on `folder`. A call that is cut off leaves no vault, and the next one
    /// removes what it left.
    ///
    /// # Errors
    ///
    /// [`VaultError::Exists`] when `folder` has an entry `data`, whatever it is.
    /// [`VaultError::Random`], or an error of the storage.
    pub fn create(folder: &Path) -> Result<Self, VaultError> {
        let vault = VaultRow {
            vault_id: random_id(VaultId::from_bytes)?,
            key_epoch: KeyEpoch::FIRST,
        };
        let mut master_key = SecretBuf::new(KEY_LENGTH)?;
        fill_random(master_key.expose_mut())?;
        Self::from_opened(kexat_store::create(
            folder,
            vault,
            &master_key,
            database_key,
        )?)
    }

    /// Opens the vault in `folder`, an absolute path.
    ///
    /// # Errors
    ///
    /// [`VaultError::NotFound`] when `folder` has no entry `data`, else an error whose
    /// [`VaultError::reason`] says why the vault does not open.
    pub fn open(folder: &Path) -> Result<Self, VaultError> {
        Self::from_opened(kexat_store::open(folder, database_key)?)
    }

    fn from_opened(opened: OpenVault) -> Result<Self, VaultError> {
        let VaultRow {
            vault_id,
            key_epoch,
        } = opened.store.vault()?;
        Ok(Self {
            store: opened.store,
            vault_id,
            key_epoch,
            master_key: opened.master_key,
        })
    }

    /// Saves a new login. `Ok` means that it is on the disk.
    ///
    /// # Errors
    ///
    /// [`VaultError::Length`] when a field has a length that a login cannot have,
    /// [`VaultError::Random`], or an error of the storage.
    pub fn add_login(
        &mut self,
        name: &str,
        username: &str,
        password: &SecretBuf,
    ) -> Result<ItemId, VaultError> {
        let password = password.expose();
        if !NAME.contains(&name.len())
            || !USERNAME.contains(&username.len())
            || !PASSWORD.contains(&password.len())
        {
            return Err(VaultError::Length);
        }
        let payload = LoginPayload {
            name,
            password: Some(BorrowedSecret::new(password)),
            // An empty username is saved as none (ADR 0051).
            username: Some(username).filter(|username| !username.is_empty()),
            seed: None,
        };
        let place = ValuePlace {
            item_id: random_id(ItemId::from_bytes)?,
            version_id: random_id(VersionId::from_bytes)?,
        };
        let sealed = self.seal_login(&payload, &place)?;
        self.store.add(&NewRecord {
            item_id: place.item_id,
            version_id: place.version_id,
            kind: RecordKind::Login,
            name,
            // 0.0.1 has no root step, so every save is an ordinary one (ADR 0051).
            created_by: CreatedBy::Agent,
            place_host: None,
            created_at: now(),
            origin: Origin::AgentTyped,
            key_epoch: self.key_epoch,
            sealed: sealed.expose(),
        })?;
        Ok(place.item_id)
    }

    /// Up to `limit` logins, in the order of their identifiers from the first one after `after`, and
    /// whether more follow.
    ///
    /// # Errors
    ///
    /// [`VaultError::Damaged`] when one of them does not open, or an error of the storage.
    pub fn list(&self, after: Option<ItemId>, limit: u32) -> Result<(Vec<Row>, bool), VaultError> {
        let (versions, more) = self.store.list(after, limit, false)?;
        let rows = versions
            .iter()
            .map(|version| {
                self.with_login(version, |login| {
                    Ok(Row {
                        id: version.item_id,
                        name: login.name.to_owned(),
                        username: login.username.unwrap_or_default().to_owned(),
                    })
                })
            })
            .collect::<Result<_, _>>()?;
        Ok((rows, more))
    }

    /// The password of a login.
    ///
    /// # Errors
    ///
    /// [`VaultError::NotFound`] when there is no such login or it has no password,
    /// [`VaultError::Damaged`] when it does not open, or an error of the storage.
    pub fn password(&self, id: ItemId) -> Result<SecretBuf, VaultError> {
        let version = self.store.current(id)?.ok_or(VaultError::NotFound)?;
        self.with_login(&version, |login| {
            let password = login.password.as_ref().ok_or(VaultError::NotFound)?;
            let mut copy = SecretBuf::new(password.expose().len())?;
            copy.expose_mut().copy_from_slice(password.expose());
            Ok(copy)
        })
    }

    /// Closes the database and wipes the master key.
    ///
    /// # Errors
    ///
    /// [`VaultError::Storage`] when the system refuses the last write.
    pub fn close(self) -> Result<(), VaultError> {
        Ok(self.store.close()?)
    }

    /// The stored form of a login for its place.
    fn seal_login(
        &self,
        login: &LoginPayload<'_>,
        place: &ValuePlace,
    ) -> Result<SecretBuf, VaultError> {
        let length = login.encoded_length()?.saturating_add(SEAL_OVERHEAD);
        let mut buffer = SecretBuf::new(length)?;
        login.encode(plaintext_part(buffer.expose_mut())?)?;
        let mut key = SecretBuf::new(KEY_LENGTH)?;
        seal_value(&self.value_key(&mut key)?, place, buffer.expose_mut())?;
        Ok(buffer)
    }

    /// Opens a login in memory of its own, lends it to `take` and wipes it.
    fn with_login<T>(
        &self,
        version: &StoredVersion,
        take: impl FnOnce(&LoginPayload<'_>) -> Result<T, VaultError>,
    ) -> Result<T, VaultError> {
        let place = ValuePlace {
            item_id: version.item_id,
            version_id: version.version_id,
        };
        let mut buffer = SecretBuf::new(version.sealed.len())?;
        buffer.expose_mut().copy_from_slice(&version.sealed);
        let mut key = SecretBuf::new(KEY_LENGTH)?;
        let payload = open_value(&self.value_key(&mut key)?, &place, buffer.expose_mut())?;
        take(&LoginPayload::decode(version.kind, &payload)?)
    }

    /// Derives the key of the values into `output`, which has [`KEY_LENGTH`] bytes.
    fn value_key<'a>(&self, output: &'a mut SecretBuf) -> Result<ValueKey<'a>, VaultError> {
        Ok(derive_value_key(
            &master_key(&self.master_key)?,
            self.vault_id,
            key_bytes(output)?,
        )?)
    }
}

/// Derives the key of the database, for [`kexat_store::create`] and [`kexat_store::open`].
fn database_key(master: &SecretBuf, vault_id: VaultId) -> Result<SecretBuf, StoreError> {
    let mut key = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
    derive_database_key(&master_key(master)?, vault_id, key_bytes(&mut key)?)
        .map_err(|_| StoreError::Storage)?;
    Ok(key)
}

/// Marks the bytes of a buffer as the master key.
fn master_key(buffer: &SecretBuf) -> Result<MasterKey<'_>, StoreError> {
    let bytes = buffer.expose().try_into();
    bytes.map(MasterKey::new).map_err(|_| StoreError::Storage)
}

/// Lends a buffer as the place for a derived key.
fn key_bytes(buffer: &mut SecretBuf) -> Result<&mut [u8; KEY_LENGTH], StoreError> {
    let bytes = buffer.expose_mut().try_into();
    bytes.map_err(|_| StoreError::Storage)
}

/// Draws a new identifier. The type refuses 16 zero bytes, which only a broken random source gives.
fn random_id<T>(
    from_bytes: impl FnOnce([u8; 16]) -> Result<T, InvalidValue>,
) -> Result<T, VaultError> {
    let mut bytes = [0; 16];
    fill_random(&mut bytes)?;
    from_bytes(bytes).map_err(|_| VaultError::Random)
}

/// The time of a save, in seconds since 1970. Nothing is decided by it, so a clock that is set
/// before 1970 gives 0 and no error.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

#[cfg(test)]
mod tests;
