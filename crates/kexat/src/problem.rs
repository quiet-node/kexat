use std::fmt;
use std::ops::RangeInclusive;

/// The state reason of a vault with a format that this build does not know (ADR 0060).
const UNKNOWN_FORMAT: u16 = 10;
/// The state reason of a vault of which a part is missing or whose key file is refused (ADR 0060).
const DATA_MISSING: u16 = 4;
/// The detail of [`DATA_MISSING`] for a key file with a format that this build does not know.
const KEY_FILE_FORMAT: u32 = 9;
/// The details of [`DATA_MISSING`] for a key file with a wrong owner, wrong rights,
/// a second link or an access control list. The detail 0 can mean the same of any other part.
const KEY_FILE_RIGHTS: RangeInclusive<u32> = 3..=6;
/// The state reason of a vault whose database is damaged or does not open with its key (ADR 0060).
const DAMAGED: u16 = 5;

/// Why a command did not work. Each text says what to do next and holds nothing from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Problem {
    /// The words after `kexat` are no command.
    Usage,
    /// `HOME` does not name a folder.
    NoHome,
    /// The system refused a call at the start.
    System,
    /// The trial folder is open to others or is no folder.
    OpenFolder,
    /// The folder of the socket has another owner, other rights or an access list, or is no folder.
    OpenRunFolder,
    /// Setup found a vault, whole or damaged.
    VaultExists,
    /// Setup could not make the trial folder.
    FolderNotMade,
    /// `kexatd` could not make the vault.
    SetupFailed,
    /// There is no socket, or nobody listens on it.
    NotRunning,
    /// `kexatd` closed each new connection without an answer.
    Busy,
    /// The connection ended before the answer.
    Closed,
    /// `kexatd` runs on after it was asked to end.
    NotEnded,
    /// The program behind the socket has another user, broke the rules or took too long.
    NoAnswer,
    /// `kexat` and `kexatd` are of different builds.
    OtherBuild,
    /// `kexatd` could not be started or ended at once.
    NotStarted,
    /// Another `kexatd` holds the lock but does not answer.
    Held,
    /// `kexatd` cannot use the trial folder.
    FolderNotUsable,
    /// There is a vault that cannot be opened.
    Degraded {
        /// The number of the reason (ADR 0060, state reasons).
        reason: u16,
        /// The number that some reasons add.
        detail: u32,
    },
    /// There is no trial folder.
    NoFolder,
    /// There is no vault in the trial folder.
    NoVault,
    /// No login has the name or the id.
    NotFound,
    /// The login does not have this version.
    NoVersion,
    /// The login was changed after `kexat` had read it.
    Changed,
    /// Nobody can be asked before a change.
    NoTerminal,
    /// The owner did not say yes.
    Declined,
    /// The system gave no random bytes.
    NoRandom,
    /// Several logins have the name.
    Several,
    /// The name or the username breaks a rule.
    BadText,
    /// The website is no plain host name.
    BadHost,
    /// The command is for a login, and this is an API key.
    NoLogin,
    /// The password breaks a rule.
    BadPassword,
    /// The password was not read to its end.
    NotRead,
    /// The terminal does not show again what is typed.
    Terminal,
    /// The owner pressed Ctrl-C.
    Cancelled,
    /// `kexatd` refused the request.
    Rejected,
    /// The vault could not be read or written.
    Storage,
    /// The save failed, or its answer got lost.
    SaveUnknown,
    /// The vault is no longer the one that `kexatd` opened.
    VaultMoved,
    /// The command was carried out, but its output could not be written.
    Output,
}

impl Problem {
    /// The exit code: the one of SA 4.12 where the problem has one there, and 1 for what only this
    /// program knows.
    pub(crate) const fn exit_code(self) -> u8 {
        match self {
            Self::Usage | Self::BadText | Self::NoLogin | Self::BadPassword | Self::Rejected => 2,
            Self::BadHost => 13,
            Self::NotFound | Self::NoVersion => 3,
            Self::Several => 12,
            Self::Busy => 16,
            Self::Held | Self::NotEnded => 17,
            Self::NoFolder
            | Self::NoVault
            | Self::Degraded { .. }
            | Self::SetupFailed
            | Self::Storage
            | Self::VaultMoved => 18,
            Self::OtherBuild => 19,
            Self::NotRunning | Self::NoAnswer | Self::Closed | Self::SaveUnknown => 20,
            Self::Changed => 25,
            Self::NoRandom => 30,
            Self::NoHome
            | Self::System
            | Self::OpenFolder
            | Self::OpenRunFolder
            | Self::VaultExists
            | Self::FolderNotMade
            | Self::NotStarted
            | Self::FolderNotUsable
            | Self::NotRead
            | Self::Terminal
            | Self::Cancelled
            | Self::NoTerminal
            | Self::Declined
            | Self::Output => 1,
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Usage => USAGE,
            Self::NoHome => "The variable HOME does not name your home folder.",
            Self::System => "macOS refused a call that kexat needs, so it did nothing.",
            Self::OpenFolder => {
                "~/kexat-demo is not a folder that only you can enter. Look at it with `ls -lde ~/kexat-demo`. If it is a folder of yours, run `/bin/chmod -h 0700 ~/kexat-demo`, and for an access list, which `ls` shows in numbered lines, `/bin/chmod -h -N ~/kexat-demo`. If it is a link or a file, give it another name."
            }
            Self::OpenRunFolder => {
                "~/kexat-demo/run is not a folder that only you can enter. It holds nothing that has to stay: give it another name with `mv ~/kexat-demo/run ~/kexat-demo/run.old`, and run `kexat start`, which makes a new one."
            }
            Self::VaultExists => {
                "There is a vault in ~/kexat-demo already, so nothing was changed. To use it, run `kexat start`. To begin again, run `kexat stop`, give the folder another name, for example with `mv ~/kexat-demo ~/kexat-demo.old`, and run `kexat setup`."
            }
            Self::FolderNotMade => "The folder ~/kexat-demo could not be made in your home folder.",
            Self::SetupFailed => {
                "kexatd could not make the vault. Run `kexat setup` again. If it fails again, delete `data.new` in the folder ~/kexat-demo, a part of an earlier setup, and try once more."
            }
            Self::NotRunning => {
                "kexatd is not running. Run `kexat start`. It ends when the Mac restarts, and when its vault is moved, replaced or deleted."
            },
            Self::Busy => {
                "kexatd is busy with other commands, so nothing was done. Wait until they have ended, then try again. If that does not help, run `kexat stop`, then `kexat start`."
            }
            Self::NotEnded => {
                "kexatd does not end. Run `pkill -x kexatd`, which ends it: what is saved stays saved. Only if that does not help, restart the Mac. If the next start gets no answer either, the vault takes too long to open: end kexatd in the same way, and give the vault another name with `mv ~/kexat-demo/data ~/kexat-demo/data.slow`. Then `kexat setup` makes a new one."
            }
            Self::NoAnswer | Self::Closed => {
                "kexatd did not answer as it should, so it is not known whether the command was carried out. Run `kexat stop`, then `kexat start`, and look with `kexat list` and `kexat versions` before you repeat it. If `kexat stop` does not help, `pkill -x kexatd` ends it; what is saved stays saved."
            }
            Self::OtherBuild => {
                "The running kexatd is of another build than kexat, so nothing was done. Run `kexat stop`, then `kexat start`. If this comes again, kexat and the kexatd beside it are not of the same build: install both again from one archive."
            }
            Self::NotStarted => {
                "kexatd could not be started. It has to lie in the same folder as kexat, and macOS must not block it: see System Settings, Privacy & Security."
            }
            Self::Held => {
                "Another kexatd uses ~/kexat-demo but does not answer. Run `kexat stop`, then try again."
            }
            Self::FolderNotUsable => {
                "kexatd cannot use the folder ~/kexat-demo. The disk can be full, the folder can be on a disk that takes no new files, or the path of your home folder is longer than 77 bytes."
            }
            Self::Degraded {
                reason: UNKNOWN_FORMAT,
                ..
            }
            | Self::Degraded {
                reason: DATA_MISSING,
                detail: KEY_FILE_FORMAT,
            } => {
                "The vault in ~/kexat-demo comes from another build, whose format this one does not know. What is saved there was not changed. Run `kexat stop` and install the newest build."
            }
            Self::Degraded {
                reason: reason @ (DATA_MISSING | DAMAGED),
                detail,
            } => {
                let rights = if *detail == 0 || KEY_FILE_RIGHTS.contains(detail) {
                    " A part can be missing or damaged, or have a wrong owner, wrong rights or an access list: look with `ls -laeR ~/kexat-demo/data`: each file and folder has to belong to you, be closed to all others and have no access list, and each file has one link."
                } else {
                    ""
                };
                return write!(
                    f,
                    "The vault in ~/kexat-demo could not be opened (reason {reason}, detail {detail}). What is saved there was not changed, and the vault may be fine. First run `kexat stop`, copy the vault with `cp -Rp ~/kexat-demo/data ~/kexat-demo/data.copy`, then run `kexat start`. If the same reason comes back, install the newest build.{rights} Only if nothing of this helps, begin again: run `kexat stop`, then `mv ~/kexat-demo/data ~/kexat-demo/data.broken1` (with the next number if that name is taken), then `kexat setup`. The new vault does not have the old logins. The renamed folder still holds them and their key, so delete it when it is of no more use."
                );
            }
            Self::Degraded { reason, detail } => {
                return write!(
                    f,
                    "The vault in ~/kexat-demo could not be opened (reason {reason}, detail {detail}). What is saved there was not changed, and the vault may be fine, so keep the folder. Run `kexat stop`, then `kexat start`. If that does not help, install the newest build, and make sure that the disk is not full."
                );
            }
            Self::NoFolder | Self::NoVault => {
                "There is no vault in ~/kexat-demo. If you moved one away, move it back and run `kexat start`. If not, `kexat setup` makes a new one."
            }
            Self::NotFound => {
                "No login has this name or id. `kexat list` shows all of them, and `kexat list --deleted` the deleted ones."
            }
            Self::NoVersion => {
                "The login has no version with this number. `kexat versions` shows all of them."
            }
            Self::Changed => {
                "The login was changed in the meantime, so nothing was saved. Run the command again."
            }
            Self::NoTerminal => {
                "kexat asks before it replaces a password or deletes something, and there is no terminal for the question. Nothing was changed."
            }
            Self::Declined => "Nothing was changed.",
            Self::NoRandom => "macOS gave no random numbers, so nothing was saved. Try again.",
            Self::Several => {
                "Several logins have this name. Run the command with one of the ids above."
            }
            Self::BadText => {
                "A name has 1 to 256 bytes, a username at most 256, and neither has control characters."
            }
            Self::BadHost => {
                "A website is a plain host name in lowercase letters, digits, hyphens and dots, such as example.com. Nothing was saved."
            }
            Self::NoLogin => {
                "This is an API key. It has no username, and kexat makes no value for it. Nothing was changed."
            }
            Self::BadPassword => {
                "A password or API key has 1 to 1024 bytes and no control characters. Nothing was saved."
            }
            Self::Terminal => {
                "The terminal could not be put back. If it does not show what you type, run `stty sane`. Nothing was saved."
            }
            Self::NotRead => "The password or API key could not be read. Nothing was saved.",
            Self::Cancelled => "Cancelled. Nothing was saved.",
            Self::Rejected => "kexatd refused the request. Nothing was changed.",
            Self::Storage => "kexatd could not read or write the vault. The disk may be full: make room first. Another program may have the vault open: end that one. Run `kexat stop`, copy the vault with `cp -Rp ~/kexat-demo/data ~/kexat-demo/data.copy`, then run `kexat start`. Look with `kexat list` and `kexat versions` before you repeat a change. If something is missing there, keep the copy: it may still have it.",
            Self::VaultMoved => {
                "The vault in ~/kexat-demo was moved, replaced or deleted while kexatd used it, so your last change may not be in the one that is there now. Run `kexat stop`. If you moved the vault, move it back. Then run `kexat start`, and look with `kexat list` before you repeat the command."
            }
            Self::SaveUnknown => {
                "It is not known whether the login was saved. The disk may be full: make room first. Another program may have the vault open: end that one. Run `kexat stop`, copy the vault with `cp -Rp ~/kexat-demo/data ~/kexat-demo/data.copy`, then run `kexat start`. Look with `kexat list` whether the login is there, and with `kexat get` and its id whether the password is the right one, before you save it again."
            }
            Self::Output => {
                "The command was carried out, but its output could not be written. Look with `kexat list` before you repeat it."
            }
        })
    }
}

/// What `kexat` can do.
const USAGE: &str = "\
Kexat 0.0.1, a trial build. Save made-up passwords only: every program that runs under your account
can copy the vault with its key, or ask kexatd for each password.

  kexat setup                       make a new vault in ~/kexat-demo
  kexat start                       start kexatd, for example after a restart of the Mac
  kexat add NAME [--username NAME] [--website HOST] [--generate]
                                    save a login; the password is asked for or read from a pipe,
                                    or made of 20 random letters and digits with --generate
  kexat add NAME --api-key          save an API key, which is asked for or read from a pipe
  kexat list                        show all logins and API keys without the passwords and keys
  kexat get LOGIN                   show the password of a login or an API key
  kexat edit LOGIN [--name NAME] [--username NAME]
                                    change the name or the username
  kexat set-value LOGIN [--generate]
                                    replace the password; the old one stays as an earlier version
  kexat delete LOGIN                delete a login
  kexat list --deleted              show the deleted logins
  kexat versions LOGIN              show the number and the time of each version
  kexat get LOGIN --version N       show the password of a version
  kexat restore LOGIN               bring a deleted login back
  kexat restore LOGIN --version N   make a copy of a version the current one
  kexat stop                        end kexatd

LOGIN is the name of a login or of an API key, or its id.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vault_of_a_newer_build_is_not_to_be_deleted() {
        for (reason, detail) in [(10, 0), (10, 7), (4, 9)] {
            let text = Problem::Degraded { reason, detail }.to_string();
            assert!(text.contains("newest build") && !text.contains("delete"));
        }
    }

    #[test]
    fn a_key_file_with_wrong_rights_has_a_way_out() {
        for detail in 0..=12 {
            let text = Problem::Degraded { reason: 4, detail }.to_string();
            assert_eq!(
                text.contains("belong to you"),
                [0, 3, 4, 5, 6].contains(&detail)
            );
            assert_eq!(text.contains(&format!("detail {detail}")), detail != 9);
        }
    }

    #[test]
    fn a_vault_is_to_be_put_aside_only_when_it_is_damaged() {
        let text = |reason| Problem::Degraded { reason, detail: 0 }.to_string();
        for reason in [DATA_MISSING, DAMAGED] {
            let text = text(reason);
            let (first, last) = text.split_once("Only if nothing of this helps").unwrap();
            assert!(first.contains("`kexat start`") && first.contains("newest build"));
            assert!(!first.contains("delete") && !first.contains("mv "));
            let (rename, delete) = last.split_once("`kexat setup`").unwrap();
            assert!(rename.contains("data.broken1`") && !rename.contains("delete"));
            assert!(delete.contains("delete it when it is of no more use"));
        }
        for reason in [1, 11, 12, 13, u16::MAX] {
            let text = text(reason);
            assert!(text.contains("`kexat start`") && !text.contains("delete"));
            assert!(!text.contains("mv "), "{reason}");
        }
    }
}
