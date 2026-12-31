//! The folder of a vault and the order in which a new one is written (ADR 0016, amendment of
//! 2026-12-11; SA 5.3). `data/CURRENT` names the generation in force, and only its rename makes a
//! new generation count. Nothing here repairs or deletes: after a failed setup the caller does.

use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
};

use kexat_files::{
    KEY_FILE_LENGTH, KeyFile, KeyFileError, LONGEST_GENERATION_NAME, generation_name,
    parse_generation_name,
};
use kexat_sys::{NotPrivate, PrivateKind, SecretBuf, check_private, open_private};
use kexat_types::{BorrowedSecret, GenerationNumber, MasterKey, VaultId};

use crate::{
    StoreError,
    database::{self, Database},
    tables::{Store, VaultRow},
};

const DATA: &str = "data";
const CURRENT: &str = "CURRENT";
const NEXT_CURRENT: &str = "CURRENT.tmp";
const KEY_FILE: &str = "vault.key";
const DATABASE: &str = "vault.db";

/// One byte more than a good file has, so that a longer one is noticed without reading it all.
const CURRENT_READ: usize = LONGEST_GENERATION_NAME + 1;
const KEY_FILE_READ: usize = KEY_FILE_LENGTH + 1;

/// A vault after its open.
pub struct OpenVault {
    /// The database.
    pub store: Store,
    /// The master key as the key file holds it, 32 bytes.
    pub master_key: SecretBuf,
}

/// Makes a new vault in `folder`, an absolute path to a folder of the caller. `Ok` means that the
/// vault is on the disk and has been opened from there.
///
/// `derive` makes the database key of 32 bytes from the master key and the vault id. It runs twice:
/// with the given master key, and with the one read back from the disk.
///
/// # Errors
///
/// [`StoreError::Exists`] when `folder` has an entry `data`, else as [`open`] or
/// [`StoreError::Storage`]. After an error `data` can hold a part of a vault, or a whole one when a
/// step after the rename failed.
pub fn create<D>(
    folder: &Path,
    vault: VaultRow,
    master_key: &SecretBuf,
    derive: D,
) -> Result<OpenVault, StoreError>
where
    D: Fn(&SecretBuf, VaultId) -> Result<SecretBuf, StoreError>,
{
    // Before any key is in use (ADR 0013, amendment of 2026-12-26, point 1).
    database::start()?;
    let key_file = encode_key_file(vault.vault_id, master_key)?;
    let name = generation_name(GenerationNumber::FIRST);
    let data = folder.join(DATA);
    let generation = data.join(&name);

    new_folder(&data)?;
    new_folder(&generation)?;
    write_new(&generation.join(KEY_FILE), key_file.expose())?;
    drop(key_file);
    let database_key = derive(master_key, vault.vault_id)?;
    let database = Database::create(&generation.join(DATABASE), &database_key)?;
    drop(database_key);
    step();
    // The close moves the write-ahead log into the database file.
    Store::create(database, vault)?.close()?;
    step();

    // Every file that is there, so also a log that the close could not move.
    for entry in fs::read_dir(&generation).map_err(storage)? {
        flush(&entry.map_err(storage)?.path(), PrivateKind::File)?;
    }
    flush(&generation, PrivateKind::Folder)?;
    flush(&data, PrivateKind::Folder)?;
    // `data` is new too, and its entry is in the folder of the caller.
    File::open(folder)
        .and_then(|folder| folder.sync_all())
        .map_err(storage)?;
    step();

    // The key in memory proves nothing about the file, so the new generation has to open from the
    // disk before it counts (ADR 0008, amendment of 2026-12-22, "Writing").
    let opened = open_generation(&generation, derive)?;
    step();

    // The writer reads its own bytes first (ADR 0016, amendment of 2026-12-30, "Writing").
    parse_generation_name(name.as_bytes()).map_err(|_| StoreError::Storage)?;
    let next = data.join(NEXT_CURRENT);
    let current = data.join(CURRENT);
    write_new(&next, name.as_bytes())?;
    flush(&next, PrivateKind::File)?;
    step();
    fs::rename(&next, &current).map_err(storage)?;
    step();
    flush(&data, PrivateKind::Folder)?;
    step();
    flush(&current, PrivateKind::File)?;
    step();
    Ok(opened)
}

/// Opens the vault in `folder`, an absolute path. `derive` makes the database key of 32 bytes from
/// the master key and the vault id of the key file.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no `data`. [`StoreError::DataMissing`] when something in it
/// is missing, when an entry is not private or cannot be read, when `CURRENT` names no generation,
/// and with the number of the check when the key file fails one. [`StoreError::Storage`] when a
/// flush fails, and each error of the database and of `derive`.
pub fn open<D>(folder: &Path, derive: D) -> Result<OpenVault, StoreError>
where
    D: Fn(&SecretBuf, VaultId) -> Result<SecretBuf, StoreError>,
{
    // Before any key is read (ADR 0013, amendment of 2026-12-26, point 1).
    database::start()?;
    let data = folder.join(DATA);
    let data_folder = open_private(&data, PrivateKind::Folder).map_err(|check| match check {
        NotPrivate::Missing => StoreError::NotFound,
        _ => StoreError::DataMissing(0),
    })?;
    let current = private(&data.join(CURRENT), PrivateKind::File)?;
    let mut name = [0; CURRENT_READ];
    let name = read(&current, &mut name).map_err(|_| StoreError::DataMissing(0))?;
    let number = parse_generation_name(name).map_err(|_| StoreError::DataMissing(0))?;
    // A setup can have ended between its rename and these two flushes. Without them a power cut
    // could still take back a vault that already holds new records (SA 5.3.1).
    data_folder.sync_all().map_err(storage)?;
    current.sync_all().map_err(storage)?;
    open_generation(&data.join(generation_name(number)), derive)
}

/// Opens one generation from the disk: the key file, then the database with the key derived from
/// it, then the comparison of the two vault ids (ADR 0008, amendment of 2026-12-22).
///
/// # Errors
///
/// As [`open`], but never [`StoreError::NotFound`].
fn open_generation<D>(generation: &Path, derive: D) -> Result<OpenVault, StoreError>
where
    D: Fn(&SecretBuf, VaultId) -> Result<SecretBuf, StoreError>,
{
    private(generation, PrivateKind::Folder)?;
    let (vault_id, master_key) = read_key_file(&generation.join(KEY_FILE))?;
    let path = generation.join(DATABASE);
    private(&path, PrivateKind::File)?;
    let store = Store::open(Database::open(&path, &derive(&master_key, vault_id)?)?)?;
    if store.vault()?.vault_id != vault_id {
        return Err(StoreError::DataMissing(12));
    }
    Ok(OpenVault { store, master_key })
}

/// The bytes of a key file, in a buffer that is wiped.
///
/// # Errors
///
/// [`StoreError::Storage`] when the master key does not have 32 bytes or there is no buffer.
fn encode_key_file(vault_id: VaultId, master_key: &SecretBuf) -> Result<SecretBuf, StoreError> {
    let master_key = master_key
        .expose()
        .try_into()
        .map_err(|_| StoreError::Storage)?;
    let mut bytes = SecretBuf::new(KEY_FILE_LENGTH).map_err(|_| StoreError::Storage)?;
    let place = bytes
        .expose_mut()
        .try_into()
        .map_err(|_| StoreError::Storage)?;
    KeyFile {
        vault_id,
        master_key: MasterKey::new(master_key),
    }
    .encode(place)
    .map_err(|_| StoreError::Storage)?;
    Ok(bytes)
}

/// Reads the vault id and the master key of a key file. The bytes are only ever in buffers that are
/// wiped.
///
/// # Errors
///
/// [`StoreError::DataMissing`] with the number that ADR 0060 ("State detail") gives the first check
/// that fails, [`StoreError::Storage`] when there is no buffer.
fn read_key_file(path: &Path) -> Result<(VaultId, SecretBuf), StoreError> {
    let file = open_private(path, PrivateKind::File).map_err(|check| {
        StoreError::DataMissing(match check {
            NotPrivate::Missing => 0,
            NotPrivate::Open => 1,
            NotPrivate::Kind => 2,
            NotPrivate::Owner => 3,
            NotPrivate::Mode => 4,
            NotPrivate::Links => 5,
            NotPrivate::AccessList => 6,
        })
    })?;
    let mut bytes = SecretBuf::new(KEY_FILE_READ).map_err(|_| StoreError::Storage)?;
    let content = read(&file, bytes.expose_mut()).map_err(|_| StoreError::DataMissing(1))?;
    let key_file = KeyFile::decode(&BorrowedSecret::new(content)).map_err(|check| {
        StoreError::DataMissing(match check {
            KeyFileError::TooShort => 7,
            KeyFileError::WrongMagic => 8,
            KeyFileError::UnknownVersion => 9,
            KeyFileError::WrongLength => 10,
            KeyFileError::ZeroVaultId => 11,
        })
    })?;
    let from_file = key_file.master_key.expose();
    let mut master_key = SecretBuf::new(from_file.len()).map_err(|_| StoreError::Storage)?;
    master_key.expose_mut().copy_from_slice(from_file);
    Ok((key_file.vault_id, master_key))
}

/// Reads until the file ends or the buffer is full, straight into the buffer, so that no copy of a
/// key stays elsewhere. Gives back the part of the buffer that was filled.
///
/// # Errors
///
/// The error of the system when it refuses a read.
fn read<'b>(mut file: &File, buffer: &'b mut [u8]) -> io::Result<&'b [u8]> {
    let mut filled: usize = 0;
    while let Some(rest) = buffer.get_mut(filled..).filter(|rest| !rest.is_empty()) {
        match file.read(rest) {
            Ok(0) => break,
            Ok(count) => filled = filled.saturating_add(count),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(buffer.get(..filled).unwrap_or_default())
}

/// Opens an entry of a vault other than the key file.
///
/// # Errors
///
/// [`StoreError::DataMissing`] with 0 when the entry is missing, not private or does not open (ADR
/// 0008 and ADR 0016, amendments of 2026-12-30).
fn private(path: &Path, kind: PrivateKind) -> Result<File, StoreError> {
    open_private(path, kind).map_err(|_| StoreError::DataMissing(0))
}

/// Makes a folder with mode 0700 where nothing is, and checks it.
///
/// # Errors
///
/// [`StoreError::Exists`] when anything is there, else [`StoreError::Storage`], also when the new
/// folder took over an access list.
fn new_folder(path: &Path) -> Result<(), StoreError> {
    DirBuilder::new().mode(0o700).create(path).map_err(taken)?;
    open_private(path, PrivateKind::Folder).map_err(|_| StoreError::Storage)?;
    step();
    Ok(())
}

/// Makes an empty private file where nothing is.
///
/// # Errors
///
/// [`StoreError::Exists`] when anything is there, else [`StoreError::Storage`], also when the new
/// file took over an access list.
pub(crate) fn new_file(path: &Path) -> Result<(), StoreError> {
    write_new(path, &[])
}

/// Makes a private file with this content where nothing is. The checks come before the first byte
/// (ADR 0008, amendment of 2026-12-22, "Writing"). The content is not flushed yet.
///
/// # Errors
///
/// As [`new_file`].
fn write_new(path: &Path, content: &[u8]) -> Result<(), StoreError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(taken)?;
    check_private(&file, PrivateKind::File).map_err(|_| StoreError::Storage)?;
    step();
    file.write_all(content).map_err(storage)?;
    step();
    Ok(())
}

/// Writes what the system still holds of a file or folder to the disk. On macOS `sync_all` is the
/// full flush, which also empties the cache of the disk (ADR 0008, amendment of 2026-12-30).
///
/// # Errors
///
/// [`StoreError::Storage`].
fn flush(path: &Path, kind: PrivateKind) -> Result<(), StoreError> {
    open_private(path, kind)
        .map_err(|_| StoreError::Storage)?
        .sync_all()
        .map_err(storage)
}

/// Sorts the error of a call that makes a new entry.
fn taken(error: io::Error) -> StoreError {
    match error.kind() {
        ErrorKind::AlreadyExists => StoreError::Exists,
        _ => StoreError::Storage,
    }
}

/// Drops an error of the system, whose text could name a path.
fn storage(_: io::Error) -> StoreError {
    StoreError::Storage
}

/// Marks the end of a step of [`create`], where a test can end the process. Otherwise it is empty.
fn step() {
    #[cfg(test)]
    tests::step();
}

#[cfg(test)]
mod tests;
