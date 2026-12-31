//! Tests of both programs together, as the owner uses them. Every password here is made up.
//!
//! They run on macOS only: elsewhere the user of a peer is not known, and `kexatd` lets nobody in.
//! `kexatd` has to be built, as `cargo test --workspace` does.

#![cfg(target_os = "macos")]
#![cfg(test)]

use std::fs::{self, DirBuilder};
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const KEXAT: &str = env!("CARGO_BIN_EXE_kexat");
const MARK: &str = "made-up-5f0c2b9e";

/// A home folder of its own for one test. A `kexatd` that still runs there ends with the test.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        if home.exists() {
            fs::remove_dir_all(&home).unwrap();
        }
        fs::create_dir(&home).unwrap();
        Self(home)
    }

    fn folder(&self) -> PathBuf {
        self.0.join("kexat-demo")
    }

    fn command(&self, program: &Path, words: &[&str]) -> Command {
        let mut command = Command::new(program);
        command.args(words).env_clear().env("HOME", &self.0);
        command
    }

    /// Runs `kexat` with this standard input.
    fn run(&self, words: &[&str], input: &str) -> Output {
        let mut child = self
            .command(Path::new(KEXAT), words)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A command that reads no input may be gone already.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().unwrap()
    }

    /// Runs a command that has to work, and returns its standard output.
    fn works(&self, words: &[&str], input: &str) -> String {
        let output = self.run(words, input);
        let problem = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{words:?}: {problem}");
        assert_eq!(problem, "");
        String::from_utf8(output.stdout).unwrap()
    }

    /// Runs a command that has to fail with this exit code and without any output, and returns its
    /// problem.
    fn fails(&self, code: i32, words: &[&str], input: &str) -> String {
        let output = self.run(words, input);
        assert_eq!(output.status.code(), Some(code), "{words:?}");
        assert_eq!(output.stdout, b"", "{words:?}");
        String::from_utf8(output.stderr).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = self.run(&["stop"], "");
    }
}

#[test]
fn a_login_is_there_after_a_restart() {
    let home = Home::new("cli-whole");
    assert!(home.fails(18, &["list"], "").contains("`kexat setup`"));
    assert_eq!(home.works(&["stop"], ""), "kexatd is not running.\n");
    home.works(&["setup"], "");
    assert!(home.works(&["list"], "").contains("no logins yet"));
    home.works(&["add", "mail", "--username", "ana"], MARK);
    home.works(&["add", "bank"], "another-made-up\n");
    let list = home.works(&["list"], "");
    let lines: Vec<_> = list.lines().collect();
    assert!(
        lines[0].ends_with("  bank  ") && lines[1].ends_with("  mail  ana"),
        "{list}"
    );
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    assert!(home.works(&["start"], "").contains("already"));

    home.works(&["stop"], "");
    let commands: [&[&str]; 3] = [&["add", "x"], &["list"], &["get", "mail"]];
    for words in commands {
        assert_eq!(
            home.fails(20, words, MARK),
            "kexatd is not running. Run `kexat start`.\n"
        );
    }
    assert_eq!(home.works(&["stop"], ""), "kexatd is not running.\n");
    home.works(&["start"], "");
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    let id = lines[0].split(' ').next().unwrap();
    assert_eq!(home.works(&["get", id], ""), "another-made-up");
}

#[test]
fn a_second_setup_leaves_the_vault_alone() {
    let home = Home::new("cli-twice");
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    assert!(
        home.fails(1, &["setup"], "")
            .contains("nothing was changed")
    );
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    home.works(&["stop"], "");
    assert!(
        home.fails(1, &["setup"], "")
            .contains("nothing was changed")
    );
    home.works(&["start"], "");
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
}

#[test]
fn a_setup_that_was_cut_off_can_be_repeated() {
    let home = Home::new("cli-cut");
    // Without a `kexatd` beside it, this copy gets as far as the folder.
    let alone = home.0.join("kexat");
    fs::copy(KEXAT, &alone).unwrap();
    let output = home.command(&alone, &["setup"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let problem = String::from_utf8(output.stderr).unwrap();
    assert!(problem.contains("could not be started"), "{problem}");
    fs::write(home.folder().join("keep"), "").unwrap();

    // The `kexatd` of a setup that was killed still runs.
    for words in [["start"], ["list"]] {
        assert!(
            home.fails(18, &words, "").contains("`kexat setup`"),
            "{words:?}"
        );
    }
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    assert!(home.folder().join("keep").exists());
}

#[test]
fn a_folder_that_others_can_enter_is_refused() {
    let home = Home::new("cli-open");
    DirBuilder::new().mode(0o755).create(home.folder()).unwrap();
    for words in [["setup"], ["start"]] {
        assert!(home.fails(1, &words, "").contains("chmod 700"), "{words:?}");
    }
    assert_eq!(fs::read_dir(home.folder()).unwrap().count(), 0);
}

#[test]
fn a_damaged_vault_is_never_shown_as_missing() {
    let home = Home::new("cli-damaged");
    home.works(&["setup"], "");
    home.works(&["stop"], "");
    fs::remove_file(home.folder().join("data/CURRENT")).unwrap();
    let commands: [&[&str]; 4] = [&["start"], &["list"], &["add", "mail"], &["start"]];
    for words in commands {
        let problem = home.fails(18, words, MARK);
        assert!(problem.contains("cannot be opened (reason 4") && problem.contains("are lost"));
    }
    assert!(
        home.fails(1, &["setup"], "")
            .contains("nothing was changed")
    );
    home.works(&["stop"], "");
}

#[test]
fn an_id_goes_before_a_name_that_looks_like_it() {
    let home = Home::new("cli-id");
    home.works(&["setup"], "");
    let saved = home.works(&["add", "mail"], MARK);
    let id = saved.split('`').nth(1).unwrap().rsplit(' ').next().unwrap();
    home.works(&["add", id], "another-made-up");
    assert_eq!(home.works(&["get", id], ""), MARK);
}

#[test]
fn nothing_is_shown_when_a_login_is_not_clear() {
    let home = Home::new("cli-names");
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    home.works(&["add", "mail"], MARK);
    let several = home.fails(12, &["get", "mail"], "");
    assert!(several.contains("Several") && !several.contains(MARK));
    assert!(home.fails(3, &["get", "bank"], "").contains("No login"));
    for bad in ["", "two\nlines", &"a".repeat(1_025)] {
        assert!(
            home.fails(2, &["add", "bad"], bad)
                .contains("Nothing was saved")
        );
    }
    assert_eq!(home.works(&["list"], "").lines().count(), 2);
    home.works(&["add", "long"], &"a".repeat(1_024));
    assert_eq!(home.works(&["get", "long"], "").len(), 1_024);
}

/// Saves a login, shows the state of the terminal, and reads one line, as a shell would.
const TYPING: &str =
    r#""$0" add "$1"; echo "code:$?"; /bin/stty -a; read -r rest; echo "rest:$rest.""#;

/// Types these keys as the password of a new login on a terminal, and returns all that it shows. The
/// terminal has to be as before then, and nothing of the keys may be left for the shell.
fn typed(home: &Home, name: &str, keys: &str) -> String {
    // `script` gives the command a terminal of its own.
    let mut child = home
        .command(
            Path::new("/usr/bin/script"),
            &["-q", "/dev/null", "/bin/sh", "-c", TYPING, KEXAT, name],
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut keyboard = child.stdin.take().unwrap();
    let mut screen = child.stdout.take().unwrap();
    let mut shown = String::new();
    let mut wait_for = |text: &str| {
        let mut byte = [0];
        while !shown.ends_with(text) {
            assert_eq!(screen.read(&mut byte).unwrap(), 1, "{shown}");
            shown.push(char::from(byte[0]));
        }
        shown.clone()
    };
    wait_for("clears it): ");
    keyboard.write_all(keys.as_bytes()).unwrap();
    wait_for("code:");
    keyboard.write_all(b"\n").unwrap();
    let shown = wait_for("rest:.");
    drop(keyboard);
    child.wait().unwrap();
    for setting in ["echo", "icanon", "isig"] {
        assert!(shown.split_whitespace().any(|word| word == setting));
    }
    shown
}

#[test]
fn a_typed_password_is_not_shown() {
    let home = Home::new("cli-typed");
    home.works(&["setup"], "");
    // The second line is what a paste can bring along.
    let shown = typed(&home, "mail", &format!("{MARK}\nexit\n"));
    assert!(shown.contains("code:0") && !shown.contains(MARK), "{shown}");
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    // Ctrl-C needs no Enter key.
    let shown = typed(&home, "bank", "made\x03");
    assert!(
        shown.contains("Cancelled") && shown.contains("code:1"),
        "{shown}"
    );
    assert_eq!(home.works(&["list"], "").lines().count(), 1);
}

#[test]
fn a_typed_password_can_be_as_long_as_one_from_a_pipe() {
    let home = Home::new("cli-long");
    home.works(&["setup"], "");
    let keys = |length| "a".repeat(length) + "\n";
    assert!(typed(&home, "long", &keys(1_024)).contains("code:0"));
    assert_eq!(home.works(&["get", "long"], "").len(), 1_024);
    for length in [1_025, 5_000] {
        let shown = typed(&home, "bad", &keys(length));
        assert!(
            shown.contains("Nothing was saved") && shown.contains("code:2"),
            "{shown}"
        );
    }
    assert_eq!(home.works(&["list"], "").lines().count(), 1);
}
