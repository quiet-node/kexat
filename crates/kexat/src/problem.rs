//! What can go wrong, each with one sentence for the person at the terminal.

use kexat_ipc::message::Fault;

/// Why there is no new vault, no saved login or no list, or why it is not known. It holds nothing from outside this
/// program, so no foreign text or system error can reach the terminal (AGENTS.md section 7.4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Problem {
    /// The words after `kexat` are no command.
    Usage,
    /// `kexat add` without `--password-stdin` has no terminal to ask in.
    NoTerminal,
    /// `kexat add --password-stdin` has a terminal as its standard input.
    ShownInput,
    /// `HOME` names no folder.
    NoHome,
    /// The home folder is not that of the user who runs this program, as with `sudo` on macOS.
    OthersHome,
    /// What is around the folder of Kexat is missing, is no folder, or cannot be read and searched.
    NoPlace,
    /// The path of the socket, with its links followed, is longer than macOS allows.
    LongPath,
    /// There is no `kexatd` beside this program.
    NoProgram,
    /// `kexatd` could not be started, or it ended before it answered.
    NotStarted,
    /// `kexatd` refuses its folder, or something in it.
    Folder,
    /// Another user listens on the socket.
    OtherUser,
    /// `kexat` and the running `kexatd` are of different builds.
    OtherBuild,
    /// No valid answer came in time. It is the one problem for every such cause (ADR 0060 section 1,
    /// the client's side).
    NoAnswer,
    /// There was a vault before this setup.
    VaultExists,
    /// The data of the vault is missing, damaged or not readable.
    Damaged,
    /// The vault has a format that this build does not know.
    UnknownFormat,
    /// SQLCipher failed its check or did not start, whatever is in the folder.
    NoDatabase,
    /// The system or a check of the folder kept the vault from being opened. The vault can be whole.
    NotOpened,
    /// This setup left no vault.
    Storage,
    /// The answer to setup was lost, and there is an open vault now.
    AnswerLost,
    /// The answer to setup was lost, and there is no vault.
    NotReady,
    /// The answer to setup was lost, and so was the question after it.
    Unknown,
    /// The name or the username breaks a rule for its length or its characters.
    Names,
    /// The password is empty.
    EmptyPassword,
    /// The password from standard input is longer than Kexat takes.
    LongPassword,
    /// The password from the terminal is longer than a terminal hands over for sure.
    LongTyped,
    /// The two entries of the password differ.
    PasswordsDiffer,
    /// The input of the terminal ended in the question for the name or the username, as after Ctrl-D on an
    /// empty line.
    /// Ctrl-C has no sentence, because it ends the program inside the question.
    Stopped,
    /// The terminal or the standard input could not be read.
    NoInput,
    /// macOS refused the limit for core dumps or the locked memory, so no password may be read.
    SystemRefused,
    /// There is no vault to save a login in or to list.
    NoVault,
    /// A login with this name and this username was there before.
    LoginExists,
    /// The login was sent to `kexatd`, and the answer was lost or is `storage_error`.
    SaveUnknown,
    /// The list did not come whole: a part is missing or is not one that `kexatd` may send, the answer is
    /// `storage_error`, or the list has too many parts.
    NoList,
    /// The list is there, and the output of this program did not take all of it.
    NotShown,
}

impl Problem {
    /// The problem of a vault that does not open (ADR 0060 section 2, state reasons). Only for missing
    /// or damaged data is a person told to put the vault aside.
    pub(crate) const fn of(fault: Fault) -> Self {
        match fault.reason() {
            4 | 5 => Self::Damaged,
            10 => Self::UnknownFormat,
            11 | 13 => Self::NoDatabase,
            _ => Self::NotOpened,
        }
    }

    /// The exit code: 2 for a wrong use of the command, 3 for a login that was there before, 4 when it is
    /// not known whether the login was saved, and 1 for everything else. After 1, 2 and 3, the command
    /// has saved nothing.
    pub(crate) const fn exit_code(self) -> u8 {
        match self {
            Self::Usage | Self::NoTerminal | Self::ShownInput => 2,
            Self::LoginExists => 3,
            Self::SaveUnknown => 4,
            _ => 1,
        }
    }

    /// The sentence. It says only what is known in every case that leads to it, and its advice never
    /// costs a vault.
    pub(crate) const fn sentence(self) -> &'static str {
        match self {
            Self::Usage => {
                "The commands are kexat setup, kexat add [--name <name>] [--username <username>], which asks in the terminal for the password and for what is not given, and kexat add --name <name> [--username <username>] --password-stdin, which reads the password from standard input: a program that hands over a password has seen it. kexat list shows the names and the usernames of the saved logins."
            }
            Self::NoTerminal => {
                "Kexat asks only in a terminal on macOS and has none here, so nothing was saved: use kexat add --name <name> [--username <username>] --password-stdin, with the password on standard input."
            }
            Self::ShownInput => {
                "With --password-stdin, the terminal would show the password that you type, so nothing was saved: leave --password-stdin out, and Kexat asks for the password."
            }
            Self::NoHome => {
                "Your home folder was not found, so nothing was done: open a new Terminal window and run the command again."
            }
            Self::OthersHome => {
                "The home folder in use belongs to another user of this Mac, so nothing was done: run the command again without sudo."
            }
            Self::NoPlace => {
                "Kexat has no place for its folder ~/Library/Application Support/kexat, so nothing was done: make sure that the folder Application Support is there and that you can open it, and run the command again."
            }
            Self::LongPath => {
                "The full path of the folder ~/Library/Application Support/kexat is too long for Kexat, so nothing was done."
            }
            Self::NoProgram => {
                "The program kexatd, which Kexat needs, was not found: install Kexat again."
            }
            Self::NotStarted => {
                "The program kexatd did not start or ended too early: free some space on the disk, restart your Mac and run the command again, and if this comes back, install Kexat again."
            }
            Self::Folder => {
                "Kexat cannot use the folder ~/Library/Application Support/kexat: do not delete it, because a vault may be in it, but rename it to kexat-old, keep it, and run kexat setup again to start with an empty vault."
            }
            Self::OtherUser => {
                "The program that answered was started by another user of this Mac, for example with sudo, so nothing was sent to it: restart your Mac and run the command again."
            }
            Self::OtherBuild => {
                "The programs kexat and kexatd are not of the same version: restart your Mac and run the command again, and if this comes back, install Kexat again."
            }
            Self::NoAnswer => {
                "The program kexatd did not answer, so nothing was asked of it: run the command again, and if this comes back, restart your Mac."
            }
            Self::VaultExists => "You have a vault already, so nothing was changed.",
            Self::Damaged => {
                "Kexat cannot open the vault in ~/Library/Application Support/kexat: restart your Mac and run the command again, and only if this comes back, rename the folder vault in there to vault-old, keep it, restart your Mac and run kexat setup to start with an empty vault."
            }
            Self::UnknownFormat => {
                "This Kexat does not know the format of your vault: install the newest Kexat, restart your Mac and run the command again."
            }
            Self::NoDatabase => {
                "The database of Kexat does not work now, so no vault can be opened: close other programs, restart your Mac and run the command again, and if this comes back, install the newest Kexat."
            }
            Self::NotOpened => {
                "Kexat cannot open the vault in ~/Library/Application Support/kexat now, but it may be in good order, so leave it there: free some space on the disk, make sure that only you can open that folder and what is in it, restart your Mac and run the command again."
            }
            Self::Storage => {
                "No vault was made: free some space on the disk, close other programs and run kexat setup again, and if this comes back, move vault.new out of ~/Library/Application Support/kexat, if it is there, and run kexat setup once more."
            }
            Self::AnswerLost => {
                "The answer to this setup was lost, but there is a vault and you can use it, for made-up secrets only, so nothing is left to do."
            }
            Self::NotReady => {
                "The setup did not finish and there is no vault yet: run kexat setup again, and if this comes back, restart your Mac."
            }
            Self::Unknown => {
                "The answer to this setup was lost, so it is not known whether there is a vault: run kexat setup again to find out."
            }
            Self::Names => {
                "Nothing was saved: a name has 1 to 256 bytes, a username at most 256, and neither has control characters such as a tab."
            }
            Self::EmptyPassword => "The password is empty, so nothing was saved.",
            Self::LongPassword => "The password is longer than 1,024 bytes, so nothing was saved.",
            Self::LongTyped => {
                "A password typed in the terminal has at most 1,000 bytes, so nothing was saved: hand over a longer one with --password-stdin."
            }
            Self::PasswordsDiffer => {
                "The two passwords are not the same, so nothing was saved: run the command again."
            }
            Self::Stopped => "The entry was stopped, so nothing was saved: run the command again.",
            Self::NoInput => {
                "What was typed or handed over could not be read, so nothing was saved: run the command again."
            }
            Self::SystemRefused => {
                "macOS did not give Kexat what it needs before it reads a password, so nothing was saved: close other programs, restart your Mac and run the command again."
            }
            Self::NoVault => "There is no vault yet: run kexat setup first.",
            Self::LoginExists => {
                "A login with this name and this username is there already, so nothing was changed: its password may not be the one that you gave now."
            }
            Self::SaveUnknown => {
                "It is not known whether the login was saved: run the same command again with the same password, not a new one, which is safe, because Kexat never saves the same name and username twice, and if this comes back, free some space on the disk and restart your Mac."
            }
            Self::NoList => {
                "The list of your logins did not arrive whole, so none of it is shown: run the command again, and if this comes back, free some space on the disk and restart your Mac."
            }
            Self::NotShown => {
                "The list of your logins could not be written in full, so do not rely on what is there: run the command again."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use kexat_ipc::place::FOLDER;

    use super::*;

    #[test]
    fn only_a_vault_with_missing_or_damaged_data_is_to_be_put_aside() {
        for (reason, expected) in [
            (4, Problem::Damaged),
            (5, Problem::Damaged),
            (10, Problem::UnknownFormat),
            (11, Problem::NoDatabase),
            (12, Problem::NotOpened),
            (13, Problem::NoDatabase),
        ] {
            let problem = Problem::of(Fault::new(reason, 0).unwrap());
            assert_eq!(problem, expected, "{reason}");
            let aside = problem.sentence().contains("vault-old");
            assert_eq!(aside, problem == Problem::Damaged, "{reason}");
        }
    }

    /// A script tells these cases apart by the code alone.
    #[test]
    fn the_exit_code_says_whether_a_login_was_saved() {
        for (problem, code) in [
            (Problem::Usage, 2),
            (Problem::NoTerminal, 2),
            (Problem::ShownInput, 2),
            (Problem::LoginExists, 3),
            (Problem::SaveUnknown, 4),
            (Problem::NoVault, 1),
            (Problem::NoList, 1),
            (Problem::NotShown, 1),
            (Problem::Damaged, 1),
            (Problem::NoAnswer, 1),
        ] {
            assert_eq!(problem.exit_code(), code, "{problem:?}");
        }
    }

    /// The sentences are read from this file, so a new one cannot be left out. Nothing from outside can
    /// be in them, because `sentence` returns only text that is part of the program.
    #[test]
    fn the_folder_of_kexat_is_the_only_path_in_a_sentence() {
        let folder = format!("~/{FOLDER}");
        let (code, _) = include_str!("problem.rs")
            .split_once("#[cfg(test)]")
            .unwrap();
        let is_comment = |line: &&str| line.trim_start().starts_with("//");
        let code: String = code.lines().filter(|line| !is_comment(line)).collect();
        assert!(code.contains(Problem::Folder.sentence()));
        for text in [code.as_str(), crate::READY, crate::SAVED] {
            assert!(!text.replace(&folder, "").contains('/'), "{text}");
        }
    }
}
