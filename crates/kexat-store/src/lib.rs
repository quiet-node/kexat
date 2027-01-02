//! The files of a vault: the folder with its key file, and the encrypted database (ADR 0013,
//! ADR 0016).
#![forbid(unsafe_code)]

mod database;
mod folder;
mod login;
mod tables;

pub use folder::{DATABASE, KEY_FILE, OpenVault, create, look, open};
pub use kexat_types::ItemId;
pub use login::{Edited, FoundLogin, LoginEntry};
pub use tables::{Store, VaultRow};

/// Why the store refused. No variant holds a path, an SQL text or a byte of a file. The numbers of
/// the state reasons are those of ADR 0060.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The name of the vault is taken, by a vault or by anything else.
    Exists,
    /// A saved login has this name and this username, both byte for byte. Nothing was saved.
    LoginExists,
    /// Nothing has the name of the vault.
    NotFound,
    /// The vault folder, the database or a file of SQLite beside it has another owner, kind, mode
    /// or link count than it must, or an access list, or it is a link, or the system denied its
    /// open. In a setup it means that a new entry did not get exactly the private mode, or got an
    /// access list, for example from the umask of the process or from the folder around the vault:
    /// no vault was made.
    NotPrivate,
    /// A setup found an entry with the name of the vault and `.new` at its end that is neither an
    /// empty folder nor a private one with only private files that a setup names so. It stays as it
    /// is. No setup works until the owner has looked at that entry and moved it away.
    Leftover,
    /// The key file is missing or refused, or the database is missing (state reason 4). The number
    /// is the state detail: 0 when one of the two files is missing, 1 to 6 when the key file cannot
    /// be read or is not private, 7 to 11 when its bytes are wrong, and 12 when the two files name
    /// different vaults.
    DataMissing(u32),
    /// The encrypted master key in the key file did not open: the password is wrong, or the file is
    /// damaged. Nobody can tell which (ADR 0008, amendment of 2027-01-01, point 7). Nothing was read
    /// from the database and nothing was changed, and the next try with the right password works.
    KeyNotOpened,
    /// The database does not open with the key that comes from the key file, it is damaged, or a
    /// rollback journal lies beside it (state reason 5). SQLCipher cannot tell the first two apart.
    Damaged,
    /// The database is intact and has a format that this build does not know (state reason 10).
    UnknownFormat,
    /// SQLCipher is not the build that Kexat expects, or a check of it failed (state reason 11).
    /// The next call checks again.
    Guard,
    /// SQLCipher did not start (state reason 13). Final for the process.
    NotStarted,
    /// The system refused a step of a setup, or a read or a write of the database (state reason
    /// 12). After a failed write, only a new open shows what the file holds.
    Storage,
}
