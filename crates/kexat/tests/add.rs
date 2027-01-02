//! `kexat add`, `kexat list`, `kexat get`, `kexat change` and `kexat delete` with the real programs `kexat` and
//! `kexatd`. Every vault and every password is made up.
//!
//! They run on macOS only, and after `cargo build --workspace`, for the reasons that `setup.rs` gives.
//! Each output is compared as a whole with a fixed text, so no password can be in it but the one that
//! `kexat get` shows.

#![cfg(target_os = "macos")]
#![cfg(test)]

use std::fs::{self, DirBuilder, File};
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use kexat_ipc::message::{
    Fault, LONGEST_PASSWORD, Request, VaultState, read_hello, read_request, write_hello_reply,
};
use kexat_ipc::place::{FOLDER, socket_path};
use kexat_types::LONGEST_MASTER_PASSWORD;

const READY: &str = "Your vault is ready. Save made-up secrets only.";
const SAVED: &str = "The login is saved.";
const USAGE: &str = "The commands are kexat setup, kexat add [--name <name>] [--username <username>], which asks in the terminal for the password and for what is not given, and kexat add --name <name> [--username <username>] --password-stdin, which reads the password from standard input: a program that hands over a password has seen it. kexat list shows the names and the usernames of the saved logins. kexat get <name> [<username>] asks for the master password and shows one of them with its password in the terminal. kexat change <name> [<username>] asks for a new password and the master password, and puts the new password in the place of the old one. kexat delete <name> [<username>] asks for the master password and deletes the login.";
const NO_TERMINAL: &str = "Kexat asks for the master password in a terminal on macOS and has none here, so nothing was done: open a Terminal window and run the command there.";
const SHOWN_INPUT: &str = "With --password-stdin, the terminal would show the password that you type, so nothing was saved: leave --password-stdin out, and Kexat asks for the password.";
const NO_VAULT: &str = "There is no vault yet: run kexat setup first.";
const DAMAGED: &str = "Kexat cannot open the vault in ~/Library/Application Support/kexat: restart your Mac and run the command again, and only if this comes back, rename the folder vault in there to vault-old, keep it, restart your Mac and run kexat setup to start with an empty vault.";
const OLD_KEY_FILE: &str = "This Kexat does not open the key file of your vault: if a newer Kexat made the vault, install the newest Kexat. If it comes from a build without a master password, no Kexat opens it any more: rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault.";
const BROKEN_ENTRY: &str = "A master password has 15 to 128 characters, and each one is an English letter without an accent, a digit, a space or a common sign such as ! or -. What was typed did not keep to this, so nothing was sent and nothing was changed: run the command again.";
const KEY_NOT_OPENED: &str = "The vault did not open, and nothing was changed: the master password is wrong or the file vault.key is damaged, and Kexat cannot tell which. Run the command again. Nobody can open a vault without its password, so if you have forgotten it, rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault.";
const NO_LIST: &str = "The list of your logins did not arrive whole, so none of it is shown: run the command again, and if this comes back, free some space on the disk and restart your Mac.";
const NOT_SHOWN: &str = "What you asked for could not be written in full, so do not rely on what is there: run the command again.";
const HIDDEN_OUTPUT: &str = "Kexat shows a password only in a terminal window, and the output of this command goes somewhere else, so nothing was asked and nothing is shown: type the command yourself in a terminal window, without > or | behind it, and with ssh -t if you run it over ssh.";
const NO_LOGIN: &str = "No saved login has this name, or none has it with this username, so nothing is shown: run kexat list to see the names and the usernames, and write both exactly as they are saved, with the same upper and lower case. Where \\u{...} stands in a name or username, type the sign that it stands for.";
const SEVERAL_LOGINS: &str = "Several logins have this name, so no password is shown: run kexat get again with the name and one of the usernames above, or with the name and \"\" for the login without a username. Where \\u{...} stands in a name or username, type the sign that it stands for.";
const NOT_ARRIVED: &str = "The login did not arrive whole, so nothing of it is shown: run the command again, and if this comes back, free some space on the disk and restart your Mac.";
const LOGIN_EXISTS: &str = "A login with this name and this username is there already, so nothing was changed: its password may not be the one that you gave now.";
const EMPTY_PASSWORD: &str = "The password is empty, so nothing was saved.";
const LONG_TYPED: &str = "A password typed in the terminal has at most 1,000 bytes, so nothing was saved: hand over a longer one with --password-stdin.";
const PASSWORDS_DIFFER: &str =
    "The two passwords are not the same, so nothing was saved: run the command again.";
const STOPPED: &str = "The entry was stopped, so nothing was saved: run the command again.";
const SAVE_UNKNOWN: &str = "It is not known whether the login was saved: run the same command again with the same password, not a new one, which is safe, because Kexat never saves the same name and username twice, and if this comes back, free some space on the disk and restart your Mac.";
const LONG_NEW: &str = "A password typed in the terminal has at most 1,000 bytes, so nothing was changed: to save a longer one, run kexat delete for this login and then kexat add with --password-stdin.";
const NO_TARGET: &str = "No saved login has this name, or none has it with this username, so nothing was changed: run kexat list to see the names and the usernames, and write both exactly as they are saved, with the same upper and lower case. Where \\u{...} stands in a name or username, type the sign that it stands for.";
const NOT_IN_FULL: &str = "The name, or the name with this username, does not say which login you mean, so nothing was changed: run the same command again with the name and one of the usernames above, or with the name and \"\" for the login without a username. Where \\u{...} stands in a name or username, type the sign that it stands for.";
const CHANGE_UNKNOWN: &str = "It is not known whether the password was changed: run kexat get with the same name and username to see which password is saved, run this command again if it is the old one, and if this comes back, free some space on the disk and restart your Mac.";
const DELETE_UNKNOWN: &str = "It is not known whether the login was deleted: run kexat list to see whether it is still there, run this command again if it is, and if this comes back, free some space on the disk and restart your Mac.";

/// What the terminal shows before the first question of `kexat change` and of `kexat delete`, with that question.
const CHANGE: &str =
    "Change it on the website first. Kexat cannot undo this.\r\nNew password (not shown): ";
const DELETE: &str = "Kexat cannot undo this.\r\nMaster password (not shown): ";

/// A made-up password.
const PASSWORD: &str = "made-up-password-7f3a";

/// A made-up master password.
const MASTER_PASSWORD: &str = "made-up master password 7f3a";

/// The questions for what is not given.
const NAME: &str = "Name: ";
const USERNAME: &str = "Username (may be empty): ";
const ENTRY: &str = "Password (not shown): ";
const AGAIN: &str = "The same password again: ";
const MASTER: &str = "Master password (not shown): ";
const MASTER_AGAIN: &str = "Master password again (not shown): ";

/// A login with its password from standard input.
const ADD: [&str; 4] = ["add", "--name", "site", "--password-stdin"];

/// Runs the words after it, and then shows their exit code and the settings of the terminal. Ctrl-C ends
/// neither the shell nor `stty`.
const RUN: &str = r#"trap : INT; "$0" "$@"; code=$?; trap "" INT; echo "code=$code"; /bin/stty -a"#;

/// As [`RUN`], with a pipe from a file of the home folder as the input of the words, and with files there as
/// their two outputs.
const RUN_WITH_FILES: &str = r#"/bin/cat "$HOME/input" | "$0" "$@" >"$HOME/output" 2>"$HOME/error"; echo "code=$?"; /bin/stty -a"#;

/// As [`RUN`], with a file of the home folder as the standard error.
const RUN_WITH_ERROR: &str = r#""$0" "$@" 2>"$HOME/error"; echo "code=$?"; /bin/stty -a"#;

/// As [`RUN`], with an output that nobody reads.
const RUN_UNREAD: &str = r#"{ "$0" "$@"; echo "code=$?" >&2; } | :; /bin/stty -a"#;

/// As [`RUN`], with a process group of its own for the words, because macOS stops no program in the group of
/// this shell with Ctrl-Z. A shell that is not interactive can go on waiting while the words are stopped: bash
/// 3.2, which is `sh` on macOS, does. So the test lets them go on, and no shell touches the terminal before.
const RUN_IN_GROUP: &str = r#"set -m; "$0" "$@"; echo "code=$?"; /bin/stty -a"#;

/// The longest wait for anything. Only a failure takes that long.
const LIMIT: Duration = Duration::from_secs(60);

/// One test at a time, for the reason that `setup.rs` gives.
static ALONE: Mutex<()> = Mutex::new(());

/// The exit code, the standard output and the standard error of a program.
type End = (Option<i32>, String, String);

/// The end of a command that did what it was asked for.
fn done(sentence: &str) -> End {
    (Some(0), format!("{sentence}\n"), String::new())
}

/// The end of a command with this exit code and this problem.
fn problem(code: i32, sentence: &str) -> End {
    (Some(code), String::new(), format!("{sentence}\n"))
}

/// What a terminal has shown before the exit code, and that code.
fn code_of(seen: &str) -> (String, Option<i32>) {
    let (before, code) = seen.split_once("code=").unwrap();
    let (code, _) = code.split_once("\r\n").unwrap();
    (before.to_owned(), code.parse().ok())
}

/// Starts a program with a pipe for each of its three streams.
fn start(command: &mut Command) -> Child {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Ends the input of a program, and waits until it has ended and nobody holds its outputs any more.
fn end(child: Child) -> End {
    let (sender, output) = mpsc::channel();
    thread::spawn(move || sender.send(child.wait_with_output()));
    let Output {
        status,
        stdout,
        stderr,
    } = output.recv_timeout(LIMIT).unwrap().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (status.code(), text(stdout), text(stderr))
}

/// Hands this to the standard input of a program. A program that has ended before does not read it.
fn feed(child: &mut Child, input: &str) {
    let _ = child.stdin.as_mut().unwrap().write_all(input.as_bytes());
}

/// A home folder of its own with a copy of both programs. Every program of it ends with the test.
struct Home {
    path: PathBuf,
    _alone: MutexGuard<'static, ()>,
}

impl Home {
    /// The place and the copies are as in `setup.rs`.
    fn new(test: &str) -> Self {
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let path = Path::new("/private/tmp").join(format!("kexat-add-{}-{test}", process::id()));
        private(&path);
        let home = Self {
            path,
            _alone: alone,
        };
        fs::create_dir(home.path.join("bin")).unwrap();
        for program in ["kexat", "kexatd"] {
            let built = Path::new(env!("CARGO_BIN_EXE_kexat")).with_file_name(program);
            fs::copy(built, home.path.join("bin").join(program))
                .expect("cargo build --workspace comes first");
        }
        fs::create_dir_all(home.folder().parent().unwrap()).unwrap();
        home
    }

    /// A home folder with an empty vault and a `kexatd` that runs.
    fn with_vault(test: &str) -> Self {
        let home = Self::new(test);
        home.setup();
        home
    }

    /// Makes the vault.
    fn setup(&self) {
        let answers = [(MASTER, MASTER_PASSWORD), (MASTER_AGAIN, MASTER_PASSWORD)];
        assert_eq!(self.run(&["setup"], "", &answers), done(READY));
    }

    /// The folder of Kexat.
    fn folder(&self) -> PathBuf {
        self.path.join(FOLDER)
    }

    /// `kexat` with these words, and with `HOME` as its whole environment.
    fn kexat(&self, words: &[&str]) -> Command {
        let mut command = Command::new(self.path.join("bin/kexat"));
        command.args(words).env_clear().env("HOME", &self.path);
        command
    }

    /// The end of `kexat` with these words in a terminal, with `input` as its standard input and with these
    /// answers to its questions. Another question would wait for ever, and the test would fail.
    fn run(&self, words: &[&str], input: &str, answers: &[(&str, &str)]) -> End {
        fs::write(self.path.join("input"), input).unwrap();
        let mut asked = Asked::start(self, RUN_WITH_FILES, words);
        for (question, typed) in answers {
            asked.answer(question, &format!("{typed}\n"));
        }
        // Only `kexat change` sends the person to the website first.
        let is_change = answers.iter().any(|(question, _)| *question == CHANGE);
        assert_eq!(asked.seen.contains("website"), is_change, "{}", asked.seen);
        let (_, code) = code_of(&asked.end());
        let text = |name| fs::read_to_string(self.path.join(name)).unwrap();
        (code, text("output"), text("error"))
    }

    /// The end of `kexat get` with these words behind it, in a terminal that its output goes to. The master
    /// password is typed if there is one. The output is what the terminal shows after it.
    fn get(&self, words: &[&str], master_password: Option<&str>) -> End {
        let words = [&["get"], words].concat();
        let mut asked = Asked::start(self, RUN_WITH_ERROR, &words);
        if let Some(typed) = master_password {
            asked.answer(MASTER, &format!("{typed}\n"));
        }
        let (shown, code) = code_of(&asked.end_with_login());
        let shown = shown
            .rsplit_once(MASTER)
            .map_or(&*shown, |(_, after)| after);
        let shown = shown.replace("\r\n", "\n");
        let error = fs::read_to_string(self.path.join("error")).unwrap();
        (code, shown.trim_start_matches('\n').to_owned(), error)
    }

    /// The end of `kexat add` for this name and this username, with `input` as its standard input.
    fn add(&self, name: &str, username: &str, input: &str) -> End {
        let words = ["add", "--name", name, "--username", username];
        let words = [&words[..], &["--password-stdin"]].concat();
        self.run(&words, input, &[(MASTER, MASTER_PASSWORD)])
    }

    /// Kills the programs of this home. The code of `pkill` is 1 when there is none left.
    fn kill(&self) {
        let start = Instant::now();
        while start.elapsed() < LIMIT {
            let mut pkill = Command::new("/usr/bin/pkill");
            pkill.args(["-KILL", "-f"]).arg(self.path.join("bin/kexat"));
            if pkill.status().is_ok_and(|status| status.code() == Some(1)) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        self.kill();
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Makes a folder that only its owner can open.
fn private(path: &Path) {
    DirBuilder::new().mode(0o700).create(path).unwrap();
}

/// Whether a file in this folder, or in one below it, holds a made-up password as it was typed.
fn holds_password(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().any(|entry| {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            return holds_password(&entry.path());
        }
        let has_it = |bytes: Vec<u8>| {
            [PASSWORD, MASTER_PASSWORD]
                .map(str::as_bytes)
                .iter()
                .any(|password| bytes.windows(password.len()).any(|part| part == *password))
        };
        kind.is_file() && fs::read(entry.path()).is_ok_and(has_it)
    })
}

#[test]
fn a_name_and_a_username_are_saved_together_once() {
    let home = Home::with_vault("once");
    let line = format!("{PASSWORD}\n");
    assert_eq!(home.add("site", "first", &line), done(SAVED));
    assert_eq!(home.add("site", "second", &line), done(SAVED));
    let again = home.add("site", "first", "another made-up password");
    assert_eq!(again, problem(3, LOGIN_EXISTS));
    assert!(!holds_password(&home.folder()));

    // A `kexatd` that `kexat add` starts itself knows the logins too.
    home.kill();
    let refused = home.add("site", "second", &line);
    assert_eq!(refused, problem(3, LOGIN_EXISTS));
    assert_eq!(home.add("site", "", &line), done(SAVED));
}

/// Runs `kexat list`.
fn list(home: &Home) -> End {
    home.run(&["list"], "", &[(MASTER, MASTER_PASSWORD)])
}

/// What `kexat list` shows is compared as a whole, so no password is in it.
#[test]
fn the_list_shows_each_login_on_one_line() {
    let home = Home::new("list");
    assert_eq!(home.run(&["list"], "", &[]), problem(1, NO_VAULT));
    home.setup();
    let empty = (Some(0), String::new(), "No secrets saved yet.\n".to_owned());
    assert_eq!(list(&home), empty);
    for (name, username) in [
        ("site", "zoe"),
        ("Mail", "me@example.com"),
        ("site", ""),
        ("bank\u{202e}", "\u{200b}me"),
        ("site", "anna"),
    ] {
        assert_eq!(home.add(name, username, PASSWORD), done(SAVED));
    }
    let lines = [
        "bank\\u{202e}\t\\u{200b}me",
        "Mail\tme@example.com",
        "site\t",
        "site\tanna",
        "site\tzoe",
    ]
    .join("\n");
    assert_eq!(list(&home), done(&lines));
    assert!(!holds_password(&home.folder()));
    // A `kexatd` that `kexat list` starts itself knows the logins too.
    home.kill();
    assert_eq!(list(&home), done(&lines));
    assert!(!holds_password(&home.folder()));
}

#[test]
fn a_list_that_nobody_can_read_is_a_problem() {
    let home = Home::with_vault("list-closed");
    assert_eq!(home.add("site", "me", PASSWORD), done(SAVED));
    let mut unread = Asked::start(&home, RUN_UNREAD, &["list"]);
    unread.open();
    assert_end(&unread.end(), 1, NOT_SHOWN);
}

#[test]
fn a_login_is_shown_in_the_terminal_with_its_password() {
    let home = Home::new("get");
    let no_vault = (Some(1), String::new(), format!("{NO_VAULT}\n"));
    assert_eq!(home.get(&["site"], None), no_vault);
    home.setup();
    for (name, username, password) in [
        ("site", "me", PASSWORD),
        ("site", "", "made-up other 1"),
        ("bank", "anna\u{202e}", PASSWORD),
        ("--help", "me", "ab\u{1b}[2J "),
    ] {
        assert_eq!(home.add(name, username, password), done(SAVED));
    }
    let typed = Some(MASTER_PASSWORD);
    let login = |username: &str, line: &str| done(&format!("Username: {username}\n{line}"));
    let first = login("me", &format!("Password: {PASSWORD}"));
    assert_eq!(home.get(&["site", "me"], typed), first);
    let other = login("", "Password: made-up other 1");
    assert_eq!(home.get(&["site", ""], typed), other);
    let bank = login("anna\\u{202e}", &format!("Password: {PASSWORD}"));
    assert_eq!(home.get(&["bank"], typed), bank);
    // The terminal gets a password as it was saved, controls and the space at its end included.
    let odd = login("me", "Password: ab\u{1b}[2J ");
    assert_eq!(home.get(&["--help"], typed), odd);

    let several = format!("{SEVERAL_LOGINS}\n");
    let several = (Some(1), "\"\"\nme\n".to_owned(), several);
    assert_eq!(home.get(&["site"], typed), several);
    for words in [&["nobody"][..], &["Site"], &["bank", ""]] {
        assert_eq!(home.get(words, typed), problem(1, NO_LOGIN));
    }
    let wrong = home.get(&["bank"], Some("made-up Master password 7f3a"));
    assert_eq!(wrong, problem(1, KEY_NOT_OPENED));

    // `kexatd` runs on between two requests, and the database is then open in no process. The file that the
    // test itself opens shows that an open one would be found.
    let database = home.folder().join("vault/vault.db");
    signal(&home, "bin/kexatd", "-CONT");
    assert_eq!(holders(&database), "");
    let opened = File::open(&database).unwrap();
    assert_eq!(holders(&database), format!("{}\n", process::id()));
    drop(opened);
    assert!(!holds_password(&home.folder()));
    // A `kexatd` that `kexat get` starts itself knows the logins too.
    home.kill();
    assert_eq!(home.get(&["site", "me"], typed), first);
}

/// `kexat get` asks nothing and connects to nobody when its output is a file or a pipe, and when no login can
/// have the name.
#[test]
fn a_login_is_shown_in_no_file_and_no_pipe() {
    let home = Home::new("get-refused");
    let sent = made_up_kexatd(&home, VaultState::Locked);
    for words in [&["get", "site"][..], &["get", ""]] {
        assert_eq!(home.run(words, "", &[]), problem(2, HIDDEN_OUTPUT));
        let piped = end(start(&mut home.kexat(words)));
        assert_eq!(piped, problem(2, HIDDEN_OUTPUT));
        let unread = Asked::start(&home, RUN_UNREAD, words).end();
        assert_end(&unread, 2, HIDDEN_OUTPUT);
        assert!(!unread.contains(MASTER), "{unread}");
    }
    for words in [&[""][..], &["a\tb"], &["site", "a\u{1b}"]] {
        assert_eq!(home.get(words, None), problem(1, NO_LOGIN));
    }
    assert!(sent.recv_timeout(Duration::from_secs(1)).is_err());
}

#[test]
fn a_login_that_does_not_arrive_is_named() {
    let home = Home::new("get-lost");
    let sent = made_up_kexatd(&home, VaultState::Locked);
    for words in [&["site"][..], &["site", ""], &["site", "me"]] {
        let lost = home.get(words, Some(MASTER_PASSWORD));
        assert_eq!(lost, problem(1, NOT_ARRIVED));
        let asked = [words, &[MASTER_PASSWORD]].concat();
        let asked = asked.iter().map(|text| text.as_bytes().to_vec()).collect();
        assert_eq!(sent.recv_timeout(LIMIT), Ok(Some(asked)));
    }
    let broken = home.get(&["site"], Some("made-up 14 byt"));
    assert_eq!(broken, problem(1, BROKEN_ENTRY));
    assert_eq!(sent.recv_timeout(LIMIT), Ok(None));
}

/// The answers of a person who changes a password to this one.
fn to_change(new: &str) -> [(&'static str, &str); 3] {
    [(CHANGE, new), (AGAIN, new), (MASTER, MASTER_PASSWORD)]
}

/// The answer of a person who deletes a login.
const TO_DELETE: [(&str, &str); 1] = [(DELETE, MASTER_PASSWORD)];

#[test]
fn a_login_is_changed_and_then_deleted() {
    let home = Home::new("edit");
    for command in ["change", "delete"] {
        assert_eq!(home.run(&[command, "site"], "", &[]), problem(1, NO_VAULT));
    }
    home.setup();
    let bank = "bank\u{202e}";
    for (name, username) in [("site", "me"), ("site", ""), (bank, "anna")] {
        assert_eq!(home.add(name, username, "made-up old"), done(SAVED));
    }
    let shows = |words: &[&str], username: &str, password: &str| {
        let login = done(&format!("Username: {username}\nPassword: {password}"));
        assert_eq!(home.get(words, Some(MASTER_PASSWORD)), login, "{words:?}");
    };
    let change =
        |words: &[&str], new: &str| home.run(&[&["change"], words].concat(), "", &to_change(new));
    // The second time it is the same password again.
    for _ in 0..2 {
        assert_eq!(change(&["site", "me"], PASSWORD), done("Changed: site, me"));
    }
    shows(&["site", "me"], "me", PASSWORD);
    shows(&["site", ""], "", "made-up old");
    assert_eq!(change(&["site", ""], PASSWORD), done("Changed: site"));
    shows(&["site", ""], "", PASSWORD);

    // Nothing is changed when the words do not name one login in full.
    let delete = |words: &[&str]| home.run(&[&["delete"], words].concat(), "", &TO_DELETE);
    let one_of = |lines: &str| (Some(1), lines.to_owned(), format!("{NOT_IN_FULL}\n"));
    for (words, refused) in [
        (&["site"][..], one_of("\"\"\nme\n")),
        (&[bank], one_of("anna\n")),
        (&["site", "Me"], one_of("\"\"\nme\n")),
        (&["Site", "me"], problem(1, NO_TARGET)),
        (&["bank", "anna"], problem(1, NO_TARGET)),
    ] {
        assert_eq!(change(words, "made-up new"), refused, "{words:?}");
        assert_eq!(delete(words), refused, "{words:?}");
    }
    let wrong = "made-up Master password 7f3a";
    let answers = [
        (CHANGE, "made-up new"),
        (AGAIN, "made-up new"),
        (MASTER, wrong),
    ];
    let refused = home.run(&["change", "site", "me"], "", &answers);
    assert_eq!(refused, problem(1, KEY_NOT_OPENED));
    // `kexatd` finds that these two differ, so the master password is asked before.
    for other in ["made-up other", "made-up new "] {
        let answers = [
            (CHANGE, "made-up new"),
            (AGAIN, other),
            (MASTER, MASTER_PASSWORD),
        ];
        let refused = home.run(&["change", "site", "me"], "", &answers);
        assert_eq!(refused, problem(1, PASSWORDS_DIFFER));
    }
    let refused = home.run(&["delete", "site", "me"], "", &[(DELETE, wrong)]);
    assert_eq!(refused, problem(1, KEY_NOT_OPENED));
    shows(&["site", "me"], "me", PASSWORD);
    shows(&["site", ""], "", PASSWORD);
    shows(&[bank], "anna", "made-up old");

    assert_eq!(
        delete(&[bank, "anna"]),
        done("Deleted: bank\\u{202e}, anna")
    );
    assert_eq!(delete(&["site", ""]), done("Deleted: site"));
    assert_eq!(delete(&["site", ""]), one_of("me\n"));
    assert_eq!(delete(&[bank, "anna"]), problem(1, NO_TARGET));
    // A name alone does not name the one that is left, because it has a username.
    assert_eq!(delete(&["site"]), one_of("me\n"));
    shows(&["site"], "me", PASSWORD);

    // Two quotes as a saved username have a line of their own, and only the login that has them is deleted.
    for username in ["", "\"\""] {
        assert_eq!(home.add("quotes", username, "made-up old"), done(SAVED));
    }
    assert_eq!(delete(&["quotes"]), one_of("\"\"\n\\u{22}\"\n"));
    assert_eq!(delete(&["quotes", "\"\""]), done("Deleted: quotes, \"\""));
    shows(&["quotes"], "", "made-up old");
    assert!(!holds_password(&home.folder()));
}

/// Nothing is sent without two entries that a password can be, and nothing is asked for a name that no login
/// can have.
#[test]
fn a_change_is_sent_only_after_two_entries() {
    let home = Home::new("edit-entries");
    let sent = made_up_kexatd(&home, VaultState::Locked);
    let words = ["change", "site", "me"];
    let long = format!("{PASSWORD:x<1001}");
    for (answers, sentence) in [
        (&[(CHANGE, "")][..], EMPTY_PASSWORD),
        (&[(CHANGE, long.as_str())], LONG_NEW),
        (&[(CHANGE, PASSWORD), (AGAIN, "")], PASSWORDS_DIFFER),
        (&[(CHANGE, PASSWORD), (AGAIN, long.as_str())], LONG_NEW),
    ] {
        assert_eq!(home.run(&words, "", answers), problem(1, sentence));
        assert_eq!(sent.recv_timeout(LIMIT), Ok(None));
    }
    for command in ["change", "delete"] {
        for words in [
            &[command, ""][..],
            &[command, "a\tb"],
            &[command, "site", "a\u{1b}"],
        ] {
            assert_eq!(home.run(words, "", &[]), problem(1, NO_TARGET));
        }
    }
    assert!(sent.recv_timeout(Duration::from_secs(1)).is_err());
}

/// A wrong username is seen in time only when the terminal shows what arrived before it asks for anything.
#[test]
fn a_change_and_a_delete_show_the_login_before_the_first_question() {
    let home = Home::new("edit-lines");
    let sent = made_up_kexatd(&home, VaultState::Locked);
    for (words, login) in [
        (&["site", "me"][..], "Name: site\r\nUsername: me\r\n"),
        (&["site"], "Name: site\r\nNo username\r\n"),
        (&["site", ""], "Name: site\r\nNo username\r\n"),
    ] {
        for (command, question) in [("change", CHANGE), ("delete", DELETE)] {
            let mut asked = Asked::start(&home, RUN, &[&[command], words].concat());
            // No password is typed, so the command ends here.
            asked.answer(&format!("{login}{question}"), "\n");
            assert_eq!(code_of(&asked.end()).1, Some(1));
            assert_eq!(sent.recv_timeout(LIMIT), Ok(None));
        }
    }
}

#[test]
fn a_lost_answer_to_a_change_or_a_delete_is_named_and_nothing_is_sent_again() {
    let home = Home::new("edit-lost");
    let sent = made_up_kexatd(&home, VaultState::Locked);
    for login in [&["site"][..], &["site", ""], &["site", "me"]] {
        let change = [&["change"], login].concat();
        let lost = home.run(&change, "", &to_change(PASSWORD));
        assert_eq!(lost, problem(4, CHANGE_UNKNOWN));
        let asked = [login, &[PASSWORD, PASSWORD, MASTER_PASSWORD]].concat();
        let asked = asked.iter().map(|text| text.as_bytes().to_vec()).collect();
        assert_eq!(sent.recv_timeout(LIMIT), Ok(Some(asked)));

        let delete = [&["delete"], login].concat();
        let lost = home.run(&delete, "", &TO_DELETE);
        assert_eq!(lost, problem(4, DELETE_UNKNOWN));
        let asked = [&["delete"], login, &[MASTER_PASSWORD]].concat();
        let asked = asked.iter().map(|text| text.as_bytes().to_vec()).collect();
        assert_eq!(sent.recv_timeout(LIMIT), Ok(Some(asked)));
    }
    assert!(sent.recv_timeout(Duration::from_secs(1)).is_err());
}

#[test]
fn a_wrong_master_password_opens_nothing_and_saves_nothing() {
    let home = Home::with_vault("wrong");
    for wrong in ["made-up Master password 7f3a", PASSWORD] {
        for words in [&ADD[..], &["list"]] {
            let refused = home.run(words, PASSWORD, &[(MASTER, wrong)]);
            assert_eq!(refused, problem(1, KEY_NOT_OPENED));
        }
    }
    // The vault still opens, and the login was not there before.
    assert_eq!(home.add("site", "", PASSWORD), done(SAVED));
}

#[test]
fn nothing_is_saved_without_a_vault_or_a_password() {
    let home = Home::new("none");
    assert_eq!(home.run(&ADD, PASSWORD, &[]), problem(1, NO_VAULT));
    home.setup();
    assert_eq!(home.run(&ADD, "\r\n", &[]), problem(1, EMPTY_PASSWORD));
    // The same login as before, so it would be there already if it had been saved.
    assert_eq!(home.add("site", "", PASSWORD), done(SAVED));
}

/// `ps` shows the words and the environment of every program of this user, here while `kexat` holds both
/// passwords and waits for a `kexatd` that is stopped. The password of the login comes from the terminal, and
/// then from standard input.
#[test]
fn the_password_is_in_no_arguments_and_no_environment() {
    let home = Home::with_vault("ps");
    let (input, output) = (home.path.join("input"), home.path.join("output"));
    for from_input in [false, true] {
        fs::write(&input, PASSWORD).unwrap();
        fs::write(&output, "").unwrap();
        let mut asked = if from_input {
            Asked::start(&home, RUN_WITH_FILES, &ADD)
        } else {
            master_question(&home)
        };
        asked.wait_for(MASTER);
        signal(&home, "bin/kexatd", "-STOP");
        feed(&mut asked.child, &format!("{MASTER_PASSWORD}\n"));
        thread::sleep(Duration::from_millis(500));
        let ps = Command::new("/bin/ps").args(["-axwwE"]).output().unwrap();
        signal(&home, "bin/kexatd", "-CONT");
        let programs = String::from_utf8_lossy(&ps.stdout);
        for program in ["bin/kexat add", "bin/kexatd"] {
            let program = home.path.join(program);
            assert!(programs.contains(program.to_str().unwrap()));
        }
        assert!(!programs.contains(PASSWORD));
        assert!(!programs.contains(MASTER_PASSWORD));
        let seen = asked.end() + &fs::read_to_string(&output).unwrap();
        assert_end(&seen, 0, SAVED);
    }
}

/// A person who runs the tests in a terminal gives `kexat` that terminal, and it would ask there. The
/// machines of CI have none, and there this test counts. A given name changes nothing.
#[test]
fn without_a_terminal_the_command_ends_at_once() {
    if File::open("/dev/tty").is_ok() {
        return;
    }
    let home = Home::new("no-terminal");
    let asks = ["add", "--name", "site", "--username", "me"];
    for words in [
        &["add"][..],
        &asks,
        &ADD,
        &["setup"],
        &["list"],
        &["change", "site"],
        &["delete", "site"],
    ] {
        let mut child = start(&mut home.kexat(words));
        // The input stays open, so a program that reads it would wait.
        let input = child.stdin.take();
        assert_eq!(end(child), problem(2, NO_TERMINAL));
        drop(input);
    }
    assert!(!home.folder().exists());
}

/// What a made-up `kexatd` gets after the hello: the name, the username and the password of a login, if it is
/// one, the name and a given username of a login to show, to change or to delete, the two entries of the new
/// password of one to change, and the master password. It is `None` if the connection ends without one more
/// byte. A request to delete starts with the word `delete` here, so it is no request to show a login.
type Sent = Option<Vec<Vec<u8>>>;

/// A made-up `kexatd` with a vault in this state, which ends with the test program. It sends what it gets on
/// every connection to the test, and closes the connection without an answer.
fn made_up_kexatd(home: &Home, state: VaultState) -> Receiver<Sent> {
    private(&home.folder());
    private(&home.folder().join("run"));
    let listener = UnixListener::bind(socket_path(&home.path).unwrap()).unwrap();
    let (sender, logins) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            read_hello(&mut stream).unwrap();
            write_hello_reply(&mut stream, state).unwrap();
            let _ = sender.send(read_sent(&mut stream));
        }
    });
    logins
}

/// Reads what follows the hello.
fn read_sent(stream: &mut UnixStream) -> Sent {
    let mut first = [0];
    if stream.read(&mut first).unwrap() == 0 {
        return None;
    }
    let mut frame = first.as_slice().chain(stream);
    let mut password = [0; LONGEST_PASSWORD];
    let mut again = [0; LONGEST_PASSWORD];
    let mut master = [0; LONGEST_MASTER_PASSWORD];
    let request = read_request(&mut frame, 2, &mut password, &mut again, &mut master);
    let (mut fields, length) = match request {
        Ok(Request::CreateSecret {
            login,
            master_password_length,
        }) => {
            let password = password[..login.password_length].to_vec();
            (
                vec![login.name, login.username, password],
                master_password_length,
            )
        }
        Ok(Request::List {
            master_password_length,
            ..
        }) => (vec![], master_password_length),
        Ok(Request::Reveal {
            target,
            master_password_length,
        }) => (
            [target.name].into_iter().chain(target.username).collect(),
            master_password_length,
        ),
        Ok(Request::DeleteItem {
            target,
            master_password_length,
        }) => {
            let fields = [b"delete".to_vec(), target.name].into_iter();
            (
                fields.chain(target.username).collect(),
                master_password_length,
            )
        }
        Ok(Request::SetValue {
            target,
            password_length,
            again_length,
            master_password_length,
        }) => {
            let fields = [target.name].into_iter().chain(target.username);
            let new = [&password[..password_length], &again[..again_length]];
            let fields = fields.chain(new.map(<[u8]>::to_vec)).collect();
            (fields, master_password_length)
        }
        _ => panic!("another request"),
    };
    fields.push(master[..length].to_vec());
    Some(fields)
}

/// A login as the made-up `kexatd` gets it.
fn login(name: &str, username: &str, password: &str, master_password: &str) -> Sent {
    let fields = [name, username, password, master_password];
    Some(fields.map(|text| text.as_bytes().to_vec()).to_vec())
}

#[test]
fn a_lost_answer_is_named_and_the_login_is_not_sent_again() {
    let home = Home::new("lost");
    let logins = made_up_kexatd(&home, VaultState::Locked);
    let lost = home.add("site", "me", PASSWORD);
    assert_eq!(lost, problem(4, SAVE_UNKNOWN));
    assert_eq!(
        logins.recv_timeout(LIMIT),
        Ok(login("site", "me", PASSWORD, MASTER_PASSWORD))
    );
    // `kexat` has ended, so a second login would be there by now.
    assert!(logins.recv_timeout(Duration::from_secs(1)).is_err());
    // It closes the connection of a list without an answer too.
    assert_eq!(list(&home), problem(1, NO_LIST));
    let asked: Sent = Some(vec![MASTER_PASSWORD.into()]);
    assert_eq!(logins.recv_timeout(LIMIT), Ok(asked));
}

/// Each form of a command that needs a vault, for a vault that cannot open, where no question may come, and
/// for an entry that is no master password. Each entry is made up.
#[test]
fn a_command_that_cannot_go_on_sends_nothing() {
    let degraded = |reason, detail| VaultState::Degraded(Fault::new(reason, detail).unwrap());
    let broken = |entry: &str| (VaultState::Locked, Some(entry.to_owned()), BROKEN_ENTRY);
    let passwords = [(ENTRY, PASSWORD), (AGAIN, PASSWORD)];
    let new = [(CHANGE, PASSWORD), (AGAIN, PASSWORD)];
    for (state, entry, sentence) in [
        (VaultState::Uninitialized, None, NO_VAULT),
        (degraded(4, 0), None, DAMAGED),
        (degraded(5, 0), None, DAMAGED),
        (degraded(4, 9), None, OLD_KEY_FILE),
        broken(""),
        broken("made-up 14 byt"),
        broken(&format!("{MASTER_PASSWORD:x<129}")),
        // Longer than an answer in the terminal can be.
        broken(&format!("{MASTER_PASSWORD:x<1001}")),
        broken("made-up master\tpassword"),
        broken("made-up master p\u{e4}ssword"),
    ] {
        let home = Home::new("ends");
        let logins = made_up_kexatd(&home, state);
        for (words, before) in [
            (&ADD[..], &passwords[..0]),
            (
                &["add", "--name", "site", "--username", "me"][..],
                &passwords[..],
            ),
            (&["list"][..], &passwords[..0]),
            (&["change", "site"][..], &new[..]),
            (&["delete", "site", "me"][..], &passwords[..0]),
        ] {
            let answers = match &entry {
                Some(entry) => [before, &[(MASTER, entry.as_str())]].concat(),
                None => vec![],
            };
            let ended = home.run(words, PASSWORD, &answers);
            assert_eq!(ended, problem(1, sentence), "{words:?} {entry:?}");
            assert_eq!(logins.recv_timeout(LIMIT), Ok(None), "{words:?} {entry:?}");
        }
    }
}

/// The input stays open, so a program that reads it would wait.
#[test]
fn wrong_usage_reads_nothing() {
    let home = Home::new("usage");
    for words in [
        &["add", "--password-stdin"][..],
        &["add", "--username", "me", "--password-stdin"],
        &["get"],
        &["get", "site", "me", "me"],
        &["change"],
        &["delete", "site", "me", "--force"],
    ] {
        let mut child = start(&mut home.kexat(words));
        let input = child.stdin.take();
        assert_eq!(end(child), problem(2, USAGE));
        drop(input);
    }
    assert!(!home.folder().exists());
}

/// `kexat` in a terminal of its own, which `script` of macOS makes.
struct Asked {
    child: Child,
    shown: Receiver<String>,
    /// Everything that the terminal has shown.
    seen: String,
    /// The length of `seen` at the last answer.
    answered: usize,
}

impl Asked {
    /// Starts `kexat` with these words in the shell lines `run`.
    fn start(home: &Home, run: &str, words: &[&str]) -> Self {
        let mut command = Command::new("/usr/bin/script");
        command.args(["-q", "/dev/null", "/bin/sh", "-c", run]);
        command.arg(home.path.join("bin/kexat")).args(words);
        let mut child = start(command.env_clear().env("HOME", &home.path));
        let mut output = child.stdout.take().unwrap();
        let (sender, shown) = mpsc::channel();
        thread::spawn(move || {
            let mut piece = [0; 256];
            while let Ok(count @ 1..) = output.read(&mut piece) {
                // The test is over when nobody takes it.
                let _ = sender.send(String::from_utf8_lossy(&piece[..count]).into_owned());
            }
        });
        Self {
            child,
            shown,
            seen: String::new(),
            answered: 0,
        }
    }

    /// Waits for this question and types the answer. An answer that is typed earlier could be dropped
    /// when the terminal stops to show what is typed.
    fn answer(&mut self, question: &str, typed: &str) {
        self.wait_for(question);
        feed(&mut self.child, typed);
    }

    /// Waits for the question for the master password and types it.
    fn open(&mut self) {
        self.answer(MASTER, &format!("{MASTER_PASSWORD}\n"));
    }

    /// Waits until the terminal shows this after the last answer.
    fn wait_for(&mut self, text: &str) {
        let is_new = |seen: &str, from| seen.get(from..).is_some_and(|new| new.ends_with(text));
        while !is_new(&self.seen, self.answered) {
            let more = self.more(text);
            assert!(more, "{text:?} did not come, only {:?}", self.seen);
        }
        self.answered = self.seen.len();
    }

    /// Takes what the terminal shows next, in a wait for `text`. Returns `false` when `script` has ended.
    fn more(&mut self, text: &str) -> bool {
        match self.shown.recv_timeout(LIMIT) {
            Ok(piece) => self.seen += &piece,
            Err(RecvTimeoutError::Disconnected) => return false,
            Err(RecvTimeoutError::Timeout) => {
                panic!("{text:?} did not come in time, only {:?}", self.seen)
            }
        }
        true
    }

    /// Everything that the terminal has shown when the shell has ended. The password is not in it, and the
    /// terminal shows again what is typed.
    fn end(self) -> String {
        let seen = self.end_with_login();
        assert!(!seen.contains("made-up"), "{seen}");
        seen
    }

    /// The same, where the password of a login can be in it. The master password is not.
    fn end_with_login(mut self) -> String {
        while self.more("the end") {}
        end(self.child);
        assert!(!self.seen.contains(MASTER_PASSWORD), "{}", self.seen);
        assert_echo(&self.seen);
        self.seen
    }
}

/// Checks in the output of `stty` that the terminal shows what is typed.
fn assert_echo(settings: &str) {
    assert!(settings.contains(" echo "), "{settings}");
    assert!(!settings.contains(" -echo "), "{settings}");
}

/// Checks the exit code and the sentence of a `kexat` that has ended in a terminal.
fn assert_end(seen: &str, code: i32, sentence: &str) {
    assert!(seen.contains(sentence), "{seen}");
    assert!(seen.contains(&format!("code={code}\r\n")), "{seen}");
}

#[test]
fn a_person_is_asked_for_what_is_not_given() {
    let home = Home::new("asked");
    let logins = made_up_kexatd(&home, VaultState::Locked);
    let line = format!("{PASSWORD}\n");
    let name = "b\u{fc}cher";
    for (has_name, has_username) in [(false, false), (true, false), (false, true), (true, true)] {
        for username in ["me", ""] {
            let mut words = vec!["add"];
            if has_name {
                words.extend(["--name", name]);
            }
            if has_username {
                words.extend(["--username", username]);
            }
            let mut asked = Asked::start(&home, RUN, &words);
            if !has_name {
                asked.answer(NAME, &format!("{name}\n"));
            }
            if !has_username {
                asked.answer(USERNAME, &format!("{username}\n"));
            }
            asked.answer(ENTRY, &line);
            asked.answer(AGAIN, &line);
            asked.open();
            let seen = asked.end();
            assert_end(&seen, 4, SAVE_UNKNOWN);
            assert_eq!(seen.contains(NAME), !has_name, "{seen}");
            assert_eq!(seen.contains(USERNAME), !has_username, "{seen}");
            let sent = login(name, username, PASSWORD, MASTER_PASSWORD);
            assert_eq!(logins.recv_timeout(LIMIT), Ok(sent));
        }
    }
}

/// Starts `kexat add` with a given name and username, so that it asks for the passwords only.
fn password_question(home: &Home, run: &str) -> Asked {
    Asked::start(home, run, &["add", "--name", "site", "--username", "me"])
}

/// Starts `kexat add` and types the password, so that the question for the master password is next.
fn master_question(home: &Home) -> Asked {
    let mut asked = password_question(home, RUN);
    asked.answer(ENTRY, &format!("{PASSWORD}\n"));
    asked.answer(AGAIN, &format!("{PASSWORD}\n"));
    asked
}

#[test]
fn a_typed_password_arrives_as_it_was_typed() {
    let home = Home::new("bytes");
    let logins = made_up_kexatd(&home, VaultState::Locked);
    for (password, master) in [
        (
            "made-up p\u{e4}ss \u{1f511}".into(),
            "made-up 15 byte".into(),
        ),
        (
            format!("{PASSWORD:x<1000}"),
            format!("{MASTER_PASSWORD:x<128}"),
        ),
        (PASSWORD.into(), " made-up ~ words! ".into()),
    ] {
        let mut asked = password_question(&home, RUN);
        asked.answer(ENTRY, &format!("{password}\n"));
        asked.answer(AGAIN, &format!("{password}\n"));
        asked.answer(MASTER, &format!("{master}\n"));
        assert_end(&asked.end(), 4, SAVE_UNKNOWN);
        let sent = login("site", "me", &password, &master);
        assert_eq!(logins.recv_timeout(LIMIT), Ok(sent));
    }
}

#[test]
fn a_login_is_saved_only_after_two_equal_entries() {
    let home = Home::with_vault("entries");
    let line = format!("{PASSWORD}\n");

    let mut stopped = Asked::start(&home, RUN, &["add"]);
    stopped.answer(NAME, "\u{4}");
    assert_end(&stopped.end(), 1, STOPPED);

    for empty in ["\n", "\u{4}"] {
        let mut asked = password_question(&home, RUN);
        asked.answer(ENTRY, empty);
        assert_end(&asked.end(), 1, EMPTY_PASSWORD);
    }
    for other in ["another made-up password\n", "\n", "\u{4}"] {
        let mut asked = password_question(&home, RUN);
        asked.answer(ENTRY, &line);
        asked.answer(AGAIN, other);
        assert_end(&asked.end(), 1, PASSWORDS_DIFFER);
    }

    let mut saved = password_question(&home, RUN);
    saved.answer(ENTRY, &line);
    saved.answer(AGAIN, &line);
    saved.open();
    assert_end(&saved.end(), 0, SAVED);
    assert_eq!(home.add("site", "me", &line), problem(3, LOGIN_EXISTS));
}

/// The terminal holds 1,024 bytes, so Enter still fits after 1,023. After more, it is dropped, and only a
/// key such as Ctrl-C still works. Ctrl-C also drops what the terminal has not shown yet, so it is typed
/// only where no sentence is expected.
#[test]
fn a_password_that_is_too_long_for_the_terminal_is_not_saved() {
    let home = Home::with_vault("long");
    for password in [format!("{PASSWORD:x<1001}"), format!("{PASSWORD:x<1023}")] {
        let mut refused = password_question(&home, RUN);
        refused.answer(ENTRY, &format!("{password}\n"));
        assert_end(&refused.end(), 1, LONG_TYPED);
    }
    let mut ended = password_question(&home, RUN);
    ended.answer(ENTRY, &format!("{PASSWORD:x<5000}\n\u{3}"));
    assert_end(&ended.end(), 130, "");
    assert_eq!(home.add("site", "me", PASSWORD), done(SAVED));
}

/// Sends a signal to this program of this home. The command lines of `script` and of the shell hold its path
/// too, but do not start with it.
fn signal(home: &Home, program: &str, name: &str) {
    let program = format!("^{}", home.path.join(program).display());
    let mut pkill = Command::new("/usr/bin/pkill");
    assert!(
        pkill
            .args([name, "-f", &program])
            .status()
            .unwrap()
            .success()
    );
}

/// The numbers of the processes that have this file open, each on a line. Without one, `lsof` writes nothing.
fn holders(file: &Path) -> String {
    let (_, holders, _) = end(start(Command::new("/usr/sbin/lsof").arg("-t").arg(file)));
    holders
}

/// Waits until `kexat` of this home is stopped, and returns the settings of its terminal.
fn settings_when_stopped(home: &Home) -> String {
    let program = home.path.join("bin/kexat");
    let start = Instant::now();
    while start.elapsed() < LIMIT {
        let mut ps = Command::new("/bin/ps");
        ps.args(["-axww", "-o", "state=", "-o", "tty=", "-o", "command="]);
        let programs = ps.output().unwrap().stdout;
        let terminal = String::from_utf8_lossy(&programs).lines().find_map(|line| {
            let mut words = line.split_whitespace();
            let (state, terminal, path) = (words.next()?, words.next()?, words.next()?);
            let is_stopped = state.starts_with('T') && Path::new(path) == program;
            is_stopped.then(|| format!("/dev/{terminal}"))
        });
        if let Some(terminal) = terminal {
            let mut stty = Command::new("/bin/stty");
            let settings = stty.args(["-f", &terminal, "-a"]).output().unwrap();
            return String::from_utf8(settings.stdout).unwrap();
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("kexat was not stopped in time");
}

/// The exit code of a shell for a program that a signal has ended is 128 and the signal.
#[test]
fn a_signal_ends_or_stops_the_question_and_the_terminal_is_as_before() {
    let home = Home::with_vault("signals");

    let mut interrupted = password_question(&home, RUN);
    interrupted.answer(ENTRY, "made-up\u{3}");
    assert_end(&interrupted.end(), 130, "");

    let mut ended = password_question(&home, RUN);
    ended.wait_for(ENTRY);
    signal(&home, "bin/kexat add", "-TERM");
    assert_end(&ended.end(), 143, "");

    // What was typed before Ctrl-Z does not count: the question comes again.
    let line = format!("{PASSWORD}\n");
    let mut stopped = password_question(&home, RUN_IN_GROUP);
    stopped.answer(ENTRY, "made-up\u{1a}");
    assert_echo(&settings_when_stopped(&home));
    signal(&home, "bin/kexat add", "-CONT");
    stopped.answer(ENTRY, &line);
    stopped.answer(AGAIN, &line);
    stopped.answer(MASTER, "made-up\u{1a}");
    assert_echo(&settings_when_stopped(&home));
    signal(&home, "bin/kexat add", "-CONT");
    stopped.open();
    assert_end(&stopped.end(), 0, SAVED);
}

/// The end of `script` closes the terminal, here with a part of the password typed.
#[test]
fn a_closed_terminal_ends_the_question_and_nothing_is_saved() {
    let home = Home::with_vault("closed");
    let mut asked = password_question(&home, RUN);
    asked.answer(ENTRY, "made-up");
    // Nothing shows when `script` has passed it on.
    thread::sleep(Duration::from_millis(500));
    asked.child.kill().unwrap();
    asked.child.wait().unwrap();

    let program = format!("^{}", home.path.join("bin/kexat add").display());
    let start = Instant::now();
    loop {
        let mut pgrep = Command::new("/usr/bin/pgrep");
        // The code is 1 when there is none left.
        let left = pgrep.args(["-f", &program]).output().unwrap();
        if left.status.code() == Some(1) {
            break;
        }
        assert!(start.elapsed() < LIMIT, "kexat still waits");
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(home.add("site", "me", PASSWORD), done(SAVED));
}

/// The password of the login is there already, and it is not sent either.
#[test]
fn an_end_at_the_question_for_the_master_password_sends_nothing() {
    let home = Home::new("master-ends");
    let logins = made_up_kexatd(&home, VaultState::Locked);

    let mut interrupted = master_question(&home);
    interrupted.answer(MASTER, "made-up\u{3}");
    assert_end(&interrupted.end(), 130, "");
    assert_eq!(logins.recv_timeout(LIMIT), Ok(None));

    let mut ended = master_question(&home);
    ended.wait_for(MASTER);
    signal(&home, "bin/kexat add", "-TERM");
    assert_end(&ended.end(), 143, "");
    assert_eq!(logins.recv_timeout(LIMIT), Ok(None));

    let mut closed = master_question(&home);
    closed.answer(MASTER, "made-up");
    thread::sleep(Duration::from_millis(500));
    closed.child.kill().unwrap();
    closed.child.wait().unwrap();
    assert_eq!(logins.recv_timeout(LIMIT), Ok(None));
}

/// The terminal would show the password, so the command does not read it there.
#[test]
fn a_terminal_as_standard_input_is_refused() {
    let home = Home::new("shown");
    let words = ["add", "--name", "site", "--password-stdin"];
    let refused = Asked::start(&home, RUN, &words);
    assert_end(&refused.end(), 2, SHOWN_INPUT);
    assert!(!home.folder().exists());
}
