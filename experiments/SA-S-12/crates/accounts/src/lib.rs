//! The one decoder of `.accounts`, the file that says which uid each program of Kexat runs under
//! (ADR 0036, amendment of 2026-12-22, Proposed).

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, Read};
use std::num::NonZeroU32;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

/// The largest file that is read.
const MAX_BYTES: usize = 1_024;

/// The role words, in the only order that the file may have them.
const ROLES: [&str; 3] = ["core", "helper", "courier"];

/// The groups of a `GeneratedUID`, in digits.
const GUID_GROUPS: [usize; 5] = [8, 4, 4, 4, 12];

/// The uids that this experiment needs from the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Accounts {
    /// The uid of the core.
    pub core: NonZeroU32,
    /// The uid of the courier.
    pub courier: NonZeroU32,
}

/// Why there are no uids.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountsError {
    /// The file or a folder above it could not be opened or read.
    Read(io::ErrorKind),
    /// The file or a folder above it is a link, has another owner than root, or can be written by
    /// others.
    Unsafe,
    /// The content breaks a rule of the format.
    Malformed,
}

/// Reads and decodes the file at `path`, an absolute path.
///
/// Access control entries are not checked: SA/S-12 does not measure them, and the product must.
///
/// # Errors
///
/// Returns the first check that failed. There is no fallback.
pub fn read(path: &Path) -> Result<Accounts, AccountsError> {
    for folder in path.ancestors().skip(1) {
        let folder = fs::symlink_metadata(folder).map_err(failed)?;
        if !folder.is_dir() || !only_root_writes(&folder) {
            return Err(AccountsError::Unsafe);
        }
    }
    // Without O_NONBLOCK the open would wait for a writer if the path were a named pipe.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(failed)?;
    let found = file.metadata().map_err(failed)?;
    if !found.is_file() || !only_root_writes(&found) {
        return Err(AccountsError::Unsafe);
    }
    let mut bytes = Vec::with_capacity(MAX_BYTES + 1);
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    decode(&bytes)
}

/// Decodes the content of the file.
///
/// # Errors
///
/// Returns [`AccountsError::Malformed`] when a role is missing, repeated, unknown or out of order,
/// when two roles share a name, a `GeneratedUID` or a uid, or for any other byte.
pub fn decode(bytes: &[u8]) -> Result<Accounts, AccountsError> {
    let malformed = AccountsError::Malformed;
    if bytes.len() > MAX_BYTES {
        return Err(malformed);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| malformed)?;
    let text = text.strip_suffix('\n').ok_or(malformed)?;

    let mut roles = ROLES.iter();
    let mut lines: Vec<Line<'_>> = Vec::with_capacity(ROLES.len());
    for text in text.split('\n') {
        let line = Line::decode(text).ok_or(malformed)?;
        // `find` moves past every role it skips, so a repeated or misplaced role is not found.
        roles.find(|role| **role == line.role).ok_or(malformed)?;
        if lines.iter().any(|other| other.clashes(&line)) {
            return Err(malformed);
        }
        lines.push(line);
    }
    let uid = |role| {
        lines
            .iter()
            .find(|line| line.role == role)
            .map(|line| line.uid)
            .ok_or(malformed)
    };
    Ok(Accounts {
        core: uid("core")?,
        courier: uid("courier")?,
    })
}

struct Line<'a> {
    role: &'a str,
    name: &'a str,
    guid: &'a str,
    uid: NonZeroU32,
}

impl<'a> Line<'a> {
    fn decode(text: &'a str) -> Option<Self> {
        let mut fields = text.split(' ');
        let line = Self {
            role: fields.next()?,
            name: fields.next().filter(|name| is_name(name))?,
            guid: fields.next().filter(|guid| is_guid(guid))?,
            uid: fields.next().and_then(uid)?,
        };
        fields.next().is_none().then_some(line)
    }

    fn clashes(&self, other: &Self) -> bool {
        self.name == other.name || self.guid == other.guid || self.uid == other.uid
    }
}

/// An underscore, a lowercase letter, then at most 29 lowercase letters, digits or hyphens.
fn is_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= 31
        && bytes.next() == Some(b'_')
        && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn is_guid(guid: &str) -> bool {
    guid.split('-').map(str::len).eq(GUID_GROUPS)
        && guid
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'A'..=b'F' | b'-'))
}

/// 450 to 499 in decimal. Three digits leave no room for a leading zero or a sign.
fn uid(text: &str) -> Option<NonZeroU32> {
    if text.len() != 3 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let uid = text.parse().ok()?;
    if !(450..=499).contains(&uid) {
        return None;
    }
    NonZeroU32::new(uid)
}

fn only_root_writes(found: &Metadata) -> bool {
    found.uid() == 0 && found.mode() & 0o022 == 0
}

fn failed(error: io::Error) -> AccountsError {
    AccountsError::Read(error.kind())
}
