//! What can go wrong, each with one sentence for the person at the terminal.

use kexat_ipc::message::Fault;

/// Why there is no new vault, no saved, changed or deleted login, no list or no login on the screen, or why it
/// is not known. It
/// holds nothing from outside this program, so no foreign text or system error can reach the terminal
/// (AGENTS.md section 7.4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Problem {
    /// The words after `kexat` are no command.
    Usage,
    /// There is no terminal to ask for the master password in.
    NoTerminal,
    /// `kexat add --password-stdin` has a terminal as its standard input.
    ShownInput,
    /// The output of `kexat get` is no terminal.
    HiddenOutput,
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
    /// An entry of the master password at setup breaks a rule (ADR 0060, amendment "the master password in
    /// the messages of 0.0.1", point 1).
    EntryRefused,
    /// What was typed as the master password of the vault that is there breaks a rule of the same point.
    PasswordRefused,
    /// The two entries of the master password at setup differ.
    EntriesDiffer,
    /// The master password is wrong or the key file is damaged. Nobody can tell which.
    KeyNotOpened,
    /// The data of the vault is missing, damaged or not readable.
    Damaged,
    /// The key file has a format version that this build does not open.
    OtherKeyFile,
    /// The vault has a format that this build does not know.
    UnknownFormat,
    /// SQLCipher failed its check or did not start, whatever is in the folder.
    NoDatabase,
    /// The system or a check of the folder kept the vault from being opened. The vault can be whole.
    NotOpened,
    /// This setup left no vault.
    Storage,
    /// The answer to setup was lost, and there is a vault now.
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
    /// There is no vault to save a login in, to list or to show a login from.
    NoVault,
    /// A login with this name and this username was there before.
    LoginExists,
    /// The login was sent to `kexatd`, and the answer was lost or is `storage_error`.
    SaveUnknown,
    /// The list did not come whole: a part is missing or is not one that `kexatd` may send, the answer is
    /// `storage_error`, or the list has too many parts.
    NoList,
    /// No login has the name and the username, or none can have them.
    NoLogin,
    /// Several logins have the name, and their usernames are on the screen.
    SeveralLogins,
    /// More logins have the name than an answer has room for.
    TooManyLogins,
    /// The login did not come whole: the answer is missing, is not one that `kexatd` may send, or is
    /// `storage_error`.
    NotArrived,
    /// The list or the login is there, and the output of this program did not take all of it.
    NotShown,
    /// The new password from the terminal is longer than a terminal hands over for sure.
    LongNew,
    /// No login to change or delete has the name and the username, or none can have them.
    NoTarget,
    /// The words do not name one login to change or delete in full. The usernames that the name has are on the
    /// screen.
    NotInFull,
    /// The same, and more logins have the name than an answer has room for.
    TooManyTargets,
    /// The new password was sent to `kexatd`, and the answer was lost or is `storage_error`.
    ChangeUnknown,
    /// The same for a login to delete.
    DeleteUnknown,
}

impl Problem {
    /// The problem of a vault that does not open (ADR 0060 section 2, state reasons). Only for missing
    /// or damaged data, and for a key file of another version, is a person told to put the vault aside.
    pub(crate) fn of(fault: Fault) -> Self {
        match fault.reason() {
            4 if Fault::new(4, 9) == Some(fault) => Self::OtherKeyFile,
            4 | 5 => Self::Damaged,
            10 => Self::UnknownFormat,
            11 | 13 => Self::NoDatabase,
            _ => Self::NotOpened,
        }
    }

    /// The exit code: 2 for a wrong use of the command, 3 for a login that was there before, 4 when it is
    /// not known whether the login was saved, changed or deleted, and 1 for everything else. After 1, 2 and
    /// 3, the command has saved, changed and deleted no login. A setup that ends with 1 can have made a vault:
    /// [`Self::AnswerLost`].
    pub(crate) const fn exit_code(self) -> u8 {
        match self {
            Self::Usage | Self::NoTerminal | Self::ShownInput | Self::HiddenOutput => 2,
            Self::LoginExists => 3,
            Self::SaveUnknown | Self::ChangeUnknown | Self::DeleteUnknown => 4,
            _ => 1,
        }
    }

    /// The sentence. It says only what is known in every case that leads to it, and its advice never
    /// costs a vault.
    pub(crate) const fn sentence(self) -> &'static str {
        match self {
            Self::Usage => {
                "The commands are kexat setup, kexat add [--name <name>] [--username <username>], which asks in the terminal for the password and for what is not given, and kexat add --name <name> [--username <username>] --password-stdin, which reads the password from standard input: a program that hands over a password has seen it. kexat list shows the names and the usernames of the saved logins. kexat get <name> [<username>] asks for the master password and shows one of them with its password in the terminal. kexat change <name> [<username>] asks for a new password and the master password, and puts the new password in the place of the old one. kexat delete <name> [<username>] asks for the master password and deletes the login."
            }
            Self::NoTerminal => {
                "Kexat asks for the master password in a terminal on macOS and has none here, so nothing was done: open a Terminal window and run the command there."
            }
            Self::ShownInput => {
                "With --password-stdin, the terminal would show the password that you type, so nothing was saved: leave --password-stdin out, and Kexat asks for the password."
            }
            Self::HiddenOutput => {
                "Kexat shows a password only in a terminal window, and the output of this command goes somewhere else, so nothing was asked and nothing is shown: type the command yourself in a terminal window, without > or | behind it, and with ssh -t if you run it over ssh."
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
            Self::VaultExists => {
                "You have a vault already, so nothing was changed: if you have forgotten its master password, rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup again."
            }
            Self::EntryRefused => {
                "A master password has 15 to 128 characters, and each one is an English letter without an accent, a digit, a space or a common sign such as ! or -. An entry did not keep to this, so no vault was made: run kexat setup again."
            }
            Self::PasswordRefused => {
                "A master password has 15 to 128 characters, and each one is an English letter without an accent, a digit, a space or a common sign such as ! or -. What was typed did not keep to this, so nothing was sent and nothing was changed: run the command again."
            }
            Self::EntriesDiffer => {
                "The two entries of the master password are not the same, so no vault was made: run kexat setup again."
            }
            Self::KeyNotOpened => {
                "The vault did not open, and nothing was changed: the master password is wrong or the file vault.key is damaged, and Kexat cannot tell which. Run the command again. Nobody can open a vault without its password, so if you have forgotten it, rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault."
            }
            Self::Damaged => {
                "Kexat cannot open the vault in ~/Library/Application Support/kexat: restart your Mac and run the command again, and only if this comes back, rename the folder vault in there to vault-old, keep it, restart your Mac and run kexat setup to start with an empty vault."
            }
            Self::OtherKeyFile => {
                "This Kexat does not open the key file of your vault: if a newer Kexat made the vault, install the newest Kexat. If it comes from a build without a master password, no Kexat opens it any more: rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault."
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
                "The answer to this setup was lost, but there is a vault: run kexat list to see whether your master password opens it."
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
                "What was typed or handed over could not be read, so nothing was changed: run the command again."
            }
            Self::SystemRefused => {
                "macOS did not give Kexat what it needs before it reads a password, so nothing was changed: close other programs, restart your Mac and run the command again."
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
            Self::NoLogin => {
                "No saved login has this name, or none has it with this username, so nothing is shown: run kexat list to see the names and the usernames, and write both exactly as they are saved, with the same upper and lower case. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes."
            }
            Self::SeveralLogins => {
                "Several logins have this name, so no password is shown: run kexat get again with the name and one of the usernames above, or with the name and \"\" for the login without a username. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes."
            }
            Self::TooManyLogins => {
                "More than 100 logins have this name, so no password and no username is shown: run kexat list to find the username, and run kexat get again with the name and that username. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes."
            }
            Self::NotArrived => {
                "The login did not arrive whole, so nothing of it is shown: run the command again, and if this comes back, free some space on the disk and restart your Mac."
            }
            Self::NotShown => {
                "What you asked for could not be written in full, so do not rely on what is there: run the command again."
            }
            Self::LongNew => {
                "A password typed in the terminal has at most 1,000 bytes, so nothing was changed: to save a longer one, run kexat delete for this login and then kexat add with --password-stdin."
            }
            Self::NoTarget => {
                "No saved login has this name, or none has it with this username, so nothing was changed: run kexat list to see the names and the usernames, and write both exactly as they are saved, with the same upper and lower case. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes."
            }
            Self::NotInFull => {
                "The name, or the name with this username, does not say which login you mean, so nothing was changed: run the same command again with the name and one of the usernames above, or with the name and \"\" for the login without a username. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes."
            }
            Self::TooManyTargets => {
                "More than 100 logins have this name, so nothing was changed: run kexat list to find the username, and run the same command again with the name and that username. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes."
            }
            Self::ChangeUnknown => {
                "It is not known whether the password was changed: run kexat get with the same name and username to see which password is saved, run this command again if it is the old one, and if this comes back, free some space on the disk and restart your Mac."
            }
            Self::DeleteUnknown => {
                "It is not known whether the login was deleted: run kexat list to see whether it is still there, run this command again if it is, and if this comes back, free some space on the disk and restart your Mac."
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
        for (reason, detail, expected) in [
            (4, 0, Problem::Damaged),
            (4, 8, Problem::Damaged),
            (4, 9, Problem::OtherKeyFile),
            (4, 10, Problem::Damaged),
            (5, 0, Problem::Damaged),
            (10, 0, Problem::UnknownFormat),
            (11, 0, Problem::NoDatabase),
            (12, 0, Problem::NotOpened),
            (13, 0, Problem::NoDatabase),
        ] {
            let problem = Problem::of(Fault::new(reason, detail).unwrap());
            assert_eq!(problem, expected, "{reason} {detail}");
            let aside = problem.sentence().contains("vault-old");
            assert_eq!(aside, matches!(reason, 4 | 5), "{reason} {detail}");
        }
    }

    /// A script tells these cases apart by the code alone.
    #[test]
    fn the_exit_code_says_whether_a_login_was_saved() {
        for (problem, code) in [
            (Problem::Usage, 2),
            (Problem::NoTerminal, 2),
            (Problem::ShownInput, 2),
            (Problem::HiddenOutput, 2),
            (Problem::LoginExists, 3),
            (Problem::SaveUnknown, 4),
            (Problem::ChangeUnknown, 4),
            (Problem::DeleteUnknown, 4),
            (Problem::LongNew, 1),
            (Problem::NoTarget, 1),
            (Problem::NotInFull, 1),
            (Problem::TooManyTargets, 1),
            (Problem::NoVault, 1),
            (Problem::VaultExists, 1),
            (Problem::EntryRefused, 1),
            (Problem::PasswordRefused, 1),
            (Problem::EntriesDiffer, 1),
            (Problem::KeyNotOpened, 1),
            (Problem::OtherKeyFile, 1),
            (Problem::AnswerLost, 1),
            (Problem::NoList, 1),
            (Problem::NoLogin, 1),
            (Problem::SeveralLogins, 1),
            (Problem::TooManyLogins, 1),
            (Problem::NotArrived, 1),
            (Problem::NotShown, 1),
            (Problem::Damaged, 1),
            (Problem::NoAnswer, 1),
        ] {
            assert_eq!(problem.exit_code(), code, "{problem:?}");
        }
    }

    /// ADR 0060, amendment "the master password in the messages of 0.0.1", point 11, fixes these sentences.
    #[test]
    fn the_sentences_about_the_master_password_are_those_of_the_record() {
        for (problem, sentence) in [
            (
                Problem::NoTerminal,
                "Kexat asks for the master password in a terminal on macOS and has none here, so nothing was done: open a Terminal window and run the command there.",
            ),
            (
                Problem::EntryRefused,
                "A master password has 15 to 128 characters, and each one is an English letter without an accent, a digit, a space or a common sign such as ! or -. An entry did not keep to this, so no vault was made: run kexat setup again.",
            ),
            (
                Problem::PasswordRefused,
                "A master password has 15 to 128 characters, and each one is an English letter without an accent, a digit, a space or a common sign such as ! or -. What was typed did not keep to this, so nothing was sent and nothing was changed: run the command again.",
            ),
            (
                Problem::KeyNotOpened,
                "The vault did not open, and nothing was changed: the master password is wrong or the file vault.key is damaged, and Kexat cannot tell which. Run the command again. Nobody can open a vault without its password, so if you have forgotten it, rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault.",
            ),
            (
                Problem::EntriesDiffer,
                "The two entries of the master password are not the same, so no vault was made: run kexat setup again.",
            ),
            (
                Problem::OtherKeyFile,
                "This Kexat does not open the key file of your vault: if a newer Kexat made the vault, install the newest Kexat. If it comes from a build without a master password, no Kexat opens it any more: rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault.",
            ),
            (
                Problem::VaultExists,
                "You have a vault already, so nothing was changed: if you have forgotten its master password, rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup again.",
            ),
            (
                Problem::AnswerLost,
                "The answer to this setup was lost, but there is a vault: run kexat list to see whether your master password opens it.",
            ),
        ] {
            assert_eq!(problem.sentence(), sentence, "{problem:?}");
        }
    }

    /// ADR 0059, amendment "what `kexat get` shows", point 6, fixes these sentences, and the amendment
    /// "`kexat change` and `kexat delete`", point 5, the end of three of them.
    #[test]
    fn the_sentences_about_a_shown_login_are_those_of_the_record() {
        for (problem, sentence) in [
            (
                Problem::HiddenOutput,
                "Kexat shows a password only in a terminal window, and the output of this command goes somewhere else, so nothing was asked and nothing is shown: type the command yourself in a terminal window, without > or | behind it, and with ssh -t if you run it over ssh.",
            ),
            (
                Problem::NoLogin,
                "No saved login has this name, or none has it with this username, so nothing is shown: run kexat list to see the names and the usernames, and write both exactly as they are saved, with the same upper and lower case. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes.",
            ),
            (
                Problem::SeveralLogins,
                "Several logins have this name, so no password is shown: run kexat get again with the name and one of the usernames above, or with the name and \"\" for the login without a username. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes.",
            ),
            (
                Problem::TooManyLogins,
                "More than 100 logins have this name, so no password and no username is shown: run kexat list to find the username, and run kexat get again with the name and that username. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes.",
            ),
            (
                Problem::NotArrived,
                "The login did not arrive whole, so nothing of it is shown: run the command again, and if this comes back, free some space on the disk and restart your Mac.",
            ),
            (
                Problem::NotShown,
                "What you asked for could not be written in full, so do not rely on what is there: run the command again.",
            ),
        ] {
            assert_eq!(problem.sentence(), sentence, "{problem:?}");
        }
    }

    /// ADR 0059, amendment "`kexat change` and `kexat delete`", point 5, fixes these sentences.
    #[test]
    fn the_sentences_about_a_changed_or_deleted_login_are_those_of_the_record() {
        for (problem, sentence) in [
            (
                Problem::LongNew,
                "A password typed in the terminal has at most 1,000 bytes, so nothing was changed: to save a longer one, run kexat delete for this login and then kexat add with --password-stdin.",
            ),
            (
                Problem::NoTarget,
                "No saved login has this name, or none has it with this username, so nothing was changed: run kexat list to see the names and the usernames, and write both exactly as they are saved, with the same upper and lower case. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes.",
            ),
            (
                Problem::NotInFull,
                "The name, or the name with this username, does not say which login you mean, so nothing was changed: run the same command again with the name and one of the usernames above, or with the name and \"\" for the login without a username. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes.",
            ),
            (
                Problem::TooManyTargets,
                "More than 100 logins have this name, so nothing was changed: run kexat list to find the username, and run the same command again with the name and that username. Where \\u{...} stands in a name or username, type the sign that it stands for. For the username \\u{22}\", type '\"\"' with the single quotes.",
            ),
            (
                Problem::ChangeUnknown,
                "It is not known whether the password was changed: run kexat get with the same name and username to see which password is saved, run this command again if it is the old one, and if this comes back, free some space on the disk and restart your Mac.",
            ),
            (
                Problem::DeleteUnknown,
                "It is not known whether the login was deleted: run kexat list to see whether it is still there, run this command again if it is, and if this comes back, free some space on the disk and restart your Mac.",
            ),
            (
                Problem::NoInput,
                "What was typed or handed over could not be read, so nothing was changed: run the command again.",
            ),
            (
                Problem::SystemRefused,
                "macOS did not give Kexat what it needs before it reads a password, so nothing was changed: close other programs, restart your Mac and run the command again.",
            ),
        ] {
            assert_eq!(problem.sentence(), sentence, "{problem:?}");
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
        for text in [
            code.as_str(),
            crate::READY,
            crate::SAVED,
            crate::hidden::ADVICE,
        ] {
            assert!(!text.replace(&folder, "").contains('/'), "{text}");
        }
    }
}
