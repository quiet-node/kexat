//! What can go wrong, each with one sentence for the person at the terminal.

use kexat_ipc::message::Fault;

/// The reasons for which Kexat itself cannot open a vault, whatever is in the folder: an unknown format,
/// the runtime guard and a SQLCipher that did not start (ADR 0060 section 2, state reasons). On a Mac
/// without a vault the last one can come too, so the person is never told to move a vault away for them.
const KEXAT_ITSELF: [u16; 3] = [10, 11, 13];

/// Why there is no new vault, or why it is not known. It holds nothing from outside this program, so no
/// foreign text, path or system error can reach the terminal (AGENTS.md section 7.4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Problem {
    /// The words after `kexat` are no command.
    Usage,
    /// `HOME` names no folder.
    NoHome,
    /// The path of the socket in the home folder is longer than macOS allows.
    LongHome,
    /// There is no `kexatd` beside this program.
    NoProgram,
    /// `kexatd` could not be started, or it ended before it answered.
    NotStarted,
    /// `kexatd` refuses its folder.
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
    /// Something is in the place of the vault, and it does not open.
    Damaged,
    /// Kexat itself cannot open a vault.
    NotOpened,
    /// The vault could not be written.
    Storage,
    /// A write failed at the end of setup, and yet the vault is open.
    NotFlushed,
    /// The system gave no random bytes.
    NoRandom,
    /// The answer to setup was lost, and there is a vault now.
    AnswerLost,
    /// The answer to setup was lost, and there is no vault yet.
    NotReady,
    /// The answer to setup was lost, and so was the question after it.
    Unknown,
}

impl Problem {
    /// The problem of a vault that does not open.
    pub(crate) fn of(fault: Fault) -> Self {
        let itself = |reason: &u16| Fault::new(*reason, 0) == Some(fault);
        if KEXAT_ITSELF.iter().any(itself) {
            Self::NotOpened
        } else {
            Self::Damaged
        }
    }

    /// The exit code: 2 for a wrong command, and 1 for everything else.
    pub(crate) const fn exit_code(self) -> u8 {
        match self {
            Self::Usage => 2,
            _ => 1,
        }
    }

    /// The sentence. It says only what is known in every case that leads to it.
    pub(crate) const fn sentence(self) -> &'static str {
        match self {
            Self::Usage => "The only command is: kexat setup.",
            Self::NoHome => "Your home folder was not found, so nothing was done.",
            Self::LongHome => {
                "The name of your home folder is too long for Kexat, so nothing was done."
            }
            Self::NoProgram => {
                "The program kexatd is missing beside kexat, so please install Kexat again."
            }
            Self::NotStarted => {
                "The program kexatd did not start: run kexat setup again, and if this comes back, restart your Mac."
            }
            Self::Folder => {
                "Kexat cannot use the folder kexat in your Application Support folder, because it and the folders in it have to be real folders that only you can open."
            }
            Self::OtherUser => {
                "The program that answered belongs to another user of this Mac, so nothing was sent to it."
            }
            Self::OtherBuild => {
                "The programs kexat and kexatd are not of the same version: restart your Mac, and if this comes back, install Kexat again."
            }
            Self::NoAnswer => {
                "The program kexatd did not answer: wait a minute and run kexat setup again, and if this comes back, restart your Mac."
            }
            Self::VaultExists => "You have a vault already, so nothing was changed.",
            Self::Damaged => {
                "The vault in the folder of Kexat does not open: restart your Mac and run kexat setup again, and only if this comes back, move the entry vault out of that folder, restart your Mac and run kexat setup once more."
            }
            Self::NotOpened => {
                "Kexat cannot open a vault now: restart your Mac and run kexat setup again, and if this comes back, install the newest Kexat."
            }
            Self::Storage => {
                "The vault could not be saved: free some space on the disk, or, if the folder of Kexat has an entry vault.new that Kexat did not make, move it away, and then run kexat setup again."
            }
            Self::NotFlushed => {
                "There is a vault now, but something went wrong while it was saved, so it may be gone after a restart of your Mac."
            }
            Self::NoRandom => {
                "Your Mac gave no random numbers, so no vault was made: please run kexat setup again."
            }
            Self::AnswerLost => "There is a vault now, but the answer to this setup was lost.",
            Self::NotReady => {
                "There is no vault yet, and the setup may still be going on: wait a minute and run kexat setup again."
            }
            Self::Unknown => {
                "The answer to this setup was lost, so it is not known whether there is a vault: run kexat setup again to find out."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Problem; 18] = [
        Problem::Usage,
        Problem::NoHome,
        Problem::LongHome,
        Problem::NoProgram,
        Problem::NotStarted,
        Problem::Folder,
        Problem::OtherUser,
        Problem::OtherBuild,
        Problem::NoAnswer,
        Problem::VaultExists,
        Problem::Damaged,
        Problem::NotOpened,
        Problem::Storage,
        Problem::NotFlushed,
        Problem::NoRandom,
        Problem::AnswerLost,
        Problem::NotReady,
        Problem::Unknown,
    ];

    #[test]
    fn each_problem_has_one_plain_sentence_of_its_own() {
        for (index, problem) in ALL.into_iter().enumerate() {
            let text = problem.sentence();
            let plain = |letter: char| letter == ' ' || letter.is_ascii_graphic();
            assert!(text.chars().all(plain), "{text}");
            assert!(!text.contains(['/', '\\', '~']), "{text}");
            assert!(text.ends_with('.') && !text.contains(". "), "{text}");
            let earlier = &ALL[..index];
            assert!(earlier.iter().all(|other| other.sentence() != text));
        }
    }

    #[test]
    fn only_a_wrong_command_has_the_exit_code_2() {
        for problem in ALL {
            let expected = if problem == Problem::Usage { 2 } else { 1 };
            assert_eq!(problem.exit_code(), expected, "{problem:?}");
        }
    }

    /// No other problem may claim that a vault was made.
    #[test]
    fn no_problem_says_the_sentence_of_a_done_setup() {
        for problem in ALL {
            assert!(!problem.sentence().contains("is ready"), "{problem:?}");
        }
    }

    #[test]
    fn only_a_damaged_vault_is_to_be_moved_away() {
        for (reason, detail, expected) in [
            (4, 0, Problem::Damaged),
            (4, 12, Problem::Damaged),
            (5, 0, Problem::Damaged),
            (10, 0, Problem::NotOpened),
            (11, 0, Problem::NotOpened),
            (12, 0, Problem::Damaged),
            (13, 0, Problem::NotOpened),
        ] {
            let fault = Fault::new(reason, detail).unwrap();
            assert_eq!(Problem::of(fault), expected, "{reason}");
        }
    }
}
