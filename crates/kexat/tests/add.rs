//! `kexat add` and `kexat list` with the real programs `kexat` and `kexatd`. Every vault and every password is made up.
//!
//! They run on macOS only, and after `cargo build --workspace`, for the reasons that `setup.rs` gives.
//! Each output is compared as a whole with a fixed text, so no password can be in it.

#![cfg(target_os = "macos")]
#![cfg(test)]

use std::fs::{self, DirBuilder, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use kexat_ipc::message::{
    LONGEST_PASSWORD, Request, VaultState, read_hello, read_request, write_hello_reply,
};
use kexat_ipc::place::{FOLDER, socket_path};

const READY: &str = "Your vault is ready. Save made-up secrets only.";
const SAVED: &str = "The login is saved.";
const USAGE: &str = "The commands are kexat setup, kexat add [--name <name>] [--username <username>], which asks in the terminal for the password and for what is not given, and kexat add --name <name> [--username <username>] --password-stdin, which reads the password from standard input: a program that hands over a password has seen it. kexat list shows the names and the usernames of the saved logins.";
const NO_TERMINAL: &str = "Kexat asks only in a terminal on macOS and has none here, so nothing was saved: use kexat add --name <name> [--username <username>] --password-stdin, with the password on standard input.";
const SHOWN_INPUT: &str = "With --password-stdin, the terminal would show the password that you type, so nothing was saved: leave --password-stdin out, and Kexat asks for the password.";
const NO_VAULT: &str = "There is no vault yet: run kexat setup first.";
const NO_LIST: &str = "The list of your logins did not arrive whole, so none of it is shown: run the command again, and if this comes back, free some space on the disk and restart your Mac.";
const NOT_SHOWN: &str = "The list of your logins could not be written in full, so do not rely on what is there: run the command again.";
const LOGIN_EXISTS: &str = "A login with this name and this username is there already, so nothing was changed: its password may not be the one that you gave now.";
const EMPTY_PASSWORD: &str = "The password is empty, so nothing was saved.";
const LONG_TYPED: &str = "A password typed in the terminal has at most 1,000 bytes, so nothing was saved: hand over a longer one with --password-stdin.";
const PASSWORDS_DIFFER: &str =
    "The two passwords are not the same, so nothing was saved: run the command again.";
const STOPPED: &str = "The entry was stopped, so nothing was saved: run the command again.";
const SAVE_UNKNOWN: &str = "It is not known whether the login was saved: run the same command again with the same password, not a new one, which is safe, because Kexat never saves the same name and username twice, and if this comes back, free some space on the disk and restart your Mac.";

/// A made-up password.
const PASSWORD: &str = "made-up-password-7f3a";

/// The questions for what is not given.
const NAME: &str = "Name: ";
const USERNAME: &str = "Username (may be empty): ";
const ENTRY: &str = "Password (not shown): ";
const AGAIN: &str = "The same password again: ";

/// Runs the words after it, and then shows their exit code and the settings of the terminal. Ctrl-C ends
/// neither the shell nor `stty`.
const RUN: &str = r#"trap : INT; "$0" "$@"; code=$?; trap "" INT; echo "code=$code"; /bin/stty -a"#;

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
        assert_eq!(end(start(&mut home.kexat(&["setup"]))), done(READY));
        home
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

    /// The end of `kexat add` for this name and this username, with `input` as its standard input.
    fn add(&self, name: &str, username: &str, input: &str) -> End {
        let words = ["add", "--name", name, "--username", username];
        let mut child = start(self.kexat(&words).arg("--password-stdin"));
        feed(&mut child, input);
        end(child)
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

/// Whether a file in this folder, or in one below it, holds the made-up password as it was typed.
fn holds_password(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().any(|entry| {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            return holds_password(&entry.path());
        }
        let password = PASSWORD.as_bytes();
        let has_it = |bytes: Vec<u8>| bytes.windows(password.len()).any(|part| part == password);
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
    end(start(&mut home.kexat(&["list"])))
}

/// What `kexat list` shows is compared as a whole, so no password is in it.
#[test]
fn the_list_shows_each_login_on_one_line() {
    let home = Home::new("list");
    assert_eq!(list(&home), problem(1, NO_VAULT));
    assert_eq!(end(start(&mut home.kexat(&["setup"]))), done(READY));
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
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    let mut command = home.kexat(&["list"]);
    command.stdin(Stdio::null()).stdout(writer);
    let child = command.stderr(Stdio::piped()).spawn().unwrap();
    assert_eq!(end(child), problem(1, NOT_SHOWN));
}

#[test]
fn nothing_is_saved_without_a_vault_or_a_password() {
    let home = Home::new("none");
    assert_eq!(home.add("site", "me", PASSWORD), problem(1, NO_VAULT));
    assert_eq!(end(start(&mut home.kexat(&["setup"]))), done(READY));
    assert_eq!(home.add("site", "me", "\r\n"), problem(1, EMPTY_PASSWORD));
    assert_eq!(home.add("site", "me", PASSWORD), done(SAVED));
}

/// `ps` shows the words and the environment of every program of this user, here while `kexat` holds the
/// password and waits for the end of its input.
#[test]
fn the_password_is_in_no_arguments_and_no_environment() {
    let home = Home::with_vault("ps");
    let mut child = start(&mut home.kexat(&["add", "--name", "site", "--password-stdin"]));
    feed(&mut child, PASSWORD);
    thread::sleep(Duration::from_millis(500));
    let ps = Command::new("/bin/ps").args(["-axwwE"]).output().unwrap();
    let programs = String::from_utf8_lossy(&ps.stdout);
    for program in ["bin/kexat add", "bin/kexatd"] {
        let program = home.path.join(program);
        assert!(programs.contains(program.to_str().unwrap()));
    }
    assert!(!programs.contains(PASSWORD));
    assert_eq!(end(child), done(SAVED));
}

/// A person who runs the tests in a terminal gives `kexat` that terminal, and it would ask there. The
/// machines of CI have none, and there this test counts. A given name changes nothing.
#[test]
fn without_a_terminal_the_command_ends_at_once() {
    if File::open("/dev/tty").is_ok() {
        return;
    }
    let home = Home::new("no-terminal");
    for words in [&["add"][..], &["add", "--name", "site", "--username", "me"]] {
        let mut child = start(&mut home.kexat(words));
        // The input stays open, so a program that reads it would wait.
        let input = child.stdin.take();
        assert_eq!(end(child), problem(2, NO_TERMINAL));
        drop(input);
    }
    assert!(!home.folder().exists());
}

/// A made-up `kexatd` with an open vault, which ends with the test program. It sends the name, the username
/// and the password of every login to the test, and closes the connection without an answer.
fn made_up_kexatd(home: &Home) -> Receiver<[Vec<u8>; 3]> {
    private(&home.folder());
    private(&home.folder().join("run"));
    let listener = UnixListener::bind(socket_path(&home.path).unwrap()).unwrap();
    let (sender, logins) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            read_hello(&mut stream).unwrap();
            write_hello_reply(&mut stream, VaultState::Unlocked).unwrap();
            let mut password = [0; LONGEST_PASSWORD];
            if let Ok(Request::CreateSecret(login)) = read_request(&mut stream, 2, &mut password) {
                let password = password[..login.password_length].to_vec();
                let _ = sender.send([login.name, login.username, password]);
            }
        }
    });
    logins
}

/// A login as the made-up `kexatd` gets it.
fn login(name: &str, username: &str, password: &str) -> [Vec<u8>; 3] {
    [name, username, password].map(|text| text.as_bytes().to_vec())
}

#[test]
fn a_lost_answer_is_named_and_the_login_is_not_sent_again() {
    let home = Home::new("lost");
    let logins = made_up_kexatd(&home);
    let lost = home.add("site", "me", PASSWORD);
    assert_eq!(lost, problem(4, SAVE_UNKNOWN));
    assert_eq!(
        logins.recv_timeout(LIMIT),
        Ok(login("site", "me", PASSWORD))
    );
    // `kexat` has ended, so a second login would be there by now.
    assert!(logins.recv_timeout(Duration::from_secs(1)).is_err());
    // It closes the connection of a list without an answer too.
    assert_eq!(list(&home), problem(1, NO_LIST));
}

/// The input stays open, so a program that reads it would wait.
#[test]
fn wrong_usage_reads_nothing() {
    let home = Home::new("usage");
    for words in [
        &["add", "--password-stdin"][..],
        &["add", "--username", "me", "--password-stdin"],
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
    fn end(mut self) -> String {
        while self.more("the end") {}
        end(self.child);
        assert!(!self.seen.contains("made-up"), "{}", self.seen);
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
    let logins = made_up_kexatd(&home);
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
            let seen = asked.end();
            assert_end(&seen, 4, SAVE_UNKNOWN);
            assert_eq!(seen.contains(NAME), !has_name, "{seen}");
            assert_eq!(seen.contains(USERNAME), !has_username, "{seen}");
            let sent = login(name, username, PASSWORD);
            assert_eq!(logins.recv_timeout(LIMIT), Ok(sent));
        }
    }
}

/// Starts `kexat add` with a given name and username, so that it asks for the password only.
fn password_question(home: &Home, run: &str) -> Asked {
    Asked::start(home, run, &["add", "--name", "site", "--username", "me"])
}

#[test]
fn a_typed_password_arrives_as_it_was_typed() {
    let home = Home::new("bytes");
    let logins = made_up_kexatd(&home);
    for password in [
        "made-up p\u{e4}ss \u{1f511}".into(),
        format!("{PASSWORD:x<1000}"),
    ] {
        let mut asked = password_question(&home, RUN);
        asked.answer(ENTRY, &format!("{password}\n"));
        asked.answer(AGAIN, &format!("{password}\n"));
        assert_end(&asked.end(), 4, SAVE_UNKNOWN);
        let sent = login("site", "me", &password);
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

/// Sends a signal to `kexat add` of this home. The command lines of `script` and of the shell hold its path
/// too, but do not start with it.
fn signal(home: &Home, name: &str) {
    let program = format!("^{}", home.path.join("bin/kexat add").display());
    let mut pkill = Command::new("/usr/bin/pkill");
    assert!(
        pkill
            .args([name, "-f", &program])
            .status()
            .unwrap()
            .success()
    );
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
    signal(&home, "-TERM");
    assert_end(&ended.end(), 143, "");

    // What was typed before Ctrl-Z does not count: the question comes again.
    let line = format!("{PASSWORD}\n");
    let mut stopped = password_question(&home, RUN_IN_GROUP);
    stopped.answer(ENTRY, "made-up\u{1a}");
    assert_echo(&settings_when_stopped(&home));
    signal(&home, "-CONT");
    stopped.answer(ENTRY, &line);
    stopped.answer(AGAIN, &line);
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

/// The terminal would show the password, so the command does not read it there.
#[test]
fn a_terminal_as_standard_input_is_refused() {
    let home = Home::new("shown");
    let words = ["add", "--name", "site", "--password-stdin"];
    let refused = Asked::start(&home, RUN, &words);
    assert_end(&refused.end(), 2, SHOWN_INPUT);
    assert!(!home.folder().exists());
}
