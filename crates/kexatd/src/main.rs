//! `kexatd`, the one program that opens the vault (ADR 0059, amendment of 2026-12-31, item 3). `kexat`
//! starts it in the background and talks to it over one local socket. It takes no argument, prints
//! nothing, writes no log, and says only by its exit code why it did not start or has ended.
//!
//! The first thread owns the vault. A second one accepts connections, and each connection has a thread
//! of its own (ADR 0055).

#![forbid(unsafe_code)]

// Only macOS has CommonCrypto. On another system SQLCipher takes the OpenSSL of the machine, which no
// vault may rest on, so a build for it is for development and tests only (ADR 0013, item 3, "Provider").
#[cfg(not(any(target_os = "macos", debug_assertions)))]
compile_error!("a release build of `kexatd` is for macOS only (ADR 0013, item 3)");

mod connection;
mod run_folder;
mod vault;

use std::convert::Infallible;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::sync_channel;
use std::{env, fs, process, thread};

use kexat_ipc::place::{EXIT_ACCEPT, EXIT_FOLDER, FOLDER};
use kexat_sys::belongs_to_me;

use crate::connection::{MOST_JOBS, accept_all};
use crate::vault::VAULT_FOLDER;

/// The exit code of a start that failed for a reason without a code of its own.
const EXIT_OTHER: u8 = 1;

fn main() -> ExitCode {
    let Err(code) = serve();
    ExitCode::from(code)
}

/// Makes the socket, opens the vault and serves it. There is no end without an error.
///
/// # Errors
///
/// The exit code: that of a start that failed, or [`EXIT_ACCEPT`].
fn serve() -> Result<Infallible, u8> {
    // First of all, and before the abort on a panic, which would write one: a core dump on the disk would
    // hold the keys.
    kexat_sys::forbid_core_dumps().map_err(|_| EXIT_OTHER)?;
    abort_on_panic();
    let folder = folder(env::var_os("HOME"))?;
    // The lock has to last as long as the process, so it stays in this function.
    let (listener, _lock) = run_folder::open(&folder)?;
    let (jobs, inbox) = sync_channel(MOST_JOBS);
    thread::Builder::new()
        .spawn(move || accept_all(&listener, &jobs))
        .map_err(|_| EXIT_OTHER)?;
    // A peer that connects before the vault is open waits for its answer.
    vault::run(&folder.join(VAULT_FOLDER), &inbox);
    Err(EXIT_ACCEPT)
}

/// Ends the whole process at a panic in any thread (ADR 0055, item 9), in every build and without a word:
/// the text of a panic can hold what must not be printed.
fn abort_on_panic() {
    std::panic::set_hook(Box::new(|_| process::abort()));
}

/// The folder of Kexat in the home folder, which may be missing. The links in the path to it are followed
/// here and only once, so that the lock, the socket and the vault stay together when one of them changes.
///
/// # Errors
///
/// [`EXIT_FOLDER`] when the home folder belongs to another user: `sudo` keeps `HOME`, and root would
/// leave a vault there that the person cannot open. [`EXIT_OTHER`] when `HOME` is missing or not
/// absolute, because it would then depend on where the process was started, and when the home folder or
/// the folder around that of Kexat is not there.
fn folder(home: Option<OsString>) -> Result<PathBuf, u8> {
    let home = home
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .ok_or(EXIT_OTHER)?;
    if !belongs_to_me(&fs::metadata(&home).map_err(|_| EXIT_OTHER)?) {
        return Err(EXIT_FOLDER);
    }
    let folder = home.join(FOLDER);
    let (Some(around), Some(name)) = (folder.parent(), folder.file_name()) else {
        return Err(EXIT_OTHER);
    };
    let around = fs::canonicalize(around).map_err(|_| EXIT_OTHER)?;
    Ok(around.join(name))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;

    use super::*;
    use crate::run_folder::tests::Home;

    /// Tells a copy of this test program to panic.
    const PANIC: &str = "KEXATD_TEST_PANIC";

    #[test]
    fn a_panic_in_a_second_thread_ends_the_process_without_its_text() {
        if env::var_os(PANIC).is_some() {
            abort_on_panic();
            let _ = thread::spawn(|| panic!("made-up value")).join();
            // Not reached, since the whole process is gone.
            process::exit(0);
        }
        let ended = Command::new(env::current_exe().unwrap())
            .arg("--exact")
            .arg("tests::a_panic_in_a_second_thread_ends_the_process_without_its_text")
            .arg("--nocapture")
            .env(PANIC, "1")
            .output()
            .unwrap();
        // The number of SIGABRT.
        assert_eq!(ended.status.signal(), Some(6));
        let printed = [ended.stdout, ended.stderr].concat();
        assert!(!String::from_utf8_lossy(&printed).contains("made-up"));
    }

    #[test]
    fn the_folder_has_no_link_in_its_path() {
        for home in [None, Some(""), Some("."), Some("home")] {
            let refused = folder(home.map(OsString::from));
            assert_eq!(refused, Err(EXIT_OTHER), "{home:?}");
        }
        let place = Home::new("home");
        let link = place.0.join("link");
        let found = || folder(Some(link.clone().into()));
        assert_eq!(found(), Err(EXIT_OTHER));
        symlink(&place.0, &link).unwrap();
        assert_eq!(found(), Ok(place.folder()));

        // The folder around that of Kexat can be a link too.
        let around = place.folder().parent().unwrap().to_path_buf();
        fs::remove_dir(&around).unwrap();
        assert_eq!(found(), Err(EXIT_OTHER));
        symlink(&place.0, &around).unwrap();
        assert_eq!(found(), Ok(place.0.join("kexat")));
    }

    /// The root folder belongs to root, and the tests run as another user.
    #[test]
    fn the_home_folder_of_another_user_is_refused() {
        assert_eq!(folder(Some("/".into())), Err(EXIT_FOLDER));
    }
}
