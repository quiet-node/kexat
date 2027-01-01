//! What `open_private` says when the process may open no more files. This is a program of its own,
//! because the limit holds for the whole process.
#![cfg(test)]

use std::{
    fs,
    os::unix::fs::{OpenOptionsExt, symlink},
};

use kexat_sys::{NotPrivate, PrivateKind, open_private};

/// A good file and a good folder are read errors and no refusals, a link stays a refusal, and none of
/// them opens.
#[test]
fn too_many_open_files_is_a_read_error() {
    let name = format!("kexat-no-descriptors-{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let (file, link) = (folder.join("file"), folder.join("link"));
    fs::create_dir(&folder).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)
        .unwrap();
    symlink(&file, &link).unwrap();
    assert!(open_private(&file, PrivateKind::File).is_ok());

    limit_open_files(0);
    let results = [
        open_private(&file, PrivateKind::File).err(),
        open_private(&folder, PrivateKind::Folder).err(),
        open_private(&link, PrivateKind::File).err(),
    ];
    // Enough to remove the folder.
    limit_open_files(64);
    fs::remove_dir_all(&folder).unwrap();

    let unreadable = Some(NotPrivate::Unreadable);
    assert_eq!(results, [unreadable, unreadable, Some(NotPrivate::Open)]);
}

/// Sets how many files this process may have open, and leaves the upper bound of that limit as it is.
#[expect(
    unsafe_code,
    reason = "the limit can only be read and set through the system calls"
)]
fn limit_open_files(count: libc::rlim_t) {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `limit` is a valid `rlimit`, and the call only writes to it.
    let result = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut limit) };
    assert_eq!(result, 0);
    limit.rlim_cur = count;
    // SAFETY: `limit` is a valid `rlimit`, and the call only reads it.
    let result = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const limit) };
    assert_eq!(result, 0);
}
