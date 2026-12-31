use std::{
    fs::{File, OpenOptions},
    io::ErrorKind,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

/// What a private path has to name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivateKind {
    /// A regular file with mode 0600 and one name.
    File,
    /// A folder with mode 0700.
    Folder,
}

/// The first check that failed, in the order of ADR 0008. It holds no path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPrivate {
    /// Nothing is there.
    Missing,
    /// The system did not open the entry, for example because it is a link or a socket, or it told
    /// nothing about it.
    Open,
    /// The entry is not a regular file, or not a folder.
    Kind,
    /// The entry belongs to another account.
    Owner,
    /// The permission bits are not exactly 0600, or 0700 for a folder.
    Mode,
    /// The file has more than one name.
    Links,
    /// The entry has an access list, or the system did not say whether it has one.
    AccessList,
}

/// Opens a file or folder for reading, and only when no other account can reach it (ADR 0008,
/// amendments of 2026-12-22 and 2026-12-30).
///
/// A link in the last part of the path is not followed, unless a slash comes after it, so the path
/// ends without one. Every check looks at the open entry and not at the path again, so nobody can
/// swap the entry between a check and the read.
///
/// # Errors
///
/// The first check that fails, in the order of [`NotPrivate`].
pub fn open_private(path: &Path, kind: PrivateKind) -> Result<File, NotPrivate> {
    // Without `O_NONBLOCK` a FIFO would hold the open until somebody writes to it.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => NotPrivate::Missing,
            _ => NotPrivate::Open,
        })?;
    check_private(&file, kind)?;
    Ok(file)
}

/// Makes the checks of [`open_private`] on an entry that is open already: a new file gets them before
/// its first byte, because it can take over an access list from its folder.
///
/// # Errors
///
/// The first check that fails, in the order of [`NotPrivate`], and never [`NotPrivate::Missing`].
pub fn check_private(file: &File, kind: PrivateKind) -> Result<(), NotPrivate> {
    let facts = file.metadata().map_err(|_| NotPrivate::Open)?;
    let (is_of_kind, mode) = match kind {
        PrivateKind::File => (facts.is_file(), 0o600),
        PrivateKind::Folder => (facts.is_dir(), 0o700),
    };
    if !is_of_kind {
        return Err(NotPrivate::Kind);
    }
    if facts.uid() != own_account() {
        return Err(NotPrivate::Owner);
    }
    if facts.mode() & 0o7777 != mode {
        return Err(NotPrivate::Mode);
    }
    if kind == PrivateKind::File && facts.nlink() != 1 {
        return Err(NotPrivate::Links);
    }
    #[cfg(target_os = "macos")]
    no_access_list(file)?;
    Ok(())
}

/// The effective user id of this process.
fn own_account() -> u32 {
    #[expect(
        unsafe_code,
        reason = "the own user id comes only from the system call"
    )]
    // SAFETY: the call takes nothing, changes nothing and cannot fail.
    unsafe {
        libc::geteuid()
    }
}

/// Refuses an entry that has an access list, an empty one too: such a list can let another account
/// in whatever the mode says (ADR 0008, amendment of 2026-12-30). Linux has no such list, and there
/// the exact mode leaves a POSIX list without effect.
///
/// # Errors
///
/// [`NotPrivate::AccessList`] when there is a list or that is not known.
#[cfg(target_os = "macos")]
fn no_access_list(file: &File) -> Result<(), NotPrivate> {
    use std::{
        ffi::{c_int, c_uint, c_void},
        os::fd::AsRawFd,
    };

    /// The one type of list that macOS has, from `sys/acl.h`.
    const ACL_TYPE_EXTENDED: c_uint = 0x100;

    #[expect(
        unsafe_code,
        reason = "neither the standard library nor `libc` has the two functions"
    )]
    // SAFETY: the names and types are those of `sys/acl.h`, where a list is an opaque pointer.
    unsafe extern "C" {
        fn acl_get_fd_np(descriptor: c_int, list_type: c_uint) -> *mut c_void;
        fn acl_free(list: *mut c_void) -> c_int;
    }

    #[expect(
        unsafe_code,
        reason = "the list can only be read through the system call"
    )]
    // SAFETY: the descriptor is open as long as `file` is borrowed. The call only reads from it.
    let list = unsafe { acl_get_fd_np(file.as_raw_fd(), ACL_TYPE_EXTENDED) };
    if list.is_null() {
        // The error number says whether there is no list or whether the read failed.
        return match std::io::Error::last_os_error().kind() {
            ErrorKind::NotFound => Ok(()),
            _ => Err(NotPrivate::AccessList),
        };
    }
    #[expect(
        unsafe_code,
        reason = "the list goes back only through the system call"
    )]
    // SAFETY: `list` came from the call above, is not null, and nothing uses it after this.
    let _ = unsafe { acl_free(list) };
    Err(NotPrivate::AccessList)
}
