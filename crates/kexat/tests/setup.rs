//! `kexat setup` with the real programs `kexat` and `kexatd`. Every vault here is made up.
//!
//! They run on macOS only: elsewhere the user of a peer is not known, and `kexatd` lets nobody in.
//! Cargo does not build `kexatd` for the tests of this package, so `cargo build --workspace` comes
//! first, as in the list of AGENTS.md section 4. An older `kexatd` in the same place would be tested.
//!
//! Each output is compared as a whole with a fixed text. So none of them holds a key, a second line or the
//! real home folder. A test in `problem.rs` keeps every path but `~/Library/Application Support/kexat` out
//! of the fixed texts. What the terminal shows is compared too, so the typed password is nowhere.

#![cfg(target_os = "macos")]
#![cfg(test)]

use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, File, Permissions};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, symlink};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{self, ChildStdin, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::{io, iter, thread};

use kexat_ipc::message::{
    Fault, LONGEST_PASSWORD, Request, SetupError, VaultState, read_hello, read_hello_reply,
    read_request, read_setup_reply, write_hello, write_hello_reply, write_setup,
};
use kexat_ipc::place::{EXIT_RUNNING, FOLDER, socket_path};
use kexat_ipc::stream::HELLO_TIME;
use kexat_types::{LONGEST_MASTER_PASSWORD, MasterPassword};

const READY: &str = "Your vault is ready. Save made-up secrets only.";
const VAULT_EXISTS: &str = "You have a vault already, so nothing was changed: if you have forgotten its master password, rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup again.";
const OTHERS_HOME: &str = "The home folder in use belongs to another user of this Mac, so nothing was done: run the command again without sudo.";
const NO_PROGRAM: &str =
    "The program kexatd, which Kexat needs, was not found: install Kexat again.";
const NOT_STARTED: &str = "The program kexatd did not start or ended too early: free some space on the disk, restart your Mac and run the command again, and if this comes back, install Kexat again.";
const NO_PLACE: &str = "Kexat has no place for its folder ~/Library/Application Support/kexat, so nothing was done: make sure that the folder Application Support is there and that you can open it, and run the command again.";
const LONG_PATH: &str = "The full path of the folder ~/Library/Application Support/kexat is too long for Kexat, so nothing was done.";
const WRONG_FOLDER: &str = "Kexat cannot use the folder ~/Library/Application Support/kexat: do not delete it, because a vault may be in it, but rename it to kexat-old, keep it, and run kexat setup again to start with an empty vault.";
const OTHER_BUILD: &str = "The programs kexat and kexatd are not of the same version: restart your Mac and run the command again, and if this comes back, install Kexat again.";
const DAMAGED: &str = "Kexat cannot open the vault in ~/Library/Application Support/kexat: restart your Mac and run the command again, and only if this comes back, rename the folder vault in there to vault-old, keep it, restart your Mac and run kexat setup to start with an empty vault.";
const NOT_SAVED: &str = "No vault was made: free some space on the disk, close other programs and run kexat setup again, and if this comes back, move vault.new out of ~/Library/Application Support/kexat, if it is there, and run kexat setup once more.";
const ANSWER_LOST: &str = "The answer to this setup was lost, but there is a vault: run kexat list to see whether your master password opens it.";
const UNKNOWN: &str = "The answer to this setup was lost, so it is not known whether there is a vault: run kexat setup again to find out.";
const NOT_READY: &str = "The setup did not finish and there is no vault yet: run kexat setup again, and if this comes back, restart your Mac.";
const NO_TERMINAL: &str = "Kexat asks for the master password in a terminal on macOS and has none here, so nothing was done: open a Terminal window and run the command there.";
const BROKEN_ENTRY: &str = "A master password has 15 to 128 characters, and each one is an English letter without an accent, a digit, a space or a common sign such as ! or -. An entry did not keep to this, so no vault was made: run kexat setup again.";
const ENTRIES_DIFFER: &str = "The two entries of the master password are not the same, so no vault was made: run kexat setup again.";
const OTHER_KEY_FILE: &str = "This Kexat does not open the key file of your vault: if a newer Kexat made the vault, install the newest Kexat. If it comes from a build without a master password, no Kexat opens it any more: rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault.";

/// What setup shows in the terminal before its first question.
const ADVICE: &str = "Choose several random words that you use nowhere else, 15 to 128 characters in all: if you forget them, the vault is lost.";

/// The questions for the two entries.
const QUESTIONS: [&str; 2] = [
    "Master password (not shown): ",
    "Master password again (not shown): ",
];

/// A made-up master password.
const MADE_UP: &str = "made-up words for a test";

/// Runs the words after it, and leaves their exit code and both outputs in files at the path `END`.
///
/// A `cat` ends only when nobody holds its pipe, and `yes` when nobody holds the standard input. So the
/// shell never ends after a `kexatd` that keeps one of the three.
const RUN: &str = r#"exec 2>/dev/null; { /usr/bin/yes | { "$0" "$@" 2>&3 3>&-; echo "$?" >"$END.code"; } | /bin/cat >"$END.output"; } 3>&1 | /bin/cat >"$END.error""#;

/// The number of the next [`RUN`].
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// The most connections that `kexatd` has at one time.
const MOST_CONNECTIONS: usize = 32;

/// The longest wait for anything. Only a failure takes that long.
const LIMIT: Duration = Duration::from_secs(60);

/// One test at a time. macOS cannot make a pipe or a socket and keep it from new programs in one step,
/// so a `kexatd` that another test starts in between would hold it open.
static ALONE: Mutex<()> = Mutex::new(());

/// The exit code, the standard output and the standard error of a program, and all that its terminal showed.
type End = (Option<i32>, String, String, String);

/// The end of a setup that worked.
fn done() -> End {
    (Some(0), format!("{READY}\n"), String::new(), questions())
}

/// The end of a setup with this problem before anything is asked.
fn problem(sentence: &str) -> End {
    let error = format!("{sentence}\n");
    (Some(1), String::new(), error, String::new())
}

/// The end of a setup with this problem after both questions.
fn late_problem(sentence: &str) -> End {
    let (code, output, error, _) = problem(sentence);
    (code, output, error, questions())
}

/// All that the terminal shows in a setup that asks: the advice, and both questions without an answer.
fn questions() -> String {
    let [first, again] = QUESTIONS;
    format!("{ADVICE}\n{first}\n{again}\n")
}

/// The end of a program that printed nothing. The code is `None` after a kill.
fn silent(code: Option<i32>) -> End {
    (code, String::new(), String::new(), String::new())
}

/// Asks again until there is an answer, or returns `None` at the limit.
fn in_time<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    loop {
        let answer = ask();
        if answer.is_some() || start.elapsed() > LIMIT {
            return answer;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// A program that was started with a pipe for each of its three streams.
struct Running {
    output: Receiver<io::Result<Output>>,
    input: ChildStdin,
}

impl Running {
    /// Starts the program.
    fn start(command: &mut Command) -> Self {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let (sender, output) = mpsc::channel();
        thread::spawn(move || sender.send(child.wait_with_output()));
        Self { output, input }
    }

    /// Waits until the program has ended and nobody holds its pipes any more. If another process, such
    /// as a `kexatd` that it started, keeps one open, this fails: for the two outputs at the limit, and
    /// for the input because a write to it still works.
    fn end(mut self) -> End {
        let output = self.output.recv_timeout(LIMIT).unwrap().unwrap();
        assert!(self.input.write_all(b"made up").is_err());
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (
            output.status.code(),
            text(output.stdout),
            text(output.stderr),
            String::new(),
        )
    }
}

/// `kexat` in a terminal of its own, which `script` of macOS makes.
struct Asked {
    /// Gets its one message when the last entry is typed.
    answered: Receiver<()>,
    end: JoinHandle<End>,
}

impl Asked {
    /// Starts a command of [`Home::at_terminal`], and types each entry when its question is there.
    fn start(home: &Home, command: &mut Command, entries: &[&str]) -> Self {
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let files = home.path.join(format!("end-{run}"));
        let command = command.env("END", &files).stdin(Stdio::piped());
        let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut output = child.stdout.take().unwrap();
        let (sender, shown) = mpsc::channel();
        thread::spawn(move || {
            let mut piece = [0; 256];
            while let Ok(count @ 1..) = output.read(&mut piece) {
                // The test is over when nobody takes it.
                let _ = sender.send(String::from_utf8_lossy(&piece[..count]).into_owned());
            }
        });
        let entries: Vec<_> = entries.iter().map(|entry| format!("{entry}\n")).collect();
        let (typed, answered) = mpsc::channel();
        let end = thread::spawn(move || {
            let mut seen = String::new();
            let mut open = QUESTIONS.into_iter().zip(entries);
            let mut next = open.next();
            loop {
                match shown.recv_timeout(LIMIT) {
                    Ok(piece) => seen += &piece,
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => panic!("no end, only {seen:?}"),
                }
                if let Some((question, entry)) = &next
                    && seen.ends_with(*question)
                {
                    input.write_all(entry.as_bytes()).unwrap();
                    next = open.next();
                    if next.is_none() {
                        let _ = typed.send(());
                    }
                }
            }
            child.wait().unwrap();
            let take = |what| {
                let file = files.with_extension(what);
                let text = fs::read_to_string(&file).unwrap();
                fs::remove_file(file).unwrap();
                text
            };
            let code = take("code").trim().parse().unwrap();
            // A terminal ends its lines with CR and LF.
            let seen = seen.replace('\r', "");
            (Some(code), take("output"), take("error"), seen)
        });
        Self { answered, end }
    }

    /// Waits until the command has ended and nobody holds its input and outputs any more.
    fn end(self) -> End {
        self.end.join().unwrap()
    }
}

/// A home folder of its own with a copy of both programs. Every program of it ends with the test.
struct Home {
    path: PathBuf,
    _alone: MutexGuard<'static, ()>,
}

impl Home {
    /// The folder is in `/private/tmp`, because the usual one for temporary files is too long for the
    /// path of a socket. The copies give each `kexatd` a path by which the test can find it.
    fn new(test: &str) -> Self {
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let path = Path::new("/private/tmp").join(format!("kexat-{}-{test}", process::id()));
        private(&path);
        let home = Self {
            path,
            _alone: alone,
        };
        fs::create_dir(home.path.join("bin")).unwrap();
        for program in ["kexat", "kexatd"] {
            let built = Path::new(env!("CARGO_BIN_EXE_kexat")).with_file_name(program);
            fs::copy(built, home.program(program)).expect("cargo build --workspace comes first");
        }
        fs::create_dir_all(home.around()).unwrap();
        home
    }

    fn program(&self, name: &str) -> PathBuf {
        self.path.join("bin").join(name)
    }

    /// The folder of Kexat.
    fn folder(&self) -> PathBuf {
        self.path.join(FOLDER)
    }

    /// The folder around the folder of Kexat.
    fn around(&self) -> PathBuf {
        self.folder().parent().unwrap().to_owned()
    }

    fn socket(&self) -> PathBuf {
        socket_path(&self.path).unwrap()
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(self.program(program));
        command.env_clear().env("HOME", &self.path);
        command
    }

    /// `kexat` with this word, for [`Asked::start`].
    fn at_terminal(&self, word: &str) -> Command {
        let mut command = Command::new("/usr/bin/script");
        command.args(["-q", "/dev/null", "/bin/sh", "-c", RUN]);
        command.arg(self.program("kexat")).arg(word);
        command.env_clear().env("HOME", &self.path);
        command
    }

    fn start_setup(&self) -> Asked {
        self.start_setup_with([MADE_UP; 2])
    }

    fn start_setup_with(&self, entries: [&str; 2]) -> Asked {
        Asked::start(self, &mut self.at_terminal("setup"), &entries)
    }

    fn setup(&self) -> End {
        self.start_setup().end()
    }

    /// Opens the vault of this home, which has no login, with the master password.
    fn open(&self) {
        let list = Asked::start(self, &mut self.at_terminal("list"), &[MADE_UP]).end();
        let (empty, shown) = ("No secrets saved yet.\n", format!("{}\n", QUESTIONS[0]));
        assert_eq!(list, (Some(0), String::new(), empty.into(), shown));
    }

    fn start_kexatd(&self) -> Running {
        Running::start(&mut self.command("kexatd"))
    }

    /// A connection after its hello, with the state of the vault. It asks again while nobody listens or
    /// the connection is closed.
    fn greet(&self) -> (UnixStream, VaultState) {
        let greeted = in_time(|| {
            let stream = self.connect().ok()?;
            write_hello(&mut &stream).ok()?;
            let state = read_hello_reply(&mut &stream).ok()?;
            Some((stream, state))
        });
        greeted.expect("kexatd answers")
    }

    fn connect(&self) -> io::Result<UnixStream> {
        let stream = UnixStream::connect(self.socket())?;
        // macOS refuses it once `kexatd` has closed the connection. No read waits then.
        let _ = stream.set_read_timeout(Some(LIMIT));
        Ok(stream)
    }

    /// Kills the programs of this home whose path goes on like this. The code is 0 if there was one and
    /// 1 if there was none.
    fn pkill(&self, path: &str) -> Option<i32> {
        let mut pkill = Command::new("/usr/bin/pkill");
        pkill.args(["-KILL", "-f"]).arg(self.path.join(path));
        pkill.status().ok()?.code()
    }

    /// Kills every program of this home and returns when none is left, or `None` at the limit.
    fn kill(&self) -> Option<()> {
        in_time(|| (self.pkill("bin/kexat") == Some(1)).then_some(()))
    }

    /// Goes back to a home folder without Kexat.
    fn clear(&self) {
        self.kill().unwrap();
        fs::remove_dir_all(self.around()).unwrap();
        fs::create_dir(self.around()).unwrap();
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = self.kill();
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Makes a folder that only its owner can open.
fn private(path: &Path) {
    DirBuilder::new().mode(0o700).create(path).unwrap();
}

/// Everything at this path: the type, the mode and the content of each entry. No link is followed. A
/// test compares two of them without printing them, because a vault holds its key.
fn look(path: &Path) -> BTreeMap<PathBuf, (u32, Vec<u8>)> {
    let facts = fs::symlink_metadata(path).unwrap();
    let link = fs::read_link(path).map(|target| target.into_os_string().into_vec());
    let content = link.or_else(|_| fs::read(path)).unwrap_or_default();
    let mut seen = BTreeMap::from([(path.to_owned(), (facts.mode(), content))]);
    if facts.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            seen.append(&mut look(&entry.unwrap().path()));
        }
    }
    seen
}

/// Whether the other side closed the connection without a byte.
fn is_closed(mut stream: &UnixStream) -> bool {
    matches!(stream.read(&mut [0]), Ok(0))
}

/// Listens in the place of the `kexatd` of this home.
fn listen(home: &Home) -> UnixListener {
    private(&home.folder());
    private(&home.folder().join("run"));
    UnixListener::bind(home.socket()).unwrap()
}

/// A made-up `kexatd`, which ends with the test program. Each connection gets the next of these states,
/// and `act` does the rest.
fn made_up_kexatd(
    home: &Home,
    states: impl Iterator<Item = VaultState> + Send + 'static,
    act: impl Fn(UnixStream) + Send + 'static,
) {
    let listener = listen(home);
    thread::spawn(move || {
        for (stream, state) in listener.incoming().zip(states) {
            let mut stream = stream.unwrap();
            read_hello(&mut stream).unwrap();
            write_hello_reply(&mut stream, state).unwrap();
            act(stream);
        }
    });
}

/// A setup that is done also answers F5/SP-1 for the version and the provider of SQLCipher in the running
/// `kexatd` (ADR 0059, amendment of 2026-12-30, item 1): `kexat-store` asks for both, and for the compile
/// options, at every open and opens no vault after another answer.
#[test]
fn a_new_vault_opens_again_after_kexatd_has_ended() {
    let home = Home::new("new");
    // `setup` returns only when the pipes are closed, and `kexatd` still answers after that. So
    // `kexat setup | cat` ends too.
    assert_eq!(home.setup(), done());
    assert_eq!(home.greet().1, VaultState::Locked);

    // The socket of the killed `kexatd` stays, and the next one replaces it.
    home.kill().unwrap();
    assert!(home.socket().exists() && home.connect().is_err());
    let kexatd = home.start_kexatd();
    assert_eq!(home.greet().1, VaultState::Locked);
    home.open();
    home.kill().unwrap();
    assert_eq!(kexatd.end(), silent(None));

    // Here `kexat` starts it, and one more setup finds it running.
    assert_eq!(home.setup(), problem(VAULT_EXISTS));
    let before = look(&home.folder().join("vault"));
    assert_eq!(home.setup(), problem(VAULT_EXISTS));
    assert!(look(&home.folder().join("vault")) == before);

    let typed = MADE_UP.as_bytes();
    let holds_it = |bytes: &[u8]| bytes.windows(typed.len()).any(|part| part == typed);
    let files = look(&home.folder());
    assert!(!files.values().any(|(_, content)| holds_it(content)));
}

/// This counts in CI, which has no terminal. Elsewhere `kexat` would ask there.
#[test]
fn without_a_terminal_a_setup_ends_at_once() {
    if File::open("/dev/tty").is_ok() {
        return;
    }
    let home = Home::new("no-terminal");
    let end = Running::start(home.command("kexat").arg("setup")).end();
    let error = format!("{NO_TERMINAL}\n");
    assert_eq!(end, (Some(2), String::new(), error, String::new()));
    assert!(!home.folder().exists());
}

#[test]
fn an_entry_that_breaks_the_rules_is_never_sent() {
    let home = Home::new("rules");
    let (sender, sent) = mpsc::channel();
    let states = iter::repeat(VaultState::Uninitialized);
    made_up_kexatd(&home, states, move |mut stream| {
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).unwrap();
        let _ = sender.send(bytes);
    });
    for broken in [
        "",
        &"x".repeat(14),
        &"x".repeat(129),
        "made-up\twords for a test",
        "m\u{e4}de-up words for a test",
    ] {
        for entries in [[broken, MADE_UP], [MADE_UP, broken], [broken; 2]] {
            let end = home.start_setup_with(entries).end();
            assert_eq!(end, late_problem(BROKEN_ENTRY), "{entries:?}");
            assert_eq!(sent.recv_timeout(LIMIT), Ok(vec![]), "{entries:?}");
        }
    }
}

/// The entries are different, because only `kexatd` compares them. Here it closes the connection instead.
#[test]
fn a_setup_is_sent_as_typed_and_a_lost_answer_is_named() {
    let home = Home::new("lost");
    let none = VaultState::Uninitialized;
    let damaged = VaultState::Degraded(Fault::new(5, 0).unwrap());
    let states = [none, VaultState::Locked, none, none, none, damaged];
    let (sender, sent) = mpsc::channel();
    made_up_kexatd(&home, states.into_iter(), move |mut stream| {
        let (mut again, mut first) = ([0; LONGEST_PASSWORD], [0; LONGEST_MASTER_PASSWORD]);
        let mut unused = [0; LONGEST_PASSWORD];
        // `kexat` only asks for the state on every second connection.
        if let Ok(Request::Setup {
            master_password_length,
            again_length,
        }) = read_request(&mut stream, 2, &mut again, &mut unused, &mut first)
        {
            let typed = [&first[..master_password_length], &again[..again_length]];
            let _ = sender.send(typed.map(<[u8]>::to_vec));
        }
    });
    // With spaces at both ends, 15 and 128 characters long.
    let entries = [
        format!("{:^15}", "made-up ~!"),
        format!("{:^128}", "made-up"),
    ];
    for sentence in [ANSWER_LOST, NOT_READY, DAMAGED] {
        let end = home.start_setup_with([&entries[0], &entries[1]]).end();
        assert_eq!(end, late_problem(sentence));
        let typed = entries.clone().map(String::into_bytes);
        assert_eq!(sent.recv_timeout(LIMIT), Ok(typed));
    }
}

/// After the questions `kexat` starts no program (ADR 0045, amendment of 2027-01-01 on the input of a
/// password, point 2), so it cannot tell what became of the vault.
#[test]
fn a_setup_starts_no_kexatd_after_a_lost_answer() {
    let home = Home::new("gone");
    let socket = home.socket();
    let none = iter::once(VaultState::Uninitialized);
    made_up_kexatd(&home, none, move |_closed| {
        fs::remove_file(&socket).unwrap()
    });
    assert_eq!(home.start_setup().end(), late_problem(UNKNOWN));
    assert_eq!(home.pkill("bin/kexatd"), Some(1));
}

#[test]
fn two_different_entries_make_no_vault() {
    let home = Home::new("entries");
    for other in ["made-up words for a tesT", "made-up words for a test "] {
        let end = home.start_setup_with([MADE_UP, other]).end();
        assert_eq!(end, late_problem(ENTRIES_DIFFER));
    }
    assert!(!home.folder().join("vault.new").exists());
    assert_eq!(home.greet().1, VaultState::Uninitialized);
    assert_eq!(home.setup(), done());
}

#[test]
fn a_vault_that_was_deleted_under_a_running_kexatd_can_be_made_anew() {
    let home = Home::new("deleted");
    assert_eq!(home.setup(), done());
    fs::remove_dir_all(home.folder().join("vault")).unwrap();
    assert_eq!(home.setup(), done());
    assert!(home.folder().join("vault/vault.db").exists());
    assert_eq!(home.setup(), problem(VAULT_EXISTS));
}

/// Both find no `kexatd` and start one each, so this is also the case of two that start at once.
#[test]
fn two_setups_at_once_make_one_vault() {
    let home = Home::new("two");
    for round in 0..5 {
        home.clear();
        let both = [home.start_setup(), home.start_setup()];
        let mut ends = both.map(Asked::end);
        ends.sort();
        let [made, refused] = ends;
        assert_eq!(made, done(), "round {round}");
        // The other one may have asked before there was a vault.
        let refusals = [problem(VAULT_EXISTS), late_problem(VAULT_EXISTS)];
        assert!(refusals.contains(&refused), "round {round}: {refused:?}");
        assert_eq!(home.greet().1, VaultState::Locked);
        home.open();
    }
}

#[test]
fn a_second_kexatd_ends_and_the_first_goes_on() {
    let home = Home::new("lock");
    let first = home.start_kexatd();
    assert_eq!(home.greet().1, VaultState::Uninitialized);
    assert_eq!(home.start_kexatd().end(), silent(Some(EXIT_RUNNING.into())));
    assert_eq!(home.greet().1, VaultState::Uninitialized);
    home.kill().unwrap();
    assert_eq!(first.end(), silent(None));
}

/// The test holds the lock as a `kexatd` does that is ending, so each one that `kexat` starts ends at
/// once. On a slow machine fewer of them do before the lock is free, and the result is the same.
#[test]
fn a_setup_waits_while_somebody_else_holds_the_folder() {
    let home = Home::new("held");
    private(&home.folder());
    let lock = File::open(home.folder()).unwrap();
    lock.try_lock().unwrap();
    let setup = home.start_setup();
    thread::sleep(Duration::from_secs(1));
    assert!(!home.folder().join("run").exists());
    drop(lock);
    assert_eq!(setup.end(), done());
}

/// Kills `kexatd` at three moments spread over the time until both entries are typed, and at three over the
/// rest of a setup. Nobody can say which step each kill meets, so the next test has one such moment for
/// certain. What counts holds at every moment: a vault that was announced is there and opens, and otherwise
/// a new setup makes one.
#[test]
fn a_setup_works_after_kexatd_was_killed_in_the_one_before() {
    let home = Home::new("killed");
    // The first start of a new program file takes longer, so the second one is measured.
    assert_eq!(home.setup(), done());
    home.clear();
    let start = Instant::now();
    let setup = home.start_setup();
    setup.answered.recv_timeout(LIMIT).unwrap();
    let before = start.elapsed();
    let typed = Instant::now();
    assert_eq!(setup.end(), done());
    let after = typed.elapsed();
    for (is_typed, time) in [(false, before), (true, after)] {
        for moment in 1_u32..=3 {
            home.clear();
            let setup = home.start_setup();
            if is_typed {
                setup.answered.recv_timeout(LIMIT).unwrap();
            }
            thread::sleep(time.mul_f64(f64::from(moment) / 4.0));
            home.pkill("bin/kexatd");
            let end = setup.end();
            // Nothing starts `kexatd` after the questions, so the state is not known then.
            let mut ends = vec![late_problem(UNKNOWN)];
            let next = if home.folder().join("vault").exists() {
                ends.push(done());
                problem(VAULT_EXISTS)
            } else {
                done()
            };
            if !is_typed {
                ends.push(problem(NOT_STARTED));
            }
            let when = format!("typed {is_typed}, moment {moment}");
            assert!(ends.contains(&end), "{when}: {end:?}");
            assert_eq!(home.setup(), next, "{when}");
            assert_eq!(home.greet().1, VaultState::Locked);
            home.open();
            assert!(!home.folder().join("vault.new").exists());
        }
    }
}

/// The folder is as a `kexatd` leaves it that is killed just before it gives the new vault its name.
#[test]
fn a_vault_that_never_got_its_name_is_replaced() {
    let home = Home::new("unnamed");
    assert_eq!(home.setup(), done());
    home.kill().unwrap();
    let unnamed = home.folder().join("vault.new");
    fs::rename(home.folder().join("vault"), &unnamed).unwrap();
    let old_key = fs::read(unnamed.join("vault.key")).unwrap();
    assert_eq!(home.setup(), done());
    assert!(!unnamed.exists());
    assert!(fs::read(home.folder().join("vault").join("vault.key")).unwrap() != old_key);
}

/// The folder / belongs to root, and the tests do not run as root.
#[test]
fn the_home_folder_of_another_user_is_refused() {
    let home = Home::new("others");
    let is_there = || fs::symlink_metadata(Path::new("/").join(FOLDER)).is_ok();
    let before = is_there();
    let mut command = home.at_terminal("setup");
    let setup = Asked::start(&home, command.env("HOME", "/"), &[]);
    assert_eq!(setup.end(), problem(OTHERS_HOME));
    assert_eq!(is_there(), before);
}

#[test]
fn without_a_folder_around_that_of_kexat_nothing_is_done() {
    let home = Home::new("place");
    for mode in [0o300, 0o000] {
        fs::set_permissions(home.around(), Permissions::from_mode(mode)).unwrap();
        let closed = home.setup();
        fs::set_permissions(home.around(), Permissions::from_mode(0o700)).unwrap();
        assert_eq!(closed, problem(NO_PLACE), "{mode:o}");
        let made = fs::read_dir(home.around()).unwrap().count();
        assert_eq!(made, 0, "{mode:o}");
    }
    fs::remove_dir(home.around()).unwrap();
    assert_eq!(home.setup(), problem(NO_PLACE));
    fs::write(home.around(), "made up").unwrap();
    assert_eq!(home.setup(), problem(NO_PLACE));
}

/// Both programs have to follow a link in the place of `Application Support`, and then find each other.
#[test]
fn a_link_around_the_folder_of_kexat_is_followed() {
    let home = Home::new("around");
    fs::remove_dir(home.around()).unwrap();
    let long = home.path.join("a".repeat(100));
    fs::create_dir(&long).unwrap();
    symlink(&long, home.around()).unwrap();
    assert_eq!(home.setup(), problem(LONG_PATH));
    assert_eq!(fs::read_dir(&long).unwrap().count(), 0);

    let short = home.path.join("short");
    fs::create_dir(&short).unwrap();
    fs::remove_file(home.around()).unwrap();
    symlink(&short, home.around()).unwrap();
    assert_eq!(home.setup(), done());
    assert!(short.join("kexat/vault").exists());
    assert_eq!(home.setup(), problem(VAULT_EXISTS));
}

#[test]
fn a_folder_that_is_not_private_is_refused_and_stays() {
    let home = Home::new("folder");
    for (way, in_run) in [
        ("open", false),
        ("link", false),
        ("link", true),
        ("file", true),
    ] {
        home.clear();
        let mut path = home.folder();
        if in_run {
            private(&path);
            path.push("run");
        }
        match way {
            "open" => DirBuilder::new().mode(0o755).create(&path),
            // To a folder that is private itself.
            "link" => symlink(&home.path, &path),
            _ => fs::write(&path, "made up"),
        }
        .unwrap();
        let before = look(&home.path);
        assert_eq!(home.setup(), problem(WRONG_FOLDER), "{way} {in_run}");
        assert!(look(&home.path) == before, "{way} {in_run}");
    }
}

#[test]
fn an_entry_of_somebody_else_in_the_place_of_a_new_vault_stays() {
    let home = Home::new("foreign");
    let foreign = home.folder().join("vault.new");
    private(&home.folder());
    private(&foreign);
    fs::write(foreign.join("notes"), "made up").unwrap();
    let before = look(&foreign);
    assert_eq!(home.setup(), late_problem(NOT_SAVED));
    assert!(look(&foreign) == before);
    assert_eq!(home.greet().1, VaultState::Uninitialized);
    // The way out that the sentence names.
    fs::rename(&foreign, home.around().join("moved")).unwrap();
    assert_eq!(home.setup(), done());
}

/// A damaged key file shows before a password is there, and a damaged database only after that.
#[test]
fn a_damaged_vault_is_named_and_stays() {
    let home = Home::new("damaged");
    let vault = home.folder().join("vault");
    // In the mark of the key file, in its version (1 and 3 instead of 2), and in the salt of the database.
    for (file, place, change, sentence) in [
        ("vault.key", 5, 1, DAMAGED),
        ("vault.key", 8, 3, OTHER_KEY_FILE),
        ("vault.key", 8, 1, OTHER_KEY_FILE),
        ("vault.db", 5, 1, VAULT_EXISTS),
    ] {
        home.clear();
        assert_eq!(home.setup(), done());
        home.kill().unwrap();
        // The log and its index belong to SQLite, which may remove them. They hold no change here.
        for log in ["vault.db-wal", "vault.db-shm"] {
            let _ = fs::remove_file(vault.join(log));
        }
        let mut bytes = fs::read(vault.join(file)).unwrap();
        bytes[place] ^= change;
        fs::write(vault.join(file), bytes).unwrap();
        let before = look(&vault);
        assert_eq!(home.setup(), problem(sentence), "{file} {change}");
        if file == "vault.db" {
            assert_eq!(home.greet().1, VaultState::Locked);
            let list = Asked::start(&home, &mut home.at_terminal("list"), &[MADE_UP]).end();
            let (error, shown) = (format!("{DAMAGED}\n"), format!("{}\n", QUESTIONS[0]));
            assert_eq!(list, (Some(1), String::new(), error, shown));
        } else {
            assert!(matches!(home.greet().1, VaultState::Degraded(_)));
        }
        assert!(look(&vault) == before, "{file}");
    }
}

#[test]
fn kexat_refuses_a_kexatd_of_another_build() {
    let home = Home::new("old-kexatd");
    let listener = listen(&home);
    // It ends with the test program.
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            read_hello(&mut stream).unwrap();
            let mut reply = Vec::new();
            write_hello_reply(&mut reply, VaultState::Uninitialized).unwrap();
            // The build is the last field.
            *reply.last_mut().unwrap() ^= 1;
            stream.write_all(&reply).unwrap();
        }
    });
    assert_eq!(home.setup(), problem(OTHER_BUILD));
}

#[test]
fn a_kexatd_in_another_folder_is_never_started() {
    let home = Home::new("alone");
    // With this name, `kill` would find a program that was started from there.
    let other = home.path.join("bin/kexat-other");
    fs::create_dir(&other).unwrap();
    fs::rename(home.program("kexatd"), other.join("kexatd")).unwrap();
    let mut command = home.at_terminal("setup");
    command.env("PATH", &other).current_dir(&other);
    let setup = Asked::start(&home, &mut command, &[]);
    assert_eq!(setup.end(), problem(NO_PROGRAM));
    assert!(!home.folder().exists());
}

#[test]
fn connections_that_do_nothing_stop_nobody() {
    let home = Home::new("idle");
    let _kexatd = home.start_kexatd();
    assert_eq!(home.greet().1, VaultState::Uninitialized);
    let no_hello = home.connect().unwrap();
    let mut idle: Vec<_> = (0..24).map(|_| home.greet().0).collect();
    assert_eq!(home.setup(), done());
    assert!(is_closed(&no_hello));
    let typed = MasterPassword::new(MADE_UP.as_bytes()).unwrap();
    for mut stream in &idle {
        write_setup(&mut stream, 2, &typed, &typed).unwrap();
        let reply = read_setup_reply(&mut stream, 2).unwrap();
        assert_eq!(reply, (Err(SetupError::VaultExists), VaultState::Locked));
    }

    // The place of an ended connection is free a little later, so `greet` may have to ask again.
    while idle.len() < MOST_CONNECTIONS {
        idle.push(home.greet().0);
    }
    let start = Instant::now();
    assert!(is_closed(&home.connect().unwrap()));
    // It is closed at once, and not when the time for its hello is over.
    assert!(start.elapsed() < HELLO_TIME);
    idle.pop();
    home.greet();
}
