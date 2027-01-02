//! Saves a login as one row of the table `login`, lists the saved logins, finds one by its name, and changes
//! the password of one or deletes one. A row holds two ids and the sealed bytes, in which the name, the
//! username and the password stand together (ADR 0013, ADR 0051).

use std::{mem, ops::ControlFlow};

use kexat_crypto::{
    SEAL_OVERHEAD, ValueKey, ValuePlace, derive_value_key, equal_bytes, open_value, plaintext_part,
    seal_value,
};
use kexat_files::LoginPayload;
use kexat_sys::{SecretBuf, SecretBufError};
use kexat_types::{BorrowedSecret, ItemId, KEY_LENGTH, RecordKind, VersionId};
use rusqlite::{Connection, types::Value};

use crate::{
    OpenVault, StoreError,
    database::failure,
    folder::{borrowed, random_id, step},
};

/// What the list shows of a saved login. It has no password.
#[derive(Debug, PartialEq, Eq)]
pub struct LoginEntry {
    /// The id of the login.
    pub item_id: ItemId,
    /// The name.
    pub name: String,
    /// The username, which is empty for a login without one.
    pub username: String,
}

/// What a search by name found.
pub enum FoundLogin {
    /// No saved login fits.
    None,
    /// One login fits.
    One {
        /// Its username, which is empty for a login without one.
        username: String,
        /// Its password.
        password: SecretBuf,
    },
    /// Several logins fit. These are their usernames, or none when there are more than asked for.
    Several(Vec<String>),
}

/// What came of a request to change or delete a login.
#[derive(Debug, PartialEq, Eq)]
pub enum Edited {
    /// The one login was changed or deleted.
    Done,
    /// No saved login has the name, or the request has bytes that no login can have. Nothing was changed.
    NoLogin,
    /// The name has saved logins, and the request does not name one of them in full. Nothing was changed.
    /// These are their usernames, or none when there are more than asked for.
    NotInFull(Vec<String>),
}

impl OpenVault {
    /// Saves a new login with a random id, which it gives back. `Ok` means that the login is saved.
    /// An empty username means that the login has none (ADR 0051, amendment of 2026-12-27).
    ///
    /// The search for an equal login and the save are one change, so no other save comes between them.
    /// The search opens every saved login, one after the other.
    ///
    /// # Errors
    ///
    /// Only after [`StoreError::Storage`] can the login be saved all the same. Every other error means
    /// that it is not.
    ///
    /// - [`StoreError::LoginExists`] when a saved login has this name and this username.
    /// - [`StoreError::Damaged`] when a page of the database or a saved login does not pass its check.
    /// - [`StoreError::Storage`] when the system or the database refuses a step. Also for an empty name,
    ///   an empty password and a field over 65,536 bytes, which the caller refuses before.
    ///
    /// After the last two the caller drops the vault. Only a new open shows what the file holds.
    pub fn add_login(
        &mut self,
        name: &str,
        username: &str,
        password: &[u8],
    ) -> Result<ItemId, StoreError> {
        if name.is_empty() {
            return Err(StoreError::Storage);
        }
        let login = LoginPayload {
            name,
            password: Some(BorrowedSecret::new(password)),
            username: Some(username).filter(|text| !text.is_empty()),
        };
        let place = ValuePlace {
            item_id: ItemId::from_bytes(random_id()?).map_err(|_| StoreError::Storage)?,
            version_id: VersionId::from_bytes(random_id()?).map_err(|_| StoreError::Storage)?,
        };
        let mut key_buffer = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
        let key = self.value_key(&mut key_buffer)?;
        let sealed = seal(&key, &place, &login)?;

        // Both results of the search leave `write` only after its check of the pages: for a damaged
        // page SQLCipher can give zeros without an error (ADR 0013, amendment "a read counts only after
        // the page checks of SQLCipher have passed").
        self.store.database.write(|db| {
            if is_saved(db, &key, name, username)? {
                return Err(StoreError::LoginExists);
            }
            db.execute(
                "INSERT INTO login (item_id, version_id, sealed) VALUES (?1, ?2, ?3)",
                (
                    place.item_id.as_bytes(),
                    place.version_id.as_bytes(),
                    sealed.expose(),
                ),
            )
            .map_err(|e| failure(&e))?;
            step();
            Ok(())
        })?;
        step();
        Ok(place.item_id)
    }

    /// The next saved logins, at most `most`, in the order of their ids: those after the id `after`, or the
    /// first ones. The second value says whether more logins follow. No login has to have the id `after`.
    ///
    /// It opens one login after the other, and the one that follows the last, which shows that there is
    /// more. Only the ids, the names and the usernames leave it, after the check of the pages.
    ///
    /// # Errors
    ///
    /// After either error the caller drops the vault, and no login of this call is given.
    ///
    /// - [`StoreError::Damaged`] when a page of the database or one of these logins does not pass its
    ///   check.
    /// - [`StoreError::Storage`] when the system or the database refuses a step.
    pub fn list_logins(
        &self,
        after: Option<[u8; 16]>,
        most: usize,
    ) -> Result<(Vec<LoginEntry>, bool), StoreError> {
        let mut key_buffer = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
        let key = self.value_key(&mut key_buffer)?;
        let mut entries = Vec::new();
        // The error of a login goes through `read` as a value, so that the one of a page comes first.
        let next = self.store.database.read(|db| {
            Ok(find_login(db, &key, after, |item_id, login| {
                if entries.len() == most {
                    return ControlFlow::Break(());
                }
                entries.push(LoginEntry {
                    item_id,
                    name: login.name.to_owned(),
                    username: login.username.unwrap_or_default().to_owned(),
                });
                ControlFlow::Continue(())
            }))
        })??;
        Ok((entries, next.is_some()))
    }

    /// Finds the login with this name and this username, both byte for byte. An empty username means the
    /// login without one, and `None` means any username. Of several logins it gives the usernames, at most
    /// `most` or none at all, in the order of their ids.
    ///
    /// It opens one login after the other. With a username it ends at the login that fits, because no
    /// second one can. Without one it gives up at the first match that is over `most` and at least the
    /// second. Rows that it has not reached by then are not checked for damage (ADR 0060, amendment "`reveal`
    /// in 0.0.1", points 3 and 5). At most one password is copied out of its row, and a second match wipes
    /// that copy.
    ///
    /// # Errors
    ///
    /// After either error the caller drops the vault.
    ///
    /// - [`StoreError::Damaged`] when a page of the database or a login that it opens does not pass its
    ///   check, or a login that fits has no password.
    /// - [`StoreError::Storage`] when the system or the database refuses a step.
    pub fn find_by_name(
        &self,
        name: &[u8],
        username: Option<&[u8]>,
        most: usize,
    ) -> Result<FoundLogin, StoreError> {
        let mut key_buffer = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
        let key = self.value_key(&mut key_buffer)?;
        let mut found = FoundLogin::None;
        // As in the list, the error of a login goes through `read` as a value.
        let ended = self.store.database.read(|db| {
            Ok(find_login(db, &key, None, |_, login| {
                if !fits(login, name, username) {
                    return ControlFlow::Continue(());
                }
                match found_with(mem::replace(&mut found, FoundLogin::None), login) {
                    Ok(now) => found = now,
                    Err(error) => return ControlFlow::Break(Err(error)),
                }
                if let FoundLogin::Several(usernames) = &mut found
                    && usernames.len() > most
                {
                    usernames.clear();
                    return ControlFlow::Break(Ok(()));
                }
                if username.is_some() {
                    ControlFlow::Break(Ok(()))
                } else {
                    ControlFlow::Continue(())
                }
            }))
        })??;
        ended.unwrap_or(Ok(()))?;
        Ok(found)
    }

    /// Replaces the password of the login with this name and this username. `None` as the username fits only
    /// a login without one that is the only login with the name, and an empty username means the login
    /// without one. The login keeps its id, and gets a new version id and a new seal. The old password is
    /// not kept.
    ///
    /// The search and the change are one transaction, so no other change comes between them. The search opens
    /// one login after the other. With a username it ends at the login that fits, however many others have
    /// the name. Without one it ends as soon as it has met more than `most` logins with the name, and at least
    /// two. Otherwise it opens every login. Rows behind an early end are not checked for damage.
    ///
    /// # Errors
    ///
    /// Only after [`StoreError::Storage`] can the login be changed all the same. After either error the
    /// caller drops the vault.
    ///
    /// - [`StoreError::Damaged`] when a page of the database or a login that it opens does not pass its
    ///   check.
    /// - [`StoreError::Storage`] when the system or the database refuses a step. Also for an empty password
    ///   and one over 65,536 bytes, which the caller refuses before.
    pub fn change_password(
        &mut self,
        name: &[u8],
        username: Option<&[u8]>,
        password: &[u8],
        most: usize,
    ) -> Result<Edited, StoreError> {
        let version_id = VersionId::from_bytes(random_id()?).map_err(|_| StoreError::Storage)?;
        self.edit(name, username, most, |db, key, item_id, name, username| {
            let login = LoginPayload {
                name,
                password: Some(BorrowedSecret::new(password)),
                username: Some(username).filter(|text| !text.is_empty()),
            };
            let place = ValuePlace {
                item_id,
                version_id,
            };
            let sealed = seal(key, &place, &login)?;
            db.execute(
                "UPDATE login SET version_id = ?2, sealed = ?3 WHERE item_id = ?1",
                (
                    place.item_id.as_bytes(),
                    place.version_id.as_bytes(),
                    sealed.expose(),
                ),
            )
            .map_err(|e| failure(&e))
        })
    }

    /// Deletes the login with this name and this username, which fit as in [`Self::change_password`]. The
    /// login is not kept.
    ///
    /// # Errors
    ///
    /// As [`Self::change_password`], of which those on the password do not apply.
    pub fn delete_login(
        &mut self,
        name: &[u8],
        username: Option<&[u8]>,
        most: usize,
    ) -> Result<Edited, StoreError> {
        self.edit(name, username, most, |db, _, item_id, _, _| {
            db.execute("DELETE FROM login WHERE item_id = ?1", [item_id.as_bytes()])
                .map_err(|e| failure(&e))
        })
    }

    /// Finds the one login that the name and the username name in full, and calls `change` for it in the same
    /// transaction, with its id, its name and its username, which is empty for none. `change` gives back the
    /// number of rows that it has changed.
    ///
    /// # Errors
    ///
    /// Those of [`Self::change_password`] and of `change`. [`StoreError::Damaged`] also when `change` has not
    /// changed one row, which takes the transaction back.
    fn edit(
        &mut self,
        name: &[u8],
        username: Option<&[u8]>,
        most: usize,
        change: impl FnOnce(&Connection, &ValueKey<'_>, ItemId, &str, &str) -> Result<usize, StoreError>,
    ) -> Result<Edited, StoreError> {
        // Every saved name and username is a text, so no login has one that is not.
        let (Ok(text), Ok(user)) = (
            str::from_utf8(name),
            str::from_utf8(username.unwrap_or_default()),
        ) else {
            return Ok(Edited::NoLogin);
        };
        let mut key_buffer = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
        let key = self.value_key(&mut key_buffer)?;
        let edited = self.store.database.write(|db| {
            let (mut target, mut matches, mut usernames) = (None, 0_usize, Vec::new());
            find_login(db, &key, None, |item_id, login| {
                if !fits(login, name, None) {
                    return ControlFlow::Continue(());
                }
                // No username in the request means the login without one, which `fits` takes for an empty one.
                if fits(login, name, Some(username.unwrap_or_default())) {
                    target = Some(item_id);
                    if username.is_some() {
                        return ControlFlow::Break(());
                    }
                }
                matches = matches.saturating_add(1);
                if matches <= most {
                    usernames.push(login.username.unwrap_or_default().to_owned());
                }
                // A name alone fits none of several logins, and the answer lists no usernames when there are
                // more than `most`. So no later login changes it. With a username in the request, the login
                // that fits can still come.
                if username.is_none() && matches > 1 && matches > most {
                    return ControlFlow::Break(());
                }
                ControlFlow::Continue(())
            })?;
            // With a name alone nothing is ever changed while another login has the name too (ADR 0059,
            // amendment "`kexat change` and `kexat delete`", point 2). The count decides that, because the
            // usernames stop at `most`.
            let item_id = match target {
                Some(item_id) if username.is_some() || matches == 1 => item_id,
                _ if matches == 0 => return Ok(Edited::NoLogin),
                _ => {
                    if matches > most {
                        usernames.clear();
                    }
                    return Ok(Edited::NotInFull(usernames));
                }
            };
            if change(db, &key, item_id, text, user)? != 1 {
                return Err(StoreError::Damaged);
            }
            step();
            Ok(Edited::Done)
        })?;
        step();
        Ok(edited)
    }

    /// Derives the key that seals the logins of this vault into `buffer`, which has [`KEY_LENGTH`] bytes.
    ///
    /// # Errors
    ///
    /// Those of [`crate::Store::vault`], and [`StoreError::Storage`] when a key has no valid form.
    fn value_key<'a>(&self, buffer: &'a mut SecretBuf) -> Result<ValueKey<'a>, StoreError> {
        let vault_id = self.store.vault()?.vault_id;
        let output = <&mut [u8; KEY_LENGTH]>::try_from(buffer.expose_mut());
        derive_value_key(
            &borrowed(&self.master_key)?,
            vault_id,
            output.map_err(|_| StoreError::Storage)?,
        )
        .map_err(|_| StoreError::Storage)
    }
}

/// Writes a login into a new locked buffer and seals it in place. So this function makes no second
/// buffer with the plaintext. What the caller holds of the login stays as it is.
///
/// # Errors
///
/// [`StoreError::Storage`] when a field has a length that the layout does not take, or there is no
/// buffer or no seal.
fn seal(
    key: &ValueKey<'_>,
    place: &ValuePlace,
    login: &LoginPayload<'_>,
) -> Result<SecretBuf, StoreError> {
    let length = login
        .encoded_length()
        .ok()
        .and_then(|length| length.checked_add(SEAL_OVERHEAD))
        .ok_or(StoreError::Storage)?;
    let mut buffer = SecretBuf::new(length).map_err(|_| StoreError::Storage)?;
    let plaintext = plaintext_part(buffer.expose_mut()).map_err(|_| StoreError::Storage)?;
    login
        .encode(RecordKind::Login, plaintext)
        .map_err(|_| StoreError::Storage)?;
    seal_value(key, place, buffer.expose_mut()).map_err(|_| StoreError::Storage)?;
    Ok(buffer)
}

/// Whether a saved login has this name and this username. Without a username it is the empty text,
/// which counts as equal to an absent one.
///
/// # Errors
///
/// Those of [`find_login`]. A row that does not open ends the search, because it can be the equal one.
fn is_saved(
    db: &Connection,
    key: &ValueKey<'_>,
    name: &str,
    username: &str,
) -> Result<bool, StoreError> {
    let found = find_login(db, key, None, |_, saved| {
        if fits(saved, name.as_bytes(), Some(username.as_bytes())) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })?;
    Ok(found.is_some())
}

/// Whether the login has this name and this username. An absent username counts as equal to an empty one,
/// and `None` takes any.
fn fits(login: &LoginPayload<'_>, name: &[u8], username: Option<&[u8]>) -> bool {
    let saved = login.username.unwrap_or_default().as_bytes();
    // `&` and not `&&`, so the username is compared whatever the name gave. Only the lengths can end one
    // of the two comparisons early.
    equal_bytes(login.name.as_bytes(), name) & username.is_none_or(|text| equal_bytes(saved, text))
}

/// What the search has found with one more login that fits. A second one wipes the copied password of the
/// first, but its own row has to be opened before that, so the two overlap briefly.
///
/// # Errors
///
/// [`StoreError::Damaged`] when the login has no password, [`StoreError::Storage`] when there is no buffer
/// for it.
fn found_with(before: FoundLogin, login: &LoginPayload<'_>) -> Result<FoundLogin, StoreError> {
    let saved = login.password.as_ref().ok_or(StoreError::Damaged)?.expose();
    let username = login.username.unwrap_or_default().to_owned();
    Ok(match before {
        FoundLogin::None => {
            let mut password = SecretBuf::new(saved.len()).map_err(|error| match error {
                SecretBufError::Length => StoreError::Damaged,
                SecretBufError::Memory | SecretBufError::Lock => StoreError::Storage,
            })?;
            password.expose_mut().copy_from_slice(saved);
            FoundLogin::One { username, password }
        }
        FoundLogin::One {
            username: first, ..
        } => FoundLogin::Several(vec![first, username]),
        FoundLogin::Several(mut usernames) => {
            usernames.push(username);
            FoundLogin::Several(usernames)
        }
    })
}

/// Opens the saved logins after the id `after`, or all of them, and gives each to `visit` until that
/// breaks. Returns the value of the break, or `None` after the last login.
///
/// It goes from id to id and holds one login at a time, in a buffer that is wiped before the next one.
/// What `visit` takes from it counts only after the check of the pages by the caller.
///
/// # Errors
///
/// [`StoreError::Damaged`] when a row has no valid ids, does not open in its place or holds no login,
/// [`StoreError::Storage`] when there is no buffer, else the sorted error of the query ([`failure`]).
fn find_login<T>(
    db: &Connection,
    key: &ValueKey<'_>,
    after: Option<[u8; 16]>,
    mut visit: impl FnMut(ItemId, &LoginPayload<'_>) -> ControlFlow<T>,
) -> Result<Option<T>, StoreError> {
    let mut next = db
        .prepare(
            "SELECT item_id, version_id, sealed FROM login
            WHERE item_id > ?1 ORDER BY item_id LIMIT 1",
        )
        .map_err(|e| failure(&e))?;
    // SQLite sorts a text before every blob, so the search starts before any id, a damaged one too.
    let mut last = after.map_or_else(|| Value::Text(String::new()), |id| Value::Blob(id.to_vec()));
    loop {
        let mut rows = next.query([&last]).map_err(|e| failure(&e))?;
        let Some(row) = rows.next().map_err(|e| failure(&e))? else {
            return Ok(None);
        };
        let item_id = row.get(0).ok().and_then(|id| ItemId::from_bytes(id).ok());
        let version_id = row
            .get(1)
            .ok()
            .and_then(|id| VersionId::from_bytes(id).ok());
        let place = ValuePlace {
            item_id: item_id.ok_or(StoreError::Damaged)?,
            version_id: version_id.ok_or(StoreError::Damaged)?,
        };
        let stored = row.get_ref(2).map_err(|e| failure(&e))?;
        let stored = stored.as_blob().map_err(|_| StoreError::Damaged)?;
        let mut buffer = SecretBuf::new(stored.len()).map_err(|error| match error {
            SecretBufError::Length => StoreError::Damaged,
            SecretBufError::Memory | SecretBufError::Lock => StoreError::Storage,
        })?;
        buffer.expose_mut().copy_from_slice(stored);
        let opened =
            open_value(key, &place, buffer.expose_mut()).map_err(|_| StoreError::Damaged)?;
        let saved =
            LoginPayload::decode(RecordKind::Login, &opened).map_err(|_| StoreError::Damaged)?;
        if let ControlFlow::Break(value) = visit(place.item_id, &saved) {
            return Ok(Some(value));
        }
        last = Value::Blob(place.item_id.as_bytes().to_vec());
    }
}

#[cfg(test)]
mod tests;
