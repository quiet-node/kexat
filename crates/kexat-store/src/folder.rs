//! The folder of a vault and the order in which a new one is written (ADR 0016, amendment of
//! 2026-12-11; SA 5.3). `data/CURRENT` names the generation in force, and only its rename makes a
//! new generation count. A new vault is built in `data.new` and gets the name `data` as the last step,
//! so a vault exists exactly when `data` does. Nothing here repairs or deletes anything in `data`.

use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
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
const NEW_DATA: &str = "data.new";
const CURRENT: &str = "CURRENT";
const NEXT_CURRENT: &str = "CURRENT.tmp";
const KEY_FILE: &str = "vault.key";
const DATABASE: &str = "vault.db";
/// The write-ahead log of SQLite, which holds a change until it is in the database file.
const LOG: &str = "vault.db-wal";
/// All that a setup can leave in a generation: the last three are files of SQLite.
const GENERATION_FILES: [&str; 5] = [KEY_FILE, DATABASE, "vault.db-journal", LOG, "vault.db-shm"];

/// One byte more than a good file has, so that a longer one is noticed without reading it all.
const CURRENT_READ: usize = LONGEST_GENERATION_NAME + 1;
const KEY_FILE_READ: usize = KEY_FILE_LENGTH + 1;

/// A vault after its open.
pub struct OpenVault {
    /// The database.
    pub store: Store,
    /// The master key as the key file holds it, 32 bytes.
    pub master_key: SecretBuf,
    /// Where its files lie. Drop it after the store: SQLite loses its locks on a file when another
    /// handle to that file closes.
    pub place: Place,
}

/// The files and folders of an open vault: `data`, `CURRENT`, the folder of the generation, the key
/// file, the database and its write-ahead log. Each one stays open, so the system cannot give its
/// number to a new entry.
pub struct Place(Vec<(PathBuf, File)>);

impl Place {
    /// Whether each path still names the entry that was opened there. A link counts as another
    /// entry, and a failed look as no.
    #[must_use]
    pub fn is_unchanged(&self) -> bool {
        self.0.iter().all(|(path, opened)| {
            let (Ok(now), Ok(opened)) = (path.symlink_metadata(), opened.metadata()) else {
                return false;
            };
            (now.dev(), now.ino()) == (opened.dev(), opened.ino())
        })
    }
}

/// Makes a new vault in `folder`, an absolute path to a folder of the caller. `Ok` means that the
/// vault is on the disk and has been opened from there.
/// The path to `folder` may lead through links; below `folder` a link is refused.
///
/// It leaves a whole vault or none, also after an error and when the process is killed: what such an
/// end leaves is in `data.new`, and the next call removes it. After a whole vault, only the flush and
/// the open that follow the last rename can have failed, and [`open`] does both again. The caller holds a lock on `folder`, so that no two calls
/// run at once.
///
/// `derive` makes the database key of 32 bytes from the master key and the vault id. It runs with the
/// given master key, and then with the one read back from the disk.
///
/// # Errors
///
/// [`StoreError::Exists`] when `folder` has an entry `data`, whatever it is.
/// [`StoreError::NotPrivate`] when `folder` hands down an access list or a mode that lets others in:
/// a new setup works once that is taken away. [`StoreError::Storage`]
/// also when `data.new` is not what a setup leaves: it then stays as it is. Else as [`open`].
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
    // SQLite refuses a database behind a link, also one far above the vault.
    let folder = &folder.canonicalize().map_err(storage)?;
    let key_file = encode_key_file(vault.vault_id, master_key)?;
    let name = generation_name(GenerationNumber::FIRST);
    let data = folder.join(DATA);
    let new_data = folder.join(NEW_DATA);
    let generation = new_data.join(&name);

    // The rename at the end would replace an empty folder without a word.
    match data.symlink_metadata() {
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(storage(error)),
        Ok(_) => return Err(StoreError::Exists),
    }
    remove_leftover(&new_data, &generation)?;
    new_folder(&new_data)?;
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
    step();

    // The key in memory proves nothing about the file, so the new generation has to open from the
    // disk before it counts (ADR 0008, amendment of 2026-12-22, "Writing").
    // It closes before the rename, because SQLite keeps the path that a database was opened with.
    open_generation(&generation, &derive)?.store.close()?;
    step();

    // The writer reads its own bytes first (ADR 0016, amendment of 2026-12-30, "Writing").
    parse_generation_name(name.as_bytes()).map_err(|_| StoreError::Storage)?;
    let next = new_data.join(NEXT_CURRENT);
    let current = new_data.join(CURRENT);
    write_new(&next, name.as_bytes())?;
    flush(&next, PrivateKind::File)?;
    step();
    fs::rename(&next, &current).map_err(storage)?;
    step();
    flush(&new_data, PrivateKind::Folder)?;
    step();
    fs::rename(&new_data, &data).map_err(storage)?;
    step();
    open(folder, derive)
}

/// Opens the vault in `folder`, an absolute path that may lead through links, as in [`create`].
/// `derive` makes the database key of 32 bytes from the master key and the vault id of the key file.
///
/// # Errors
///
/// [`StoreError::NotFound`] when there is no `folder` or no `data` in it. [`StoreError::DataMissing`]
/// when something in `data` is missing, when an entry is not private or cannot be read, when `CURRENT`
/// names no generation, and with the number of the check when the key file fails one.
/// [`StoreError::Storage`] when a flush fails, and each error of the database and of `derive`.
pub fn open<D>(folder: &Path, derive: D) -> Result<OpenVault, StoreError>
where
    D: Fn(&SecretBuf, VaultId) -> Result<SecretBuf, StoreError>,
{
    // Before any key is read (ADR 0013, amendment of 2026-12-26, point 1).
    database::start()?;
    // As in `create`. Everything below uses this path alone.
    let folder = &folder.canonicalize().map_err(|error| match error.kind() {
        ErrorKind::NotFound => StoreError::NotFound,
        _ => StoreError::Storage,
    })?;
    let data = folder.join(DATA);
    let data_folder = open_private(&data, PrivateKind::Folder).map_err(|check| match check {
        NotPrivate::Missing => StoreError::NotFound,
        _ => StoreError::DataMissing(0),
    })?;
    let current_path = data.join(CURRENT);
    let current = private(&current_path, PrivateKind::File)?;
    let mut name = [0; CURRENT_READ];
    let name = read(&current, &mut name).map_err(|_| StoreError::DataMissing(0))?;
    let number = parse_generation_name(name).map_err(|_| StoreError::DataMissing(0))?;
    // `data` got its name in the last step of a setup, and only this flush keeps that name through a
    // power cut. It is here because a setup can have been killed before it (SA 5.3.1).
    File::open(folder)
        .and_then(|folder| folder.sync_all())
        .map_err(storage)?;
    let mut vault = open_generation(&data.join(generation_name(number)), derive)?;
    let entries = [(data, data_folder), (current_path, current)];
    vault.place.0.extend(entries);
    Ok(vault)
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
    let folder = private(generation, PrivateKind::Folder)?;
    let key_path = generation.join(KEY_FILE);
    let (key_file, vault_id, master_key) = read_key_file(&key_path)?;
    let path = generation.join(DATABASE);
    let database = private(&path, PrivateKind::File)?;
    let store = Store::open(Database::open(&path, &derive(&master_key, vault_id)?)?)?;
    if store.vault()?.vault_id != vault_id {
        return Err(StoreError::DataMissing(12));
    }
    // The first read has made it, if it was not there.
    let log_path = generation.join(LOG);
    let log = private(&log_path, PrivateKind::File)?;
    // The last step, because a refused vault stays as it is. It also removes what SQLite did not read
    // behind a damaged page of the log.
    store.empty_log();
    Ok(OpenVault {
        store,
        master_key,
        place: Place(vec![
            (generation.to_owned(), folder),
            (key_path, key_file),
            (path, database),
            (log_path, log),
        ]),
    })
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

/// Opens a key file and reads the vault id and the master key. The bytes are only ever in buffers that are
/// wiped.
///
/// # Errors
///
/// [`StoreError::DataMissing`] with the number that ADR 0060 ("State detail") gives the first check
/// that fails, [`StoreError::Storage`] when there is no buffer.
fn read_key_file(path: &Path) -> Result<(File, VaultId, SecretBuf), StoreError> {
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
    let vault_id = key_file.vault_id;
    Ok((file, vault_id, master_key))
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
/// [`StoreError::Exists`] when anything is there, [`StoreError::NotPrivate`] when the new folder took
/// over an access list or another mode, else [`StoreError::Storage`].
fn new_folder(path: &Path) -> Result<(), StoreError> {
    DirBuilder::new().mode(0o700).create(path).map_err(taken)?;
    open_private(path, PrivateKind::Folder).map_err(|_| StoreError::NotPrivate)?;
    step();
    Ok(())
}

/// Removes what a setup that was cut off left. It never had the name `data`, so nobody was told of a
/// vault in it.
///
/// A folder that failed the check of [`new_folder`] is empty and still open to others or with an access
/// list. An empty folder holds nothing to lose, so it goes without the check: otherwise no later setup
/// could work, even when the cause is gone.
///
/// # Errors
///
/// [`StoreError::Storage`], with nothing removed, when an entry is not one that a setup makes.
fn remove_leftover(new_data: &Path, generation: &Path) -> Result<(), StoreError> {
    let name = generation_name(GenerationNumber::FIRST);
    // Each removal fails when the folder is not empty, and then the checks decide. The one of
    // `new_data` comes first, because `generation` is only looked for in a folder that is private.
    let _ = fs::remove_dir(new_data);
    let mut files = known_entries(new_data, &[name.as_str(), CURRENT, NEXT_CURRENT])?;
    let _ = fs::remove_dir(generation);
    files.retain(|path| path != generation);
    files.extend(known_entries(generation, &GENERATION_FILES)?);
    for file in files {
        fs::remove_file(file).map_err(storage)?;
    }
    for folder in [generation, new_data] {
        match fs::remove_dir(folder) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(storage(error)),
            _ => {}
        }
    }
    Ok(())
}

/// The entries of a private folder, none when there is no such folder.
///
/// # Errors
///
/// [`StoreError::Storage`] when the folder is not private or has an entry with a name that is not in
/// `names`.
fn known_entries(folder: &Path, names: &[&str]) -> Result<Vec<PathBuf>, StoreError> {
    match open_private(folder, PrivateKind::Folder) {
        Err(NotPrivate::Missing) => return Ok(Vec::new()),
        Err(_) => return Err(StoreError::Storage),
        Ok(_) => {}
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder).map_err(storage)? {
        let entry = entry.map_err(storage)?;
        if !names.iter().any(|name| entry.file_name() == *name) {
            return Err(StoreError::Storage);
        }
        entries.push(entry.path());
    }
    Ok(entries)
}

/// Makes an empty private file where nothing is.
///
/// # Errors
///
/// [`StoreError::Exists`] when anything is there, [`StoreError::NotPrivate`] when the new file took
/// over an access list, else [`StoreError::Storage`].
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
    check_private(&file, PrivateKind::File).map_err(|_| StoreError::NotPrivate)?;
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
