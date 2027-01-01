//! `kexat setup` with the real programs `kexat` and `kexatd`. Every vault here is made up.
//!
//! They run on macOS only: elsewhere the user of a peer is not known, and `kexatd` lets nobody in.
//! Cargo does not build `kexatd` for the tests of this package, so `cargo build --workspace` comes
//! first, as in the list of AGENTS.md section 4. An older `kexatd` in the same place would be tested.
//!
//! Each output is compared as a whole. So none of them holds a path, a key or a second line.

#![cfg(target_os = "macos")]
#![cfg(test)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, symlink};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{io, thread};

use kexat_ipc::message::{
    ReplyError, SetupError, VaultState, read_hello, read_hello_reply, read_setup_reply,
    write_hello, write_hello_reply, write_setup,
};
use kexat_ipc::place::{EXIT_RUNNING, FOLDER, socket_path};

const READY: &str = "Your vault is ready. Save made-up secrets only.";
const VAULT_EXISTS: &str = "You have a vault already, so nothing was changed.";
const NO_PROGRAM: &str =
    "The program kexatd is missing beside kexat, so please install Kexat again.";
const NOT_STARTED: &str = "The program kexatd did not start: run kexat setup again, and if this comes back, restart your Mac.";
const WRONG_FOLDER: &str = "Kexat cannot use the folder kexat in your Application Support folder, because it and the folders in it have to be real folders that only you can open.";
const OTHER_BUILD: &str = "The programs kexat and kexatd are not of the same version: restart your Mac, and if this comes back, install Kexat again.";
const DAMAGED: &str = "The vault in the folder of Kexat does not open: restart your Mac and run kexat setup again, and only if this comes back, move the entry vault out of that folder, restart your Mac and run kexat setup once more.";
const NOT_SAVED: &str = "The vault could not be saved: free some space on the disk, or, if the folder of Kexat has an entry vault.new that Kexat did not make, move it away, and then run kexat setup again.";
const ANSWER_LOST: &str = "There is a vault now, but the answer to this setup was lost.";
const NOT_READY: &str = "There is no vault yet, and the setup may still be going on: wait a minute and run kexat setup again.";

/// The most connections that `kexatd` has at one time.
const MOST_CONNECTIONS: usize = 32;

/// The longest wait for anything. Only a failure takes that long.
const LIMIT: Duration = Duration::from_secs(60);

/// One test at a time. macOS cannot make a pipe or a socket and keep it from new programs in one step,
/// so a `kexatd` that another test starts in between would hold it open.
static ALONE: Mutex<()> = Mutex::new(());

/// The exit code, the standard output and the standard error of a program.
type End = (Option<i32>, String, String);

/// The end of a setup that worked.
fn done() -> End {
    (Some(0), format!("{READY}\n"), String::new())
}

/// The end of a setup with this problem.
fn problem(sentence: &str) -> End {
    (Some(1), String::new(), format!("{sentence}\n"))
}

/// The end of a program that printed nothing. The code is `None` after a kill.
fn silent(code: Option<i32>) -> End {
    (code, String::new(), String::new())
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

/// A program that was started.
struct Running(Receiver<io::Result<Output>>);

impl Running {
    /// Starts the program.
    fn start(command: &mut Command) -> Self {
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || sender.send(child.wait_with_output()));
        Self(receiver)
    }

    /// Waits for the end. It fails also if a `kexatd` in the background still holds the output.
    fn end(self) -> End {
        let output = self.0.recv_timeout(LIMIT).unwrap().unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (
            output.status.code(),
            text(output.stdout),
            text(output.stderr),
        )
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

    fn vault(&self) -> PathBuf {
        self.folder().join("vault")
    }

    fn socket(&self) -> PathBuf {
        socket_path(&self.path).unwrap()
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(self.program(program));
        command.env_clear().env("HOME", &self.path);
        command
    }

    fn start_setup(&self) -> Running {
        Running::start(self.command("kexat").arg("setup"))
    }

    fn setup(&self) -> End {
        self.start_setup().end()
    }

    fn start_kexatd(&self) -> Running {
        Running::start(&mut self.command("kexatd"))
    }

    /// One hello. `None` if nobody listens or the connection is closed.
    fn try_greet(&self) -> Option<(UnixStream, VaultState)> {
        let stream = self.connect().ok()?;
        write_hello(&mut &stream).ok()?;
        let state = read_hello_reply(&mut &stream).ok()?;
        Some((stream, state))
    }

    /// A connection after its hello, as soon as there is one, with the state of the vault.
    fn greet(&self) -> (UnixStream, VaultState) {
        in_time(|| self.try_greet()).expect("kexatd answers")
    }

    fn state(&self) -> VaultState {
        self.greet().1
    }

    fn connect(&self) -> io::Result<UnixStream> {
        let stream = UnixStream::connect(self.socket())?;
        // macOS refuses it once `kexatd` has closed the connection. No read waits then.
        let _ = stream.set_read_timeout(Some(LIMIT));
        Ok(stream)
    }

    /// Kills the programs of this home whose path goes on like this, and says whether there were any.
    fn kill_once(&self, path: &str) -> bool {
        let mut pkill = Command::new("/usr/bin/pkill");
        pkill.args(["-KILL", "-f"]).arg(self.path.join(path));
        // The code 1 means that no program matched.
        pkill.status().is_ok_and(|status| status.code() != Some(1))
    }

    /// Kills every program of this home and returns when none is left, or `None` at the limit.
    fn kill(&self) -> Option<()> {
        in_time(|| (!self.kill_once("bin/kexat")).then_some(()))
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
    let content = if facts.is_symlink() {
        fs::read_link(path).unwrap().into_os_string().into_vec()
    } else if facts.is_file() {
        fs::read(path).unwrap()
    } else {
        Vec::new()
    };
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

#[test]
fn a_new_vault_opens_again_after_kexatd_has_ended() {
    let home = Home::new("new");
    assert_eq!(home.setup(), done());
    assert_eq!(home.state(), VaultState::Unlocked);

    // The socket of the killed `kexatd` stays, and the next one replaces it.
    home.kill().unwrap();
    assert!(home.socket().exists() && home.connect().is_err());
    let kexatd = home.start_kexatd();
    assert_eq!(home.state(), VaultState::Unlocked);
    home.kill().unwrap();
    assert_eq!(kexatd.end(), silent(None));

    // Here `kexat` starts it.
    assert_eq!(home.setup(), problem(VAULT_EXISTS));
    assert_eq!(home.state(), VaultState::Unlocked);
}

#[test]
fn a_second_setup_changes_nothing() {
    let home = Home::new("second");
    assert_eq!(home.setup(), done());
    let before = look(&home.vault());
    assert_eq!(home.setup(), problem(VAULT_EXISTS));
    assert!(look(&home.vault()) == before);
}

/// Both find no `kexatd` and start one each, so this is also the case of two that start at once.
#[test]
fn two_setups_at_once_make_one_vault() {
    let home = Home::new("two");
    for round in 0..5 {
        home.clear();
        let both = [home.start_setup(), home.start_setup()];
        let mut ends = both.map(Running::end);
        ends.sort();
        assert_eq!(ends, [done(), problem(VAULT_EXISTS)], "round {round}");
        assert_eq!(home.state(), VaultState::Unlocked);
    }
}

#[test]
fn a_second_kexatd_ends_and_the_first_goes_on() {
    let home = Home::new("lock");
    let first = home.start_kexatd();
    assert_eq!(home.state(), VaultState::Uninitialized);
    assert_eq!(home.start_kexatd().end(), silent(Some(EXIT_RUNNING.into())));
    assert_eq!(home.state(), VaultState::Uninitialized);
    home.kill().unwrap();
    assert_eq!(first.end(), silent(None));
}

#[test]
fn a_socket_without_a_kexatd_does_not_stop_a_setup() {
    let home = Home::new("socket");
    private(&home.folder());
    private(&home.folder().join("run"));
    drop(UnixListener::bind(home.socket()).unwrap());
    assert!(home.socket().exists());
    assert_eq!(home.setup(), done());
}

/// Kills `kexatd` at twelve moments spread over the time of one setup. Nobody can say which step each
/// kill meets, so the next test has one such moment for certain. What counts holds at every moment: a
/// vault that was announced is there, and otherwise a new setup makes one.
#[test]
fn a_setup_works_after_kexatd_was_killed_in_the_one_before() {
    let home = Home::new("killed");
    // The first start of a new program file takes longer, so the second one is measured.
    assert_eq!(home.setup(), done());
    home.clear();
    let start = Instant::now();
    assert_eq!(home.setup(), done());
    let whole = start.elapsed();
    for moment in 1_u32..=12 {
        home.clear();
        let setup = home.start_setup();
        thread::sleep(whole.mul_f64(f64::from(moment) / 13.0));
        home.kill_once("bin/kexatd");
        let end = setup.end();
        let is_there = home.vault().exists();
        if end == done() || end == problem(ANSWER_LOST) {
            assert!(is_there, "moment {moment}");
        } else {
            let expected = [problem(NOT_READY), problem(NOT_STARTED)];
            assert!(expected.contains(&end), "moment {moment}: {end:?}");
        }
        let next = if is_there {
            problem(VAULT_EXISTS)
        } else {
            done()
        };
        assert_eq!(home.setup(), next, "moment {moment}");
        assert_eq!(home.state(), VaultState::Unlocked);
        assert!(!home.folder().join("vault.new").exists());
    }
}

/// The folder is as a `kexatd` leaves it that is killed just before it gives the new vault its name.
#[test]
fn a_vault_that_never_got_its_name_is_replaced() {
    let home = Home::new("unnamed");
    assert_eq!(home.setup(), done());
    home.kill().unwrap();
    let unnamed = home.folder().join("vault.new");
    fs::rename(home.vault(), &unnamed).unwrap();
    let old_key = fs::read(unnamed.join("vault.key")).unwrap();
    assert_eq!(home.setup(), done());
    assert!(!unnamed.exists());
    assert!(fs::read(home.vault().join("vault.key")).unwrap() != old_key);
}

#[test]
fn a_folder_that_is_not_private_is_refused_and_stays() {
    let home = Home::new("folder");
    let open = |path: &Path| {
        private(path);
        fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
    };
    let link = |path: &Path| {
        private(&home.around().join("other"));
        symlink(home.around().join("other"), path).unwrap();
    };
    let file = |path: &Path| fs::write(path, "made up").unwrap();
    let listed = |path: &Path| {
        private(path);
        let mut chmod = Command::new("/bin/chmod");
        let status = chmod.args(["+a", "everyone allow list"]).arg(path).status();
        assert!(status.unwrap().success());
    };
    let ways: [(&str, &dyn Fn(&Path)); 4] = [
        ("open to others", &open),
        ("a link", &link),
        ("a file", &file),
        ("with an access list", &listed),
    ];
    for name in ["", "run", "run/agent.sock"] {
        for (way, make) in ways {
            home.clear();
            let path = home.folder().join(name);
            // The folders above the entry are as they should be.
            let above: Vec<_> = path.ancestors().skip(1).collect();
            for folder in above.into_iter().rev().filter(|folder| !folder.exists()) {
                private(folder);
            }
            // Without the slash that `join` adds for an empty name: it would make a link be followed.
            make(&path.components().collect::<PathBuf>());
            let before = look(&home.around());
            assert_eq!(home.setup(), problem(WRONG_FOLDER), "{name}: {way}");
            assert!(look(&home.around()) == before, "{name}: {way}");
        }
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
    assert_eq!(home.setup(), problem(NOT_SAVED));
    assert!(look(&foreign) == before);
    assert_eq!(home.state(), VaultState::Uninitialized);
    // The way out that the sentence names.
    fs::rename(&foreign, home.around().join("moved")).unwrap();
    assert_eq!(home.setup(), done());
}

#[test]
fn a_damaged_vault_is_named_and_stays() {
    let home = Home::new("damaged");
    let damages: [(&str, fn(&Path)); 3] = [
        ("a cut key file", |vault| {
            let file = OpenOptions::new().write(true).open(vault.join("vault.key"));
            file.unwrap().set_len(10).unwrap();
        }),
        ("a changed byte in the database", |vault| {
            let mut bytes = fs::read(vault.join("vault.db")).unwrap();
            bytes[100] ^= 1;
            fs::write(vault.join("vault.db"), bytes).unwrap();
        }),
        ("no database", |vault| {
            fs::remove_file(vault.join("vault.db")).unwrap();
        }),
    ];
    for (name, damage) in damages {
        home.clear();
        assert_eq!(home.setup(), done());
        home.kill().unwrap();
        // The log and its index belong to SQLite, which may remove them. They hold no change here.
        for file in ["vault.db-wal", "vault.db-shm"] {
            let _ = fs::remove_file(home.vault().join(file));
        }
        damage(&home.vault());
        let before = look(&home.vault());
        assert_eq!(home.setup(), problem(DAMAGED), "{name}");
        assert!(matches!(home.state(), VaultState::Degraded(_)), "{name}");
        assert!(look(&home.vault()) == before, "{name}");
        assert!(!home.folder().join("vault.new").exists(), "{name}");
    }
}

#[test]
fn kexatd_refuses_a_kexat_of_another_build() {
    let home = Home::new("old-kexat");
    let _kexatd = home.start_kexatd();
    assert_eq!(home.state(), VaultState::Uninitialized);
    let mut hello = Vec::new();
    write_hello(&mut hello).unwrap();
    // The build is the value of the first field, after 16 bytes of header and 6 of the field.
    hello[25] ^= 1;
    let mut stream = home.connect().unwrap();
    stream.write_all(&hello).unwrap();
    let reply = read_hello_reply(&mut stream);
    assert_eq!(reply, Err(ReplyError::Outdated));
    assert!(is_closed(&stream));
}

#[test]
fn kexat_refuses_a_kexatd_of_another_build() {
    let home = Home::new("old-kexatd");
    private(&home.folder());
    private(&home.folder().join("run"));
    let listener = UnixListener::bind(home.socket()).unwrap();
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
    let other = home.path.join("other");
    fs::create_dir(&other).unwrap();
    fs::rename(home.program("kexatd"), other.join("kexatd")).unwrap();
    let mut command = home.command("kexat");
    command.arg("setup").env("PATH", &other).current_dir(&other);
    assert_eq!(Running::start(&mut command).end(), problem(NO_PROGRAM));
    assert!(!home.folder().exists());
}

#[test]
fn connections_that_do_nothing_stop_nobody() {
    let home = Home::new("idle");
    let _kexatd = home.start_kexatd();
    assert_eq!(home.state(), VaultState::Uninitialized);
    let no_hello = home.connect().unwrap();
    let mut idle: Vec<_> = (0..24).map(|_| home.greet().0).collect();
    assert_eq!(home.setup(), done());
    assert!(is_closed(&no_hello));
    for mut stream in &idle {
        write_setup(&mut stream, 2).unwrap();
        let reply = read_setup_reply(&mut stream, 2).unwrap();
        assert_eq!(reply, (Err(SetupError::VaultExists), VaultState::Unlocked));
    }

    // The place of an ended connection is free a little later, so `greet` may have to ask again.
    while idle.len() < MOST_CONNECTIONS {
        idle.push(home.greet().0);
    }
    assert!(is_closed(&home.connect().unwrap()));
    idle.pop();
    home.greet();
}

/// F5/SP-1 in the running `kexatd` (ADR 0059, amendment of 2026-12-30, item 1). `kexat-store` asks
/// SQLCipher for its version, its provider and its compile options at every open, and opens no vault
/// after another answer. `TEMP_STORE=3` is one of those options; that it beats `PRAGMA temp_store` is
/// shown by a test of `kexat-store`, since `kexatd` runs no statement for a peer.
#[test]
fn the_running_kexatd_has_the_expected_sqlcipher() {
    let home = Home::new("sqlcipher");
    assert_eq!(home.setup(), done());
    assert_eq!(home.state(), VaultState::Unlocked);

    let list = |tool: &str, option: &str| {
        let mut command = Command::new(tool);
        let (code, text, _) = Running::start(command.arg(option).arg(home.program("kexatd"))).end();
        assert_eq!(code, Some(0), "{tool}");
        text
    };
    let libraries = list("/usr/bin/otool", "-L");
    assert!(libraries.contains("libSystem") && !libraries.contains("sqlite"));
    assert!(list("/usr/bin/nm", "-jU").contains("_sqlite3_open_v2\n"));
    let undefined = list("/usr/bin/nm", "-ju");
    assert!(undefined.contains("_malloc\n") && !undefined.contains("_sqlite3"));

    // Without the key the file shows no header, and every value of a byte is in it.
    let database = fs::read(home.vault().join("vault.db")).unwrap();
    assert!(!database.starts_with(b"SQLite format 3"));
    let values: BTreeSet<_> = database.iter().collect();
    assert_eq!(values.len(), 256);
}
