//! `kexat add` and `kexat list` with the real programs `kexat` and `kexatd`. Every vault and every password is made up.
//!
//! They run on macOS only, and after `cargo build --workspace`, for the reasons that `setup.rs` gives.
//! Each output is compared as a whole with a fixed text, so no password can be in it. Every command asks for
//! the master password in a terminal, which `script` of macOS makes here.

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
const USAGE: &str = "The commands are kexat setup, kexat add [--name <name>] [--username <username>], which asks in the terminal for the password and for what is not given, and kexat add --name <name> [--username <username>] --password-stdin, which reads the password from standard input: a program that hands over a password has seen it. kexat list shows the names and the usernames of the saved logins.";
const NO_TERMINAL: &str = "Kexat asks for the master password in a terminal on macOS and has none here, so nothing was done: open a Terminal window and run the command there.";
const SHOWN_INPUT: &str = "With --password-stdin, the terminal would show the password that you type, so nothing was saved: leave --password-stdin out, and Kexat asks for the password.";
const NO_VAULT: &str = "There is no vault yet: run kexat setup first.";
const DAMAGED: &str = "Kexat cannot open the vault in ~/Library/Application Support/kexat: restart your Mac and run the command again, and only if this comes back, rename the folder vault in there to vault-old, keep it, restart your Mac and run kexat setup to start with an empty vault.";
const OLD_KEY_FILE: &str = "This Kexat does not open the key file of your vault: if a newer Kexat made the vault, install the newest Kexat. If it comes from a build without a master password, no Kexat opens it any more: rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault.";
const BROKEN_ENTRY: &str = "A master password has 15 to 128 characters, and each one is an English letter without an accent, a digit, a space or a common sign such as ! or -. What was typed did not keep to this, so nothing was sent and nothing was changed: run the command again.";
const KEY_NOT_OPENED: &str = "The vault did not open, and nothing was changed: the master password is wrong or the file vault.key is damaged, and Kexat cannot tell which. Run the command again. Nobody can open a vault without its password, so if you have forgotten it, rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault.";
const NO_LIST: &str = "The list of your logins did not arrive whole, so none of it is shown: run the command again, and if this comes back, free some space on the disk and restart your Mac.";
const NOT_SHOWN: &str = "The list of your logins could not be written in full, so do not rely on what is there: run the command again.";
const LOGIN_EXISTS: &str = "A login with this name and this username is there already, so nothing was changed: its password may not be the one that you gave now.";
const EMPTY_PASSWORD: &str = "The password is empty, so nothing was saved.";
const LONG_TYPED: &str = "A password typed in the terminal has at most 1,000 bytes, so nothing was saved: hand over a longer one with --password-stdin.";
const PASSWORDS_DIFFER: &str =
    "The two passwords are not the same, so nothing was saved: run the command again.";
const STOPPED: &str = "The entry was stopped, so nothing was saved: run the command again.";
const SAVE_UNKNOWN: &str = "It is not known whether the login was saved: run the same command again with the same password, not a new one, which is safe, because Kexat never saves the same name and username twice, and if this comes back, free some space on the disk and restart your Mac.";

/// A made-up password of a login, and a made-up master password.
const PASSWORD: &str = "made-up-password-7f3a";
const MASTER_PASSWORD: &str = "made-up master password 7f3a";

/// The questions for what is not given.
const NAME: &str = "Name: ";
const USERNAME: &str = "Username (may be empty): ";
const ENTRY: &str = "Password (not shown): ";
const AGAIN: &str = "The same password again: ";

/// The question of every command, and the second one of `kexat setup`.
const MASTER: &str = "Master password (not shown): ";
const MASTER_AGAIN: &str = "Master password again (not shown): ";

/// Every question. None is a part of another one.
const QUESTIONS: [&str; 6] = [NAME, USERNAME, ENTRY, AGAIN, MASTER, MASTER_AGAIN];

/// The answer that opens the vault.
const OPENS: [(&str, &str); 1] = [(MASTER, MASTER_PASSWORD)];

/// The words that save one login, with its password from the terminal and from standard input.
const ADD: [&str; 5] = ["add", "--name", "site", "--username", "me"];
const ADD_FROM_INPUT: [&str; 6] = [
    "add",
    "--name",
    "site",
    "--username",
    "me",
    "--password-stdin",
];

/// Runs the words after it, and then shows their exit code and the settings of the terminal. Ctrl-C ends
/// neither the shell nor `stty`.
const RUN: &str = r#"trap : INT; "$0" "$@"; code=$?; trap "" INT; echo "code=$code"; /bin/stty -a"#;

/// As [`RUN`], with files in the home folder as the three streams of the words. So the terminal shows only the
/// questions, and each output can be compared as a whole.
const RUN_WITH_FILES: &str =
    r#""$0" "$@" <"$HOME/input" >"$HOME/output" 2>"$HOME/error"; echo "code=$?"; /bin/stty -a"#;

/// As [`RUN`], with a pipe as the standard output of the words that nobody reads.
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

    /// Makes the vault with the made-up master password.
    fn setup(&self) {
        let answers = [(MASTER, MASTER_PASSWORD), (MASTER_AGAIN, MASTER_PASSWORD)];
        assert_eq!(self.run(&["setup"], "", &answers), done(READY));
    }

    /// The folder of Kexat.
    fn folder(&self) -> PathBuf {
        self.path.join(FOLDER)
    }

    /// `kexat` with these words and without a terminal, and with `HOME` as its whole environment.
    fn kexat(&self, words: &[&str]) -> Command {
        let mut command = Command::new(self.path.join("bin/kexat"));
        command.args(words).env_clear().env("HOME", &self.path);
        command
    }

    /// The end of `kexat` with these words in a terminal and with `input` as its standard input. It has to ask
    /// exactly these questions in this order, and gets the answer beside each.
    fn run(&self, words: &[&str], input: &str, answers: &[(&str, &str)]) -> End {
        fs::write(self.path.join("input"), input).unwrap();
        let mut asked = Asked::start(self, RUN_WITH_FILES, words);
        for (question, typed) in answers {
            asked.answer(question, &line(typed));
        }
        let seen = asked.end();
        for question in QUESTIONS {
            let expected = answers.iter().filter(|answer| answer.0 == question);
            assert_eq!(
                seen.matches(question).count(),
                expected.count(),
                "{question:?} in {seen}"
            );
        }
        let (_, code) = seen.split_once("code=").unwrap();
        let (code, _) = code.split_once("\r\n").unwrap();
        let text = |name| fs::read_to_string(self.path.join(name)).unwrap();
        (code.parse().ok(), text("output"), text("error"))
    }

    /// The end of `kexat add` for this name and this username, with `input` as its standard input and with the
    /// right master password.
    fn add(&self, name: &str, username: &str, input: &str) -> End {
        let words = [
            "add",
            "--name",
            name,
            "--username",
            username,
            "--password-stdin",
        ];
        self.run(&words, input, &OPENS)
    }

    /// The end of `kexat list` with the right master password.
    fn list(&self) -> End {
        self.run(&["list"], "", &OPENS)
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

/// Whether a file in this folder, or in one below it, holds one of the two made-up passwords as it was typed.
fn holds_password(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().any(|entry| {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            return holds_password(&entry.path());
        }
        let has_one = |bytes: Vec<u8>| {
            [PASSWORD, MASTER_PASSWORD].iter().any(|password| {
                let password = password.as_bytes();
                bytes.windows(password.len()).any(|part| part == password)
            })
        };
        kind.is_file() && fs::read(entry.path()).is_ok_and(has_one)
    })
}

/// The end of `kexat list` for a vault without a login.
fn empty_list() -> End {
    (Some(0), String::new(), "No secrets saved yet.\n".to_owned())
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

/// What `kexat list` shows is compared as a whole, so no password is in it.
#[test]
fn the_list_shows_each_login_on_one_line() {
    let home = Home::new("list");
    assert_eq!(home.run(&["list"], "", &[]), problem(1, NO_VAULT));
    home.setup();
    assert_eq!(home.list(), empty_list());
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
    assert_eq!(home.list(), done(&lines));
    assert!(!holds_password(&home.folder()));
    // A `kexatd` that `kexat list` starts itself knows the logins too.
    home.kill();
    assert_eq!(home.list(), done(&lines));
    assert!(!holds_password(&home.folder()));
}

#[test]
fn a_list_that_nobody_can_read_is_a_problem() {
    let home = Home::with_vault("list-closed");
    assert_eq!(home.add("site", "me", PASSWORD), done(SAVED));
    let mut unread = Asked::start(&home, RUN_UNREAD, &["list"]);
    unread.answer(MASTER, &line(MASTER_PASSWORD));
    assert_end(&unread.end(), 1, NOT_SHOWN);
}

/// Without a vault or a password, the master password is not asked for.
#[test]
fn nothing_is_saved_without_a_vault_or_a_password() {
    let home = Home::new("none");
    let add = |input, answers| home.run(&ADD_FROM_INPUT, input, answers);
    assert_eq!(add(PASSWORD, &[]), problem(1, NO_VAULT));
    home.setup();
    assert_eq!(add("\r\n", &[]), problem(1, EMPTY_PASSWORD));
    assert_eq!(home.list(), empty_list());
    assert_eq!(add(PASSWORD, &OPENS), done(SAVED));
}

/// [`Home::run`] also checks that no second question follows a wrong master password.
#[test]
fn a_wrong_master_password_opens_nothing_and_saves_nothing() {
    let home = Home::with_vault("wrong");
    let refused = problem(1, KEY_NOT_OPENED);
    for wrong in [
        "made-up master password 7f3b",
        "made-up Master password 7f3a",
        "made-up master password 7f3a ",
    ] {
        let answers = [(MASTER, wrong)];
        assert_eq!(home.run(&ADD_FROM_INPUT, PASSWORD, &answers), refused);
        assert_eq!(home.run(&["list"], "", &answers), refused);
    }
    assert_eq!(home.list(), empty_list());
    // The password of a login opens nothing either, and the vault is as good as before.
    assert_eq!(home.add("site", "me", PASSWORD), done(SAVED));
    let answers = [(MASTER, PASSWORD)];
    assert_eq!(home.run(&["list"], "", &answers), refused);
    assert_eq!(home.list(), done("site\tme"));
}

/// `ps` shows the words and the environment of every program of this user, here while `kexat` holds both
/// passwords and waits for a `kexatd` that is stopped.
#[test]
fn the_passwords_are_in_no_arguments_and_no_environment() {
    let home = Home::with_vault("ps");
    let mut asked = master_question(&home, RUN);
    asked.wait_for(MASTER);
    signal(&home, "bin/kexatd", "-STOP");
    feed(&mut asked.child, &line(MASTER_PASSWORD));
    thread::sleep(Duration::from_millis(500));
    let ps = Command::new("/bin/ps").args(["-axwwE"]).output().unwrap();
    signal(&home, "bin/kexatd", "-CONT");
    let programs = String::from_utf8_lossy(&ps.stdout);
    for program in ["bin/kexat add", "bin/kexatd"] {
        let program = home.path.join(program);
        assert!(programs.contains(program.to_str().unwrap()));
    }
    for password in [PASSWORD, MASTER_PASSWORD] {
        assert!(!programs.contains(password));
    }
    assert_end(&asked.end(), 0, SAVED);
}

/// A person who runs the tests in a terminal gives `kexat` that terminal, and it would ask there. The
/// machines of CI have none, and there this test counts. A given name changes nothing, and neither does a
/// password on standard input.
#[test]
fn without_a_terminal_every_command_ends_at_once() {
    if File::open("/dev/tty").is_ok() {
        return;
    }
    let home = Home::new("no-terminal");
    for words in [&["setup"][..], &["add"], &ADD, &ADD_FROM_INPUT, &["list"]] {
        let mut child = start(&mut home.kexat(words));
        // The input stays open, so a program that reads it would wait.
        let input = child.stdin.take();
        assert_eq!(end(child), problem(2, NO_TERMINAL), "{words:?}");
        drop(input);
    }
    assert!(!home.folder().exists());
    assert!(!runs(&home, "bin/kexatd"));
}

/// What a made-up `kexatd` gets on one connection after the hello. For a login these are the name, the
/// username, the password and the master password, and for a list the master password alone. It is `None` if
/// the connection ends without one more byte.
type Sent = Option<Vec<Vec<u8>>>;

/// A made-up `kexatd` whose vault is in this state, which ends with the test program. It hands on what it gets
/// on each connection, and then closes that connection without an answer.
fn made_up_kexatd(home: &Home, state: VaultState) -> Receiver<Sent> {
    private(&home.folder());
    private(&home.folder().join("run"));
    let listener = UnixListener::bind(socket_path(&home.path).unwrap()).unwrap();
    let (sender, connections) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            read_hello(&mut stream).unwrap();
            write_hello_reply(&mut stream, state).unwrap();
            // The test is over when nobody takes it.
            let _ = sender.send(read_sent(&mut stream));
        }
    });
    connections
}

/// Reads what follows the hello.
fn read_sent(stream: &mut UnixStream) -> Sent {
    let mut first = [0];
    if stream.read(&mut first).unwrap() == 0 {
        return None;
    }
    let mut password = [0; LONGEST_PASSWORD];
    let mut master_password = [0; LONGEST_MASTER_PASSWORD];
    let mut frame = first.as_slice().chain(stream);
    let request = read_request(&mut frame, 2, &mut password, &mut master_password).unwrap();
    Some(match request {
        Request::CreateSecret {
            login,
            master_password_length,
        } => vec![
            login.name,
            login.username,
            password[..login.password_length].to_vec(),
            master_password[..master_password_length].to_vec(),
        ],
        Request::List {
            master_password_length,
            ..
        } => vec![master_password[..master_password_length].to_vec()],
        Request::Setup { .. } => panic!("no test sets up a made-up vault"),
    })
}

/// These fields as the made-up `kexatd` gets them.
fn sent(fields: &[&str]) -> Sent {
    Some(fields.iter().map(|text| text.as_bytes().to_vec()).collect())
}

/// A request that came twice would stand before that of the list.
#[test]
fn a_lost_answer_is_named_and_the_login_is_not_sent_again() {
    let home = Home::new("lost");
    let connections = made_up_kexatd(&home, VaultState::Locked);
    let lost = home.add("site", "me", PASSWORD);
    assert_eq!(lost, problem(4, SAVE_UNKNOWN));
    let login = sent(&["site", "me", PASSWORD, MASTER_PASSWORD]);
    assert_eq!(connections.recv_timeout(LIMIT), Ok(login));
    // It closes the connection of a list without an answer too.
    assert_eq!(home.list(), problem(1, NO_LIST));
    let list = sent(&[MASTER_PASSWORD]);
    assert_eq!(connections.recv_timeout(LIMIT), Ok(list));
    // `kexat` has ended, so another connection would be there by now.
    assert!(connections.recv_timeout(Duration::from_secs(1)).is_err());
}

/// Questions, each with the answer beside it.
type Answers = Vec<(&'static str, &'static str)>;

/// Each form of the commands that need a vault, with the questions before the one for the master password.
fn forms() -> [(&'static [&'static str], Answers); 3] {
    [
        (&ADD_FROM_INPUT, vec![]),
        (&ADD, vec![(ENTRY, PASSWORD), (AGAIN, PASSWORD)]),
        (&["list"], vec![]),
    ]
}

/// [`Home::run`] checks that no question comes, not even for the password of the login.
#[test]
fn a_vault_that_cannot_open_ends_the_command_before_anything_is_typed() {
    for (test, state, sentence) in [
        ("state-none", VaultState::Uninitialized, NO_VAULT),
        ("state-damaged", degraded(5, 0), DAMAGED),
        ("state-damaged-key", degraded(4, 0), DAMAGED),
        ("state-old-key", degraded(4, 9), OLD_KEY_FILE),
    ] {
        let home = Home::new(test);
        let connections = made_up_kexatd(&home, state);
        for (words, _) in forms() {
            let ended = home.run(words, PASSWORD, &[]);
            assert_eq!(ended, problem(1, sentence), "{words:?}");
            assert_eq!(connections.recv_timeout(LIMIT), Ok(None), "{words:?}");
        }
    }
}

/// The state of a vault that does not open for this reason.
fn degraded(reason: u16, detail: u32) -> VaultState {
    VaultState::Degraded(Fault::new(reason, detail).unwrap())
}

/// Each entry is made up.
#[test]
fn an_entry_that_is_no_master_password_sends_nothing() {
    let home = Home::new("broken");
    let connections = made_up_kexatd(&home, VaultState::Locked);
    let entries = [
        String::new(),
        "made-up 14 byt".into(),
        format!("{MASTER_PASSWORD:x<129}"),
        // Longer than an answer in the terminal can be.
        format!("{MASTER_PASSWORD:x<1001}"),
        "made-up master\tpassword".into(),
        "made-up master p\u{e4}ssword".into(),
    ];
    for (words, before) in forms() {
        for entry in &entries {
            let mut answers = before.clone();
            answers.push((MASTER, entry));
            let ended = home.run(words, PASSWORD, &answers);
            assert_eq!(ended, problem(1, BROKEN_ENTRY), "{words:?} {entry:?}");
            let got = connections.recv_timeout(LIMIT);
            assert_eq!(got, Ok(None), "{words:?} {entry:?}");
        }
    }
}

/// The shortest and the longest one, and one with a space at both ends. Each is made up.
#[test]
fn a_master_password_arrives_as_it_was_typed() {
    let home = Home::new("master-bytes");
    let connections = made_up_kexatd(&home, VaultState::Locked);
    for password in [
        "made-up 15 byte",
        &format!("{MASTER_PASSWORD:x<128}"),
        " made-up ~ words! ",
    ] {
        let answers = [(MASTER, password)];
        let lost = home.run(&ADD_FROM_INPUT, PASSWORD, &answers);
        assert_eq!(lost, problem(4, SAVE_UNKNOWN));
        let login = sent(&["site", "me", PASSWORD, password]);
        assert_eq!(connections.recv_timeout(LIMIT), Ok(login));
        let lost = home.run(&["list"], "", &answers);
        assert_eq!(lost, problem(1, NO_LIST));
        assert_eq!(connections.recv_timeout(LIMIT), Ok(sent(&[password])));
    }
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

    /// Everything that the terminal has shown when the shell has ended. No password is in it, not even a
    /// part: each one here has "made-up" in it, and no sentence that the terminal shows in these tests does.
    /// And the terminal shows again what is typed.
    fn end(mut self) -> String {
        while self.more("the end") {}
        end(self.child);
        assert!(!self.seen.contains("made-up"), "{}", self.seen);
        assert_echo(&self.seen);
        self.seen
    }
}

/// This text and Enter.
fn line(text: &str) -> String {
    format!("{text}\n")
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
    let connections = made_up_kexatd(&home, VaultState::Locked);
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
                asked.answer(NAME, &line(name));
            }
            if !has_username {
                asked.answer(USERNAME, &line(username));
            }
            asked.answer(ENTRY, &line(PASSWORD));
            asked.answer(AGAIN, &line(PASSWORD));
            asked.answer(MASTER, &line(MASTER_PASSWORD));
            let seen = asked.end();
            assert_end(&seen, 4, SAVE_UNKNOWN);
            assert_eq!(seen.contains(NAME), !has_name, "{seen}");
            assert_eq!(seen.contains(USERNAME), !has_username, "{seen}");
            let login = sent(&[name, username, PASSWORD, MASTER_PASSWORD]);
            assert_eq!(connections.recv_timeout(LIMIT), Ok(login));
        }
    }
}

/// Starts `kexat add` with a given name and username, so that it asks for the two passwords only.
fn password_question(home: &Home, run: &str) -> Asked {
    Asked::start(home, run, &ADD)
}

/// As [`password_question`], with the password of the login typed twice, so that the question for the master
/// password is next.
fn master_question(home: &Home, run: &str) -> Asked {
    let mut asked = password_question(home, run);
    asked.answer(ENTRY, &line(PASSWORD));
    asked.answer(AGAIN, &line(PASSWORD));
    asked
}

#[test]
fn a_typed_password_arrives_as_it_was_typed() {
    let home = Home::new("bytes");
    let connections = made_up_kexatd(&home, VaultState::Locked);
    for password in [
        "made-up p\u{e4}ss \u{1f511}".into(),
        format!("{PASSWORD:x<1000}"),
    ] {
        let mut asked = password_question(&home, RUN);
        asked.answer(ENTRY, &line(&password));
        asked.answer(AGAIN, &line(&password));
        asked.answer(MASTER, &line(MASTER_PASSWORD));
        assert_end(&asked.end(), 4, SAVE_UNKNOWN);
        let login = sent(&["site", "me", &password, MASTER_PASSWORD]);
        assert_eq!(connections.recv_timeout(LIMIT), Ok(login));
    }
}

/// An end before the question for the master password shows that this question comes last.
#[test]
fn a_login_is_saved_only_after_two_equal_entries() {
    let home = Home::with_vault("entries");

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
        asked.answer(ENTRY, &line(PASSWORD));
        asked.answer(AGAIN, other);
        assert_end(&asked.end(), 1, PASSWORDS_DIFFER);
    }

    let mut saved = master_question(&home, RUN);
    saved.answer(MASTER, &line(MASTER_PASSWORD));
    assert_end(&saved.end(), 0, SAVED);
    let again = home.add("site", "me", PASSWORD);
    assert_eq!(again, problem(3, LOGIN_EXISTS));
}

/// The terminal holds 1,024 bytes, so Enter still fits after 1,023. After more, it is dropped, and only a
/// key such as Ctrl-C still works. Ctrl-C also drops what the terminal has not shown yet, so it is typed
/// only where no sentence is expected.
#[test]
fn a_password_that_is_too_long_for_the_terminal_is_not_saved() {
    let home = Home::with_vault("long");
    for password in [format!("{PASSWORD:x<1001}"), format!("{PASSWORD:x<1023}")] {
        let mut refused = password_question(&home, RUN);
        refused.answer(ENTRY, &line(&password));
        assert_end(&refused.end(), 1, LONG_TYPED);
    }
    let mut ended = password_question(&home, RUN);
    ended.answer(ENTRY, &format!("{PASSWORD:x<5000}\n\u{3}"));
    assert_end(&ended.end(), 130, "");
    assert_eq!(home.add("site", "me", PASSWORD), done(SAVED));
}

/// The pattern that only the processes of this program of this home match, such as `bin/kexat add`. The command
/// lines of `script` and of the shell hold its path too, but do not start with it.
fn pattern(home: &Home, program: &str) -> String {
    format!("^{}", home.path.join(program).display())
}

/// Sends a signal to this program of this home.
fn signal(home: &Home, program: &str, name: &str) {
    let mut pkill = Command::new("/usr/bin/pkill");
    pkill.args([name, "-f", &pattern(home, program)]);
    assert!(pkill.status().unwrap().success());
}

/// Whether this program of this home runs. The code of `pgrep` is 1 when there is none.
fn runs(home: &Home, program: &str) -> bool {
    let mut pgrep = Command::new("/usr/bin/pgrep");
    let found = pgrep.args(["-f", &pattern(home, program)]).output();
    found.unwrap().status.code() != Some(1)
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
    let mut stopped = password_question(&home, RUN_IN_GROUP);
    for (question, typed) in [(ENTRY, PASSWORD), (AGAIN, PASSWORD), OPENS[0]] {
        stopped.answer(question, "made-up\u{1a}");
        assert_echo(&settings_when_stopped(&home));
        signal(&home, "bin/kexat add", "-CONT");
        stopped.answer(question, &line(typed));
    }
    assert_end(&stopped.end(), 0, SAVED);
}

/// Closes the terminal of `kexat add` with the end of `script`, here with a part of a password typed, and waits
/// until `kexat` has ended too.
fn close(home: &Home, mut asked: Asked, question: &str) {
    asked.answer(question, "made-up");
    // Nothing shows when `script` has passed it on.
    thread::sleep(Duration::from_millis(500));
    asked.child.kill().unwrap();
    asked.child.wait().unwrap();
    let start = Instant::now();
    while runs(home, "bin/kexat add") {
        assert!(start.elapsed() < LIMIT, "kexat still waits");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_closed_terminal_ends_the_question_and_nothing_is_saved() {
    let home = Home::with_vault("closed");
    close(&home, password_question(&home, RUN), ENTRY);
    close(&home, master_question(&home, RUN), MASTER);
    assert_eq!(home.add("site", "me", PASSWORD), done(SAVED));
}

/// The password of the login is there already, and it is not sent either.
#[test]
fn an_end_at_the_question_for_the_master_password_sends_nothing() {
    let home = Home::new("master-ends");
    let connections = made_up_kexatd(&home, VaultState::Locked);

    let mut interrupted = master_question(&home, RUN);
    interrupted.answer(MASTER, "made-up\u{3}");
    assert_end(&interrupted.end(), 130, "");
    assert_eq!(connections.recv_timeout(LIMIT), Ok(None));

    let mut ended = master_question(&home, RUN);
    ended.wait_for(MASTER);
    signal(&home, "bin/kexat add", "-TERM");
    assert_end(&ended.end(), 143, "");
    assert_eq!(connections.recv_timeout(LIMIT), Ok(None));

    close(&home, master_question(&home, RUN), MASTER);
    assert_eq!(connections.recv_timeout(LIMIT), Ok(None));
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
