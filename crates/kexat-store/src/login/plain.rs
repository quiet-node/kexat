//! Reads saved logins in the clear, for tests with made-up data. No program has this file: the feature
//! `plain-logins` brings it in, and a release build with that feature stops (see `lib.rs`).

use kexat_crypto::{ValuePlace, derive_value_key, open_value};
use kexat_files::LoginPayload;
use kexat_types::{ItemId, KEY_LENGTH, RecordKind, VersionId};

use crate::{OpenVault, StoreError, folder::borrowed};

/// The name, the username and the password of a saved login.
pub type PlainLogin = (String, Option<String>, Vec<u8>);

impl OpenVault {
    /// Every saved login, in no fixed order. It opens each one at the place that its row names.
    ///
    /// # Errors
    ///
    /// [`StoreError::Damaged`] when a row does not open or holds no login with a password, else the error
    /// of the database or of the key.
    pub fn plain_logins(&self) -> Result<Vec<PlainLogin>, StoreError> {
        let rows: Vec<([u8; 16], [u8; 16], Vec<u8>)> = self.store.database.read(|db| {
            db.prepare("SELECT item_id, version_id, sealed FROM login")?
                .query_map((), |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect()
        })?;
        let vault_id = self.store.vault()?.vault_id;
        let mut bytes = [0; KEY_LENGTH];
        let key = derive_value_key(&borrowed(&self.master_key)?, vault_id, &mut bytes)
            .map_err(|_| StoreError::Storage)?;
        let mut logins = Vec::new();
        for (item_id, version_id, mut sealed) in rows {
            let place = ValuePlace {
                item_id: ItemId::from_bytes(item_id).map_err(|_| StoreError::Damaged)?,
                version_id: VersionId::from_bytes(version_id).map_err(|_| StoreError::Damaged)?,
            };
            let opened = open_value(&key, &place, &mut sealed).map_err(|_| StoreError::Damaged)?;
            let login = LoginPayload::decode(RecordKind::Login, &opened)
                .map_err(|_| StoreError::Damaged)?;
            let password = login.password.ok_or(StoreError::Damaged)?;
            logins.push((
                login.name.to_owned(),
                login.username.map(str::to_owned),
                password.expose().to_vec(),
            ));
        }
        Ok(logins)
    }
}
