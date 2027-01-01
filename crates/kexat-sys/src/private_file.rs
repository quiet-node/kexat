use std::{
    fs::{File, Metadata, OpenOptions, symlink_metadata},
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

impl PrivateKind {
    /// Whether an entry with these facts is of this kind. A link is of neither.
    fn fits(self, facts: &Metadata) -> bool {
        match self {
            Self::File => facts.is_file(),
            Self::Folder => facts.is_dir(),
        }
    }
}

/// The first check that failed, in the order of ADR 0008, or an error that left the checks undone. It
/// holds no path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPrivate {
    /// Nothing is there.
    Missing,
    /// The system does not open the entry because of what it is, for example a link or a socket, or it
    /// denies the permission.
    Open,
    /// Another error of the system at the open or at the first look at the open entry, for example too
    /// many open files. It is no refusal, since nothing is known of the entry (ADR 0016, amendment of
    /// 2026-12-30 on the file `CURRENT`).
    Unreadable,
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
        .map_err(|error| why_not_open(path, kind, error.kind()))?;
    check_private(&file, kind)?;
    Ok(file)
}

/// Why an open failed: because of the entry itself, or for another reason. The error numbers for a link
/// and a socket differ between systems, so the kind of the entry decides (ADR 0045, amendment of
/// 2026-12-30 on opening a private file). This second look at the path only names the error: the entry
/// stays closed.
fn why_not_open(path: &Path, kind: PrivateKind, error: ErrorKind) -> NotPrivate {
    match error {
        ErrorKind::NotFound => NotPrivate::Missing,
        ErrorKind::PermissionDenied => NotPrivate::Open,
        _ => match symlink_metadata(path) {
            Ok(facts) if !kind.fits(&facts) => NotPrivate::Open,
            _ => NotPrivate::Unreadable,
        },
    }
}

/// Makes the checks of [`open_private`] on an entry that is open already: a new file gets them before
/// its first byte, because it can take over an access list from its folder.
///
/// # Errors
///
/// The first check that fails, in the order of [`NotPrivate`], and never [`NotPrivate::Missing`] or
/// [`NotPrivate::Open`].
pub fn check_private(file: &File, kind: PrivateKind) -> Result<(), NotPrivate> {
    let facts = file.metadata().map_err(|_| NotPrivate::Unreadable)?;
    if !kind.fits(&facts) {
        return Err(NotPrivate::Kind);
    }
    if !belongs_to_me(&facts) {
        return Err(NotPrivate::Owner);
    }
    let mode = match kind {
        PrivateKind::File => 0o600,
        PrivateKind::Folder => 0o700,
    };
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

/// Whether the entry with these facts belongs to the effective user of this process. Under `sudo` that is
/// root, and not the person who typed it.
pub fn belongs_to_me(facts: &Metadata) -> bool {
    facts.uid() == own_account()
}

/// The effective user id of this process.
pub(crate) fn own_account() -> u32 {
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
/// the exact mode leaves a POSIX list without effect. That amendment also states when macOS gives the
/// answer for no list although there is one: for a long list, when it runs out of memory.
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
        return means_no_list(&std::io::Error::last_os_error());
    }
    #[expect(
        unsafe_code,
        reason = "the list goes back only through the system call"
    )]
    // SAFETY: `list` came from the call above, is not null, and nothing uses it after this.
    let _ = unsafe { acl_free(list) };
    Err(NotPrivate::AccessList)
}

/// Whether the error of the read says that the entry has no access list. Only `ENOENT` does: after
/// any other error it is not known, and the entry is refused.
///
/// # Errors
///
/// [`NotPrivate::AccessList`] for every other error.
#[cfg(any(target_os = "macos", test))]
fn means_no_list(error: &std::io::Error) -> Result<(), NotPrivate> {
    if error.raw_os_error() == Some(libc::ENOENT) {
        Ok(())
    } else {
        Err(NotPrivate::AccessList)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Error;

    use super::*;

    #[test]
    fn a_failed_read_of_the_access_list_is_a_refusal() {
        for number in 0..=200 {
            let result = means_no_list(&Error::from_raw_os_error(number));
            assert_eq!(result.is_ok(), number == libc::ENOENT, "{number}");
        }
        let without_number = Error::from(ErrorKind::NotFound);
        assert_eq!(means_no_list(&without_number), Err(NotPrivate::AccessList));
    }
}
