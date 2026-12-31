//! The files of a vault: the folder with its key file and `CURRENT`, and the encrypted database
//! (ADR 0013, ADR 0016, SA 5.3). Values pass through here sealed; this crate never sees one in
//! the clear.
#![forbid(unsafe_code)]

mod database;
mod folder;
mod tables;

pub use folder::{OpenVault, Place, create, open};
pub use tables::{CreatedBy, NewRecord, NextVersion, Origin, Store, StoredVersion, VaultRow};

/// Why the store refused. No variant holds a path, an SQL text or a byte of a file. The numbers of
/// the state reasons are those of ADR 0060.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The place already holds a vault, or what an interrupted setup left.
    Exists,
    /// Nothing of a vault is there.
    NotFound,
    /// Something of a vault is there, but an entry is missing, cannot be read, or has another owner,
    /// mode, kind, link count or an access list, or `CURRENT` or the key file has other content
    /// (state reason 4). The number is the state detail: which check of the key file failed, else 0.
    DataMissing(u32),
    /// The database does not open with the key of the key file, or it is damaged (state reason 5).
    /// SQLCipher cannot tell these two apart.
    Damaged,
    /// The database is intact and has a format that this build does not know (state reason 10).
    UnknownFormat,
    /// The record has another current version than the caller expects. Nothing is saved.
    Conflict,
    /// SQLCipher is not the build that Kexat expects (state reason 11). Final for the process.
    Guard,
    /// SQLCipher did not start (state reason 13). Final for the process.
    NotStarted,
    /// A setup made a new folder or file, and another account could reach it, because the folder
    /// around it hands down an access list or a mode. The setup ended there; no vault was made.
    NotPrivate,
    /// The system refused a step of a setup, or a read or a write of the database (state reason 12).
    /// After a failed save, only a new open shows what the file holds.
    Storage,
}
