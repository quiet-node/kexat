use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use kexat_crypto::{
    SEAL_OVERHEAD, ValueKey, ValuePlace, derive_database_key, derive_value_key, fill_random,
    open_value, plaintext_part, seal_value,
};
use kexat_files::{ApiKeyPayload, LoginPayload};
use kexat_store::{
    CreatedBy, NewRecord, NextVersion, OpenVault, Origin, Place, Store, StoreError, StoredVersion,
    VaultRow,
};
use kexat_sys::SecretBuf;
use kexat_types::{
    InvalidValue, ItemId, KEY_LENGTH, KeyEpoch, MasterKey, RecordKind, TotpAlgorithm, VaultId,
    VersionId, VersionNumber,
};

use crate::{
    VaultError,
    password::generate,
    payload::{Change, Payload, borrowed, stored_username},
    website::is_host_name,
};

/// A record to save.
pub enum New<'a> {
    /// A login of a website or of something else.
    Login {
        /// The name, 1 to 256 bytes.
        name: &'a str,
        /// The username, up to 256 bytes, empty for none.
        username: &'a str,
        /// The plain host name of the website, up to 253 bytes, empty for none.
        website: &'a str,
        /// The password.
        password: Value<'a>,
    },
    /// An API key.
    ApiKey {
        /// The name, 1 to 256 bytes.
        name: &'a str,
        /// The key, 1 to 1,024 bytes.
        value: &'a SecretBuf,
    },
}

/// Where a new password comes from.
pub enum Value<'a> {
    /// The caller has it, 1 to 1,024 bytes.
    Given(&'a SecretBuf),
    /// The vault draws 20 letters and digits.
    Generated,
}

/// The seed of the login codes of a login, as the website gives it.
pub struct NewSeed<'a> {
    /// The hash function.
    pub algorithm: TotpAlgorithm,
    /// The number of digits of a code: 6, 7 or 8.
    pub digits: u8,
    /// The seconds for which a code is valid: 30 or 60.
    pub period: u64,
    /// The seed, 10 to 64 bytes.
    pub seed: &'a SecretBuf,
}

/// What a list shows of a record. It holds no password and no key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The identifier.
    pub id: ItemId,
    /// Whether it is a login or an API key.
    pub kind: RecordKind,
    /// The name.
    pub name: String,
    /// The username, empty when the record has none.
    pub username: String,
    /// The host name of the website, empty when the record has none.
    pub website: String,
    /// The number of the current version.
    pub version: VersionNumber,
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
    /// After `store`, because the fields are dropped in this order (see [`OpenVault::place`]).
    place: Place,
}

impl Vault {
    /// Makes a new vault with a new random master key in `folder`, an absolute path, and opens it.
    /// The caller holds a lock on `folder` for as long as the vault is open. A call that fails or is cut
    /// off leaves no vault or a whole one, and the next one removes what is left of none.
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

    /// Opens the vault in `folder`, an absolute path. The caller holds the same lock as for
    /// [`Vault::create`]: a change reads a record and then writes it, so only one process has the vault
    /// open.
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
            place: opened.place,
        })
    }

    /// Whether the vault on the disk is still the one that is open here: `data`, `CURRENT`, the
    /// folder of the generation, the key file, the database and its write-ahead log are at their paths
    /// and are the entries that this open, or the open at the end of [`Vault::create`], found there. A
    /// save goes into the open files, also when somebody has deleted or replaced them, so a caller
    /// asks after each save and before it says that the value is saved. After `false`, drop this vault
    /// before a new open.
    ///
    /// What it does not show:
    /// - a change after the look, however short the time is until the answer;
    /// - entries that were swapped and were back at their paths before the look;
    /// - an entry whose content somebody has changed in place.
    ///
    /// The database is looked up before SQLite opens the same path, and the log after that. When
    /// somebody swaps the database in between and leaves it so, the answer is `false`.
    #[must_use]
    pub fn is_in_place(&self) -> bool {
        self.place.is_unchanged()
    }

    /// Saves a new record as its version 1. `Ok` means that it is on the disk.
    ///
    /// # Errors
    ///
    /// [`VaultError::Invalid`], [`VaultError::BadHost`], [`VaultError::Random`], or an error of the
    /// storage.
    pub fn add(&mut self, new: &New<'_>) -> Result<ItemId, VaultError> {
        let generated;
        let (payload, website, origin) = match *new {
            New::Login {
                name,
                username,
                website,
                ref password,
            } => {
                let (password, origin) = match password {
                    Value::Given(password) => (*password, Origin::AgentTyped),
                    Value::Generated => {
                        generated = generate()?;
                        (&generated, Origin::VaultGenerated)
                    }
                };
                let login = LoginPayload {
                    name,
                    password: Some(borrowed(password)),
                    username: stored_username(username),
                    seed: None,
                };
                (Payload::Login(login), website, origin)
            }
            New::ApiKey { name, value } => {
                let value = borrowed(value);
                let key = Payload::ApiKey(ApiKeyPayload { name, value });
                (key, "", Origin::AgentTyped)
            }
        };
        let website = Some(website).filter(|website| !website.is_empty());
        if !website.is_none_or(is_host_name) {
            return Err(VaultError::BadHost);
        }
        let place = ValuePlace {
            item_id: random_id(ItemId::from_bytes)?,
            version_id: random_id(VersionId::from_bytes)?,
        };
        let kind = payload.kind();
        let sealed = self.seal(&payload, kind, &place)?;
        self.store.add(&NewRecord {
            item_id: place.item_id,
            version_id: place.version_id,
            kind,
            name: payload.name(),
            // 0.0.1 has no root step, so every save is an ordinary one (ADR 0051).
            created_by: CreatedBy::Agent,
            place_host: website,
            created_at: now(),
            origin,
            key_epoch: self.key_epoch,
            sealed: sealed.expose(),
        })?;
        Ok(place.item_id)
    }

    /// Saves a new password of a login or a new value of an API key, and gives the number of the new
    /// version. The old value stays as an earlier version.
    ///
    /// # Errors
    ///
    /// [`VaultError::Conflict`] when `expected` is not the current version, [`VaultError::NotFound`]
    /// when there is no such record or it is deleted, [`VaultError::Invalid`] also for a generated
    /// API key, [`VaultError::Random`], or an error of the storage.
    pub fn set_value(
        &mut self,
        id: ItemId,
        expected: VersionNumber,
        value: &Value<'_>,
    ) -> Result<VersionNumber, VaultError> {
        let current = self.expected(id, expected)?;
        let generated;
        let (value, origin) = match value {
            Value::Given(value) => (*value, Origin::AgentTyped),
            Value::Generated if current.kind == RecordKind::ApiKey => {
                return Err(VaultError::Invalid);
            }
            Value::Generated => {
                generated = generate()?;
                (&generated, Origin::VaultGenerated)
            }
        };
        let change = Change {
            value: Some(value),
            ..Change::default()
        };
        self.append(&current, expected, origin, &change)
    }

    /// Saves a new name, a new username or both, and gives the number of the new version. An empty
    /// username takes it away.
    ///
    /// # Errors
    ///
    /// As [`Vault::set_value`]. [`VaultError::Invalid`] also for a username of an API key and when
    /// there is nothing to change.
    pub fn edit(
        &mut self,
        id: ItemId,
        expected: VersionNumber,
        name: Option<&str>,
        username: Option<&str>,
    ) -> Result<VersionNumber, VaultError> {
        if name.is_none() && username.is_none() {
            return Err(VaultError::Invalid);
        }
        let current = self.expected(id, expected)?;
        let change = Change {
            name,
            username,
            ..Change::default()
        };
        self.append(&current, expected, current.origin, &change)
    }

    /// Saves the seed of the login codes of a login, in place of an earlier one, and gives the number
    /// of the new version.
    ///
    /// # Errors
    ///
    /// As [`Vault::set_value`]. [`VaultError::Invalid`] also for an API key and for a seed that is
    /// not as [`NewSeed`] says.
    pub fn set_seed(
        &mut self,
        id: ItemId,
        expected: VersionNumber,
        seed: &NewSeed<'_>,
    ) -> Result<VersionNumber, VaultError> {
        let current = self.expected(id, expected)?;
        let change = Change {
            seed: Some(seed),
            ..Change::default()
        };
        self.append(&current, expected, current.origin, &change)
    }

    /// Marks a record as deleted. Nothing of it is lost, and [`Vault::restore`] brings it back.
    ///
    /// # Errors
    ///
    /// As [`Vault::set_value`].
    pub fn delete(&mut self, id: ItemId, expected: VersionNumber) -> Result<(), VaultError> {
        self.current(id)?;
        Ok(self.store.delete(id, expected)?)
    }

    /// Makes a copy of a version the new current one, also of a deleted record, which is then no
    /// longer deleted. Gives the number of the new version.
    ///
    /// # Errors
    ///
    /// [`VaultError::Conflict`] when `expected` is not the current version, [`VaultError::NotFound`]
    /// when there is no such record or version, [`VaultError::Random`], or an error of the storage.
    pub fn restore(
        &mut self,
        id: ItemId,
        expected: VersionNumber,
        number: VersionNumber,
    ) -> Result<VersionNumber, VaultError> {
        let version = self.version(id, number)?;
        self.append(&version, expected, version.origin, &Change::default())
    }

    /// Up to `limit` records, either the deleted ones or the others, in the order of their identifiers
    /// from the first one after `after`, and whether more follow.
    ///
    /// # Errors
    ///
    /// [`VaultError::Damaged`] when one of them does not open, or an error of the storage.
    pub fn list(
        &self,
        after: Option<ItemId>,
        limit: u32,
        deleted: bool,
    ) -> Result<(Vec<Row>, bool), VaultError> {
        let (versions, more) = self.store.list(after, limit, deleted)?;
        let rows = versions
            .iter()
            .map(|version| {
                self.with_payload(version, |payload| {
                    Ok(Row {
                        id: version.item_id,
                        kind: version.kind,
                        name: payload.name().to_owned(),
                        username: payload.username().unwrap_or_default().to_owned(),
                        website: version.place_host.clone().unwrap_or_default(),
                        version: version.number,
                    })
                })
            })
            .collect::<Result<_, _>>()?;
        Ok((rows, more))
    }

    /// The numbers of up to `limit` versions of a record, deleted or not, each with the time of its
    /// save in seconds since 1970, rising from the first one after `after`, and whether more follow.
    ///
    /// # Errors
    ///
    /// [`VaultError::NotFound`] when there is no such record, or an error of the storage.
    pub fn versions(
        &self,
        id: ItemId,
        after: Option<VersionNumber>,
        limit: u32,
    ) -> Result<(Vec<(VersionNumber, u64)>, bool), VaultError> {
        self.version(id, VersionNumber::FIRST)?;
        Ok(self.store.versions(id, after, limit)?)
    }

    /// The password of a login or the value of an API key, of the given version or of the current
    /// one.
    ///
    /// # Errors
    ///
    /// [`VaultError::NotFound`] when there is no such record or version, when the record is deleted
    /// or has no value, [`VaultError::Damaged`] when it does not open, or an error of the storage.
    pub fn value(
        &self,
        id: ItemId,
        number: Option<VersionNumber>,
    ) -> Result<SecretBuf, VaultError> {
        let mut version = self.current(id)?;
        if let Some(number) = number {
            version = self.version(id, number)?;
        }
        self.with_payload(&version, |payload| {
            let value = payload.value().ok_or(VaultError::NotFound)?.expose();
            let mut copy = SecretBuf::new(value.len())?;
            copy.expose_mut().copy_from_slice(value);
            Ok(copy)
        })
    }

    /// Ends the work with a vault in the normal way. Each save is in the database file at once, and
    /// this moves what is still in the write-ahead log because an earlier try failed. A vault that is
    /// dropped instead leaves its files as they are. Drop it when it is not in its place any more
    /// ([`Vault::is_in_place`]) or after [`VaultError::Damaged`], so that nothing more is written.
    ///
    /// When a page of the log itself is damaged, the next open leaves out that save and every later
    /// one in the log, and nothing says so. So a caller that got [`VaultError::Damaged`] does not open
    /// the vault again by itself.
    ///
    /// # Errors
    ///
    /// An error of the storage. The saves are then still in the log.
    pub fn close(self) -> Result<(), VaultError> {
        Ok(self.store.close()?)
    }

    /// The current version of a record that is not deleted.
    fn current(&self, id: ItemId) -> Result<StoredVersion, VaultError> {
        self.store
            .current(id)?
            .filter(|version| !version.deleted)
            .ok_or(VaultError::NotFound)
    }

    /// The current version of a record that is not deleted, if it is the one that a change builds on.
    fn expected(&self, id: ItemId, expected: VersionNumber) -> Result<StoredVersion, VaultError> {
        let current = self.current(id)?;
        if current.number != expected {
            return Err(VaultError::Conflict);
        }
        Ok(current)
    }

    /// One version of a record, deleted or not.
    fn version(&self, id: ItemId, number: VersionNumber) -> Result<StoredVersion, VaultError> {
        self.store.version(id, number)?.ok_or(VaultError::NotFound)
    }

    /// Saves what `from` holds, with the change, as the version that follows `expected`. The value is
    /// sealed again, because it opens only in the place of its own version.
    fn append(
        &mut self,
        from: &StoredVersion,
        expected: VersionNumber,
        origin: Origin,
        change: &Change<'_>,
    ) -> Result<VersionNumber, VaultError> {
        let place = ValuePlace {
            item_id: from.item_id,
            version_id: random_id(VersionId::from_bytes)?,
        };
        let (name, sealed) = self.with_payload(from, |payload| {
            let payload = payload.change(change)?;
            Ok((
                payload.name().to_owned(),
                self.seal(&payload, from.kind, &place)?,
            ))
        })?;
        Ok(self.store.append(&NextVersion {
            item_id: place.item_id,
            expected,
            version_id: place.version_id,
            name: &name,
            created_at: now(),
            origin,
            key_epoch: self.key_epoch,
            sealed: sealed.expose(),
        })?)
    }

    /// The stored form of a payload for its place in a row of the kind `row`.
    fn seal(
        &self,
        payload: &Payload<'_>,
        row: RecordKind,
        place: &ValuePlace,
    ) -> Result<SecretBuf, VaultError> {
        if !payload.is_within_bounds() {
            return Err(VaultError::Invalid);
        }
        let length = payload.encoded_length()?.saturating_add(SEAL_OVERHEAD);
        let mut buffer = SecretBuf::new(length)?;
        payload.encode(row, plaintext_part(buffer.expose_mut())?)?;
        let mut key = SecretBuf::new(KEY_LENGTH)?;
        seal_value(&self.value_key(&mut key)?, place, buffer.expose_mut())?;
        Ok(buffer)
    }

    /// Opens a version in memory of its own, lends it to `take` and wipes it.
    fn with_payload<T>(
        &self,
        version: &StoredVersion,
        take: impl FnOnce(Payload<'_>) -> Result<T, VaultError>,
    ) -> Result<T, VaultError> {
        let place = ValuePlace {
            item_id: version.item_id,
            version_id: version.version_id,
        };
        let mut buffer = SecretBuf::new(version.sealed.len())?;
        buffer.expose_mut().copy_from_slice(&version.sealed);
        let mut key = SecretBuf::new(KEY_LENGTH)?;
        let opened = open_value(&self.value_key(&mut key)?, &place, buffer.expose_mut())?;
        take(Payload::decode(version.kind, &opened)?)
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
