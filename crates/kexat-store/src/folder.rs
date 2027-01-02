//! The folder of a vault and the order in which a new one is written (ADR 0016, amendment of
//! 2027-01-01). A new vault is built in a folder beside it and gets its name as the last step, so a
//! vault exists exactly when something has its name. Nothing here repairs or deletes anything under
//! that name.

use std::{
    borrow::Borrow,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use kexat_crypto::{
    KeyFileHeader, WrappingKey, derive_database_key, derive_password_key, derive_wrapping_key,
    fill_random, open_master_key, seal_master_key,
};
use kexat_files::{
    KEY_FILE_LENGTH, KeyFile, KeyFileError, SEALED_MASTER_KEY_LENGTH, encode_header,
};
use kexat_sys::{NotPrivate, PrivateKind, SecretBuf, check_private, open_private};
use kexat_types::{KEY_LENGTH, KeyEpoch, MasterKey, MasterPassword, VaultId};

use crate::{
    StoreError,
    database::{self, Database},
    tables::{Store, VaultRow},
};

/// The name of the key file in the folder of a vault.
pub const KEY_FILE: &str = "vault.key";
/// The name of the database file in the folder of a vault.
pub const DATABASE: &str = "vault.db";
/// The rollback journal of SQLite. It is there only while a setup makes the database.
const JOURNAL: &str = "vault.db-journal";
/// The write-ahead log of SQLite, which holds a change until it is in the database file.
const LOG: &str = "vault.db-wal";
/// The index of the log. SQLite writes it anew at each open.
const INDEX: &str = "vault.db-shm";
/// All files that a setup can leave.
const SETUP_FILES: [&str; 5] = [KEY_FILE, DATABASE, JOURNAL, LOG, INDEX];
/// What the folder in which a setup builds a vault has after the name of the vault.
const SETUP_END: &str = ".new";

/// One byte more than a good key file has, so that a longer one is noticed without reading it all.
const KEY_FILE_READ: usize = KEY_FILE_LENGTH + 1;

/// A vault after its open.
pub struct OpenVault {
    /// The database.
    pub store: Store,
    /// The master key, 32 bytes. The key file holds it encrypted.
    pub master_key: SecretBuf,
}

/// Makes a new, empty vault with a random id and a random master key. `folder` is the absolute path
/// of the vault folder, and the folder around it exists. `Ok` means that the vault is on the disk
/// and has been opened from there once. Links above the vault folder are followed.
///
/// The password is the first `length` bytes of its buffer, which is wiped as soon as Argon2id has run
/// for the last time or a step before that fails (ADR 0008, amendment of 2027-01-01, point 9).
///
/// It leaves a whole vault or none, also after an error and when the process is killed: what such
/// an end leaves is in the folder `<name>.new` beside the vault, and the next call removes it.
/// After a whole vault, only the last flush can have failed, and [`open`] does it again.
///
/// The call cannot know who made `<name>.new`. It removes an empty folder there, and a private one
/// that holds only private files with names that a setup uses. So a whole vault that somebody has
/// moved there by hand is deleted too.
///
/// The caller makes sure that no two calls for one folder run at once: the second one would remove
/// what the first one is building.
///
/// # Errors
///
/// [`StoreError::Exists`] when anything has the name of the vault, a link to nothing included. It
/// stays as it is. [`StoreError::NotPrivate`] when a new entry did not get exactly the private
/// mode, or got an access list, for example from the umask of the process or from the folder around
/// the vault: a new call works once the cause is gone. [`StoreError::Leftover`] when `<name>.new`
/// is anything else than the two folders above: it stays as it is. [`StoreError::Storage`] when
/// `folder` is no path that [`open`] takes, the password is none, the system refuses a step, or the new
/// vault does not open from the disk. [`StoreError::Guard`] and [`StoreError::NotStarted`] when SQLCipher
/// fails its check or its start, at that open too. Else as [`look`].
pub fn create(folder: &Path, password: SecretBuf, length: usize) -> Result<(), StoreError> {
    create_as(folder, password, length, &database::BUILD)
}

/// [`create`] with the build of SQLCipher to expect. A refused build leaves nothing on the disk (ADR
/// 0013, amendment of 2026-12-28, point 5).
///
/// # Errors
///
/// As [`create`].
fn create_as(
    folder: &Path,
    password: SecretBuf,
    length: usize,
    build: &database::Build,
) -> Result<(), StoreError> {
    // Before any key is in use (ADR 0013, amendment of 2026-12-26 "a failed first start of
    // SQLCipher is final", point 1).
    database::start_as(build)?;
    let (parent, folder) = locate(folder).map_err(storage)?;
    is_free(&folder)?;
    // Before anything is made: a folder that lets this account write but not read would take the
    // vault and then refuse the flush at the end.
    let parent = File::open(parent).map_err(storage)?;
    let mut setup = folder.clone().into_os_string();
    setup.push(SETUP_END);
    let setup = PathBuf::from(setup);
    remove_leftover(&setup)?;
    new_folder(&setup)?;

    let vault_id = VaultId::from_bytes(random_id()?).map_err(|_| StoreError::Storage)?;
    let mut master_key = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
    fill_random(master_key.expose_mut()).map_err(|_| StoreError::Storage)?;
    let key_path = setup.join(KEY_FILE);
    let key_file = seal_key_file(vault_id, &master_key, &password, length)?;
    write_new(&key_path, &key_file)?;
    flush(&key_path, PrivateKind::File)?;
    step();

    let database_key = derive_key(&master_key, vault_id)?;
    drop(master_key);
    let database = Database::create(&setup.join(DATABASE), &database_key)?;
    drop(database_key);
    step();
    let row = VaultRow {
        vault_id,
        key_epoch: KeyEpoch::FIRST,
    };
    let store = Store::create(database, row)?;
    step();
    // The close moves the write-ahead log into the database file.
    store.close()?;
    step();

    // Every file that is there, so also a log that the close could not move.
    for entry in fs::read_dir(&setup).map_err(storage)? {
        flush(&entry.map_err(storage)?.path(), PrivateKind::File)?;
    }
    flush(&setup, PrivateKind::Folder)?;
    step();

    // The key in memory proves nothing about the file, so the new vault has to open from the disk
    // before it counts (ADR 0008, amendment of 2026-12-22, "Writing"). It closes before the rename,
    // because SQLite keeps the path that a database was opened with. An error here is one of the storage,
    // also a key that does not open (amendment of 2027-01-01, point 5). Only a failure of SQLCipher keeps
    // its name: it is final for `kexatd` (ADR 0060, amendment of 2027-01-01 on the master password, point
    // 6), and the next check in this process can pass.
    open_files(&setup, password, length)
        .and_then(|opened| opened.store.close())
        .map_err(|error| match error {
            StoreError::Guard | StoreError::NotStarted => error,
            _ => StoreError::Storage,
        })?;
    step();

    // The rename replaces an empty folder without a word, and it fails on every other entry. The
    // standard library has no rename that never replaces. So only an empty folder that appears
    // after this second look can go, and it holds nothing to lose.
    is_free(&folder)?;
    fs::rename(&setup, &folder).map_err(storage)?;
    step();
    parent.sync_all().map_err(storage)
}

/// Looks for a vault in `folder`, an absolute path as in [`create`]. `Ok` means that one is there and
/// closed, not that it is in good order: this reads no secret and runs no Argon2id. The checks run in
/// the order of ADR 0060, amendment "the master password in the messages of 0.0.1", point 4.
///
/// The process has no vault in this folder open meanwhile, as in [`open`].
///
/// # Errors
///
/// As [`open`], without [`StoreError::KeyNotOpened`] and the number 12. [`StoreError::Damaged`] stands
/// for a rollback journal beside the database alone.
pub fn look(folder: &Path) -> Result<(), StoreError> {
    let (_, folder) = find(folder)?;
    read_key_file(&folder.join(KEY_FILE), &mut [0; KEY_FILE_READ])?;
    check_database(&folder)
}

/// Opens the vault in `folder`, an absolute path as in [`create`], with a password as there. It never
/// makes a missing or damaged file good. The changes that a killed process left in the write-ahead log
/// stay there until the next save or [`Store::close`], and a vault that is refused keeps its log and
/// its database as they are.
///
/// A process opens a vault once at a time: SQLite loses its locks on a file when another handle to
/// that file closes, and every open makes such a handle for its checks.
///
/// # Errors
///
/// [`StoreError::NotFound`] when nothing has the name of the vault. [`StoreError::NotPrivate`] when
/// the folder, the database or a file of SQLite fails a check that the text of that error names.
/// [`StoreError::DataMissing`] with a number: 0 when the key file or the database is missing, 1 to
/// 11 for the check that the key file fails, and 12 when the two files name different vaults.
/// [`StoreError::KeyNotOpened`] when the key file does not open with the password, before any look at
/// the database. [`StoreError::Storage`] when `folder` is not absolute, has no name at its end or a
/// name that ends in `.new`, the password is none, and when the system refuses a step. Else the error
/// of the database, of which [`StoreError::Damaged`] stands for a damaged one and for a wrong key.
pub fn open(folder: &Path, password: SecretBuf, length: usize) -> Result<OpenVault, StoreError> {
    let (parent, folder) = find(folder)?;
    // The vault got its name by a rename, and only the flush of the folder around it keeps that
    // name through a power cut (ADR 0016, amendment of 2027-01-01, point 2). It is repeated here
    // because the setup can have been killed before its own.
    File::open(parent)
        .and_then(|parent| parent.sync_all())
        .map_err(storage)?;
    open_files(&folder, password, length)
}

/// Starts SQLCipher and finds the private folder of a vault. Gives back what [`locate`] does.
///
/// # Errors
///
/// As [`look`], without those of the files.
fn find(folder: &Path) -> Result<(PathBuf, PathBuf), StoreError> {
    // Before any key is read, as in `create`.
    database::start()?;
    let (parent, folder) = locate(folder).map_err(|error| match error.kind() {
        ErrorKind::NotFound => StoreError::NotFound,
        _ => StoreError::Storage,
    })?;
    private(&folder, PrivateKind::Folder)?.ok_or(StoreError::NotFound)?;
    Ok((parent, folder))
}

/// Opens the files of a vault whose folder is private: the key file, then the database with the key
/// derived from it, then the comparison of the two vault ids (ADR 0008, amendment of 2027-01-01).
///
/// # Errors
///
/// As [`open`], but never [`StoreError::NotFound`].
fn open_files(folder: &Path, password: SecretBuf, length: usize) -> Result<OpenVault, StoreError> {
    let mut bytes = [0; KEY_FILE_READ];
    let key_file = read_key_file(&folder.join(KEY_FILE), &mut bytes)?;
    let master_key = open_key_file(&key_file, password, length)?;
    open_database(folder, key_file.vault_id, master_key)
}

/// Checks the database and the files of SQLite beside it, without a key.
///
/// # Errors
///
/// Those of [`look`] about these files.
fn check_database(folder: &Path) -> Result<(), StoreError> {
    // These checks close each file again before SQLite opens it: SQLite loses its locks on a file
    // when another handle to that file closes.
    private(&folder.join(DATABASE), PrivateKind::File)?.ok_or(StoreError::DataMissing(0))?;
    for name in [LOG, INDEX] {
        private(&folder.join(name), PrivateKind::File)?;
    }
    // SQLite would write the pages of a journal into the database before any check. A finished
    // vault has none, because its setup left the mode that uses one.
    if private(&folder.join(JOURNAL), PrivateKind::File)?.is_some() {
        return Err(StoreError::Damaged);
    }
    Ok(())
}

/// Opens the database of a vault with its master key, and compares the two vault ids.
///
/// # Errors
///
/// As [`open_files`], without those of the key file.
fn open_database(
    folder: &Path,
    vault_id: VaultId,
    master_key: SecretBuf,
) -> Result<OpenVault, StoreError> {
    // Here and not before Argon2id, whose time is enough to put another file there.
    check_database(folder)?;
    let key = derive_key(&master_key, vault_id)?;
    let store = Store::open(Database::open(&folder.join(DATABASE), &key)?)?;
    if store.vault()?.vault_id != vault_id {
        return Err(StoreError::DataMissing(12));
    }
    // The last step, because it reads the whole database.
    store.database.check_file()?;
    Ok(OpenVault { store, master_key })
}

/// Takes the path of a vault folder apart, and gives back the folder around it without a link in
/// its path and the vault folder in there, without a slash at its end.
///
/// SQLite refuses a database behind a link, also one far above the vault. Only the folder around
/// the vault loses its links, so a vault folder that is itself a link is still refused, and with a
/// slash at the end too, where the system would follow it.
///
/// A name that ends in `.new` belongs to a setup, which would delete such a vault as its own
/// leftover. The file system of a Mac can take two names that differ in case for one, so the case
/// does not count.
///
/// # Errors
///
/// [`ErrorKind::InvalidInput`] when the path is not absolute, has no name at its end or one that
/// ends in `.new`, else the error of the system, [`ErrorKind::NotFound`] when there is no folder
/// around the vault.
fn locate(folder: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let (true, Some(parent), Some(name)) =
        (folder.is_absolute(), folder.parent(), folder.file_name())
    else {
        return Err(ErrorKind::InvalidInput.into());
    };
    let name_bytes = name.as_encoded_bytes().to_ascii_lowercase();
    if name_bytes.ends_with(SETUP_END.as_bytes()) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let parent = parent.canonicalize()?;
    let folder = parent.join(name);
    Ok((parent, folder))
}

/// Looks whether a new vault can take this name.
///
/// # Errors
///
/// [`StoreError::Exists`] when anything has it, a link to nothing included, and
/// [`StoreError::Storage`] when the system does not say.
fn is_free(folder: &Path) -> Result<(), StoreError> {
    match folder.symlink_metadata() {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(storage(error)),
        Ok(_) => Err(StoreError::Exists),
    }
}

/// The bytes of a new id. The type of the id still has to refuse 16 zero bytes.
///
/// # Errors
///
/// [`StoreError::Storage`] when the system gives no random bytes.
pub(crate) fn random_id() -> Result<[u8; 16], StoreError> {
    let mut id = [0; 16];
    fill_random(&mut id).map_err(|_| StoreError::Storage)?;
    Ok(id)
}

/// Derives the key of the database, in a buffer that is wiped.
///
/// # Errors
///
/// [`StoreError::Storage`] when there is no buffer or no key.
fn derive_key(master_key: &SecretBuf, vault_id: VaultId) -> Result<SecretBuf, StoreError> {
    let mut key = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
    let output = <&mut [u8; KEY_LENGTH]>::try_from(key.expose_mut());
    derive_database_key(
        &borrowed(master_key)?,
        vault_id,
        output.map_err(|_| StoreError::Storage)?,
    )
    .map_err(|_| StoreError::Storage)?;
    Ok(key)
}

/// Encrypts the master key with the password, a new salt and a new nonce. Gives back the whole key file,
/// in which nothing is secret.
///
/// # Errors
///
/// [`StoreError::Storage`] when the system gives no random bytes, or as [`wrapping_key`].
fn seal_key_file(
    vault_id: VaultId,
    master_key: &SecretBuf,
    password: &SecretBuf,
    length: usize,
) -> Result<Vec<u8>, StoreError> {
    let (mut salt, mut nonce) = ([0; 16], [0; 24]);
    fill_random(&mut salt).map_err(|_| StoreError::Storage)?;
    fill_random(&mut nonce).map_err(|_| StoreError::Storage)?;
    let header = encode_header(vault_id, &salt, &nonce).map_err(|_| StoreError::Storage)?;
    let mut sealed = SecretBuf::new(SEALED_MASTER_KEY_LENGTH).map_err(|_| StoreError::Storage)?;
    let buffer: &mut [u8; SEALED_MASTER_KEY_LENGTH] = array(&mut sealed)?;
    let plaintext = buffer.first_chunk_mut::<KEY_LENGTH>();
    plaintext
        .ok_or(StoreError::Storage)?
        .copy_from_slice(borrowed(master_key)?.expose());
    let mut key_memory = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
    let key = wrapping_key(vault_id, &salt, password, length, &mut key_memory)?;
    seal_master_key(&key, &nonce, &KeyFileHeader(&header), buffer)
        .map_err(|_| StoreError::Storage)?;
    drop(key_memory);
    Ok([&header[..], sealed.expose()].concat())
}

/// Opens the master key in a key file with the password, into a buffer that is wiped.
///
/// # Errors
///
/// [`StoreError::KeyNotOpened`] when the tag is wrong, else as [`wrapping_key`].
fn open_key_file(
    key_file: &KeyFile<'_>,
    password: SecretBuf,
    length: usize,
) -> Result<SecretBuf, StoreError> {
    let mut master_key = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
    let mut buffer = SecretBuf::new(SEALED_MASTER_KEY_LENGTH).map_err(|_| StoreError::Storage)?;
    buffer
        .expose_mut()
        .copy_from_slice(key_file.sealed_master_key);
    let (vault_id, salt) = (key_file.vault_id, key_file.salt);
    let mut key_memory = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
    let key = wrapping_key(vault_id, salt, password, length, &mut key_memory)?;
    let (nonce, header) = (key_file.nonce, KeyFileHeader(key_file.header));
    let opened = open_master_key(&key, nonce, &header, array(&mut buffer)?)
        .map_err(|_| StoreError::KeyNotOpened)?;
    drop(key_memory);
    master_key.expose_mut().copy_from_slice(opened.expose());
    Ok(master_key)
}

/// Derives the key that encrypts the master key into `memory`, which has [`KEY_LENGTH`] bytes: Argon2id,
/// then HKDF. An owned password is wiped as soon as Argon2id is done. A lent one stays for the next use.
///
/// # Errors
///
/// [`StoreError::Storage`] when the password is none, the system gives no memory or a package refuses.
fn wrapping_key<'a>(
    vault_id: VaultId,
    salt: &[u8; 16],
    password: impl Borrow<SecretBuf>,
    length: usize,
    memory: &'a mut SecretBuf,
) -> Result<WrappingKey<'a>, StoreError> {
    let mut password_memory = SecretBuf::new(KEY_LENGTH).map_err(|_| StoreError::Storage)?;
    let typed = Borrow::<SecretBuf>::borrow(&password).expose();
    let typed = typed.get(..length).ok_or(StoreError::Storage)?;
    let typed = MasterPassword::new(typed).map_err(|_| StoreError::Storage)?;
    let password_key = derive_password_key(&typed, salt, array(&mut password_memory)?);
    drop(password);
    let password_key = password_key.map_err(|_| StoreError::Storage)?;
    derive_wrapping_key(&password_key, vault_id, array(memory)?).map_err(|_| StoreError::Storage)
}

/// Lends the whole buffer for writing as an array.
///
/// # Errors
///
/// [`StoreError::Storage`] when the buffer has another length.
fn array<const N: usize>(buffer: &mut SecretBuf) -> Result<&mut [u8; N], StoreError> {
    buffer
        .expose_mut()
        .try_into()
        .map_err(|_| StoreError::Storage)
}

/// Lends the master key in the type that the other crates take.
///
/// # Errors
///
/// [`StoreError::Storage`] when the buffer does not have 32 bytes.
pub(crate) fn borrowed(master_key: &SecretBuf) -> Result<MasterKey<'_>, StoreError> {
    <&[u8; KEY_LENGTH]>::try_from(master_key.expose())
        .map(MasterKey::new)
        .map_err(|_| StoreError::Storage)
}

/// Reads a key file into `bytes` and takes it apart, without a key. Nothing in it is secret.
///
/// # Errors
///
/// [`StoreError::DataMissing`] with the number that ADR 0060 ("State detail") gives the first check
/// that fails.
fn read_key_file<'b>(
    path: &Path,
    bytes: &'b mut [u8; KEY_FILE_READ],
) -> Result<KeyFile<'b>, StoreError> {
    let file = open_private(path, PrivateKind::File).map_err(|check| {
        StoreError::DataMissing(match check {
            NotPrivate::Missing => 0,
            NotPrivate::Open | NotPrivate::Unreadable => 1,
            NotPrivate::Kind => 2,
            NotPrivate::Owner => 3,
            NotPrivate::Mode => 4,
            NotPrivate::Links => 5,
            NotPrivate::AccessList => 6,
        })
    })?;
    let content = read(&file, bytes).map_err(|_| StoreError::DataMissing(1))?;
    KeyFile::decode(content).map_err(|check| {
        StoreError::DataMissing(match check {
            KeyFileError::TooShort => 7,
            KeyFileError::WrongMagic => 8,
            KeyFileError::UnknownVersion => 9,
            KeyFileError::WrongLength => 10,
            KeyFileError::ZeroVaultId => 11,
        })
    })
}

/// Reads until the file ends or the buffer is full, straight into the buffer, without another one in
/// between. Gives back the part of the buffer that was filled.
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

/// Opens an entry other than the key file, which only the own account can reach. `None` means that
/// nothing is there.
///
/// # Errors
///
/// As [`not_private`].
fn private(path: &Path, kind: PrivateKind) -> Result<Option<File>, StoreError> {
    match open_private(path, kind) {
        Ok(file) => Ok(Some(file)),
        Err(NotPrivate::Missing) => Ok(None),
        Err(check) => Err(not_private(check)),
    }
}

/// Sorts the result of a check: [`StoreError::NotPrivate`] when the entry failed it, and
/// [`StoreError::Storage`] when the system told nothing about the entry.
fn not_private(check: NotPrivate) -> StoreError {
    match check {
        NotPrivate::Missing | NotPrivate::Unreadable => StoreError::Storage,
        NotPrivate::Open
        | NotPrivate::Kind
        | NotPrivate::Owner
        | NotPrivate::Mode
        | NotPrivate::Links
        | NotPrivate::AccessList => StoreError::NotPrivate,
    }
}

/// Makes a folder with mode 0700 where nothing is, and checks it.
///
/// # Errors
///
/// [`StoreError::NotPrivate`] when the new folder got an access list or another mode, else
/// [`StoreError::Storage`].
fn new_folder(path: &Path) -> Result<(), StoreError> {
    DirBuilder::new()
        .mode(0o700)
        .create(path)
        .map_err(storage)?;
    private(path, PrivateKind::Folder)?.ok_or(StoreError::Storage)?;
    step();
    Ok(())
}

/// Removes what a setup that was cut off left, and whatever looks the same: a private folder that
/// holds only private files with the names in [`SETUP_FILES`].
///
/// An empty folder goes without the check, whoever made it, because it holds nothing to lose. A
/// folder that failed the check of [`new_folder`] is such a one: otherwise no later setup could
/// work, even when the cause is gone.
///
/// # Errors
///
/// [`StoreError::Leftover`], with nothing removed, when a folder that is not empty or an entry in
/// it is not private, when an entry has a name that no setup makes, and when `setup` is no folder.
/// [`StoreError::Storage`] when the system refuses a step.
fn remove_leftover(setup: &Path) -> Result<(), StoreError> {
    let foreign = |error: StoreError| match error {
        StoreError::NotPrivate => StoreError::Leftover,
        other => other,
    };
    // This fails when nothing is there, when it is no folder and when it is not empty. What is left
    // then goes through the checks.
    let _ = fs::remove_dir(setup);
    if private(setup, PrivateKind::Folder)
        .map_err(foreign)?
        .is_none()
    {
        return Ok(());
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(setup).map_err(storage)? {
        let entry = entry.map_err(storage)?;
        let name = entry.file_name();
        if !SETUP_FILES.iter().any(|known| name == *known) {
            return Err(StoreError::Leftover);
        }
        private(&entry.path(), PrivateKind::File).map_err(foreign)?;
        files.push(entry.path());
    }
    for file in files {
        fs::remove_file(file).map_err(storage)?;
    }
    fs::remove_dir(setup).map_err(storage)
}

/// Makes an empty private file where nothing is.
///
/// # Errors
///
/// [`StoreError::Exists`] when anything is there, [`StoreError::NotPrivate`] when the new file got
/// an access list or another mode, else [`StoreError::Storage`].
pub(crate) fn new_file(path: &Path) -> Result<(), StoreError> {
    write_new(path, &[])
}

/// Makes a private file with this content where nothing is. The checks come before the first byte
/// (ADR 0008, amendment of 2026-12-22, "Writing"). A file that fails them is removed again. The
/// content is not flushed yet.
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
        .map_err(|error| match error.kind() {
            ErrorKind::AlreadyExists => StoreError::Exists,
            _ => StoreError::Storage,
        })?;
    if let Err(check) = check_private(&file, PrivateKind::File) {
        // This call has made the file, and nothing is in it yet.
        let _ = fs::remove_file(path);
        return Err(not_private(check));
    }
    step();
    file.write_all(content).map_err(storage)?;
    step();
    Ok(())
}

/// Writes what the system still holds of a new file or folder to the disk. On macOS `sync_all` is
/// the full flush, which also empties the cache of the disk (ADR 0008, amendment of 2026-12-30).
///
/// # Errors
///
/// [`StoreError::Storage`], also when the entry is not private.
fn flush(path: &Path, kind: PrivateKind) -> Result<(), StoreError> {
    open_private(path, kind)
        .map_err(|_| StoreError::Storage)?
        .sync_all()
        .map_err(storage)
}

/// Drops an error of the system, whose text could name a path.
fn storage(_: io::Error) -> StoreError {
    StoreError::Storage
}

/// Marks the end of a step of [`create`], or of a call that saves, changes or deletes a login, where a test
/// can end it.
/// Outside the tests it is empty.
pub(crate) fn step() {
    #[cfg(test)]
    tests::step();
}

#[cfg(test)]
pub(crate) mod tests;
