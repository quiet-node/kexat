//! The files of a vault: the folder with its key file, and the encrypted database (ADR 0013,
//! ADR 0016).
#![forbid(unsafe_code)]

mod database;
mod folder;
mod tables;

pub use folder::{OpenVault, create, open};
pub use tables::{Store, VaultRow};

/// Why the store refused. No variant holds a path, an SQL text or a byte of a file. The numbers of
/// the state reasons are those of ADR 0060.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The name of the vault is taken, by a vault or by anything else.
    Exists,
    /// Nothing has the name of the vault.
    NotFound,
    /// The folder or a file of the vault has another owner, kind, mode or link count than it must, or
    /// an access list, or it is a link, or the system denied its open. In a setup it was new, and the
    /// folder around it hands down an access list or a mode: no vault was made.
    NotPrivate,
    /// The key file is missing or damaged, or the database is missing (state reason 4). The number is
    /// the state detail: 0 when one of the two files is missing, else which check of the key file
    /// failed, and 12 when the two files name different vaults.
    DataMissing(u32),
    /// The database does not open with the key of the key file, or it is damaged (state reason 5).
    /// SQLCipher cannot tell these two apart.
    Damaged,
    /// The database is intact and has a format that this build does not know (state reason 10).
    UnknownFormat,
    /// SQLCipher is not the build that Kexat expects (state reason 11). Final for the process.
    Guard,
    /// SQLCipher did not start (state reason 13). Final for the process.
    NotStarted,
    /// The system refused a step of a setup, or a read or a write of the database (state reason 12).
    /// After a failed write, only a new open shows what the file holds.
    Storage,
}
