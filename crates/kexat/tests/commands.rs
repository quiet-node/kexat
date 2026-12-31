//! Tests of both programs together, as the owner uses them. Every password here is made up.
//!
//! They run on macOS only: elsewhere the user of a peer is not known, and `kexatd` lets nobody in.
//! `kexatd` has to be built, as `cargo test --workspace` does.

#![cfg(target_os = "macos")]
#![cfg(test)]

use std::fs::{self, DirBuilder, Permissions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::Duration;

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
    assert_eq!(
        home.works(&["stop"], ""),
        "There is no folder ~/kexat-demo. A kexatd that still used it ends by itself.\n"
    );
    home.works(&["setup"], "");
    assert!(home.works(&["list"], "").contains("no logins yet"));
    home.works(&["add", "mail", "--username", "ana"], MARK);
    home.works(&["add", "bank"], "another-made-up\n");
    let list = home.works(&["list"], "");
    let lines: Vec<_> = list.lines().collect();
    assert!(
        lines[0].ends_with("\tlogin\tbank\t-\t-") && lines[1].ends_with("\tlogin\tmail\tana\t-"),
        "{list}"
    );
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    assert!(home.works(&["start"], "").contains("already"));

    home.works(&["stop"], "");
    assert!(!home.0.join("kexat-demo/run/agent.sock").exists());
    let commands: [&[&str]; 3] = [&["add", "x"], &["list"], &["get", "mail"]];
    for words in commands {
        assert_eq!(
            home.fails(20, words, MARK),
            "kexatd is not running. Run `kexat start`. It ends when the Mac restarts, and when its vault is moved, replaced or deleted.\n"
        );
    }
    assert_eq!(home.works(&["stop"], ""), "kexatd is not running.\n");
    home.works(&["start"], "");
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    let id = lines[0].split('\t').next().unwrap();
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

    let commands: [&[&str]; 4] = [&["list"], &["get", "mail"], &["add", "mail"], &["start"]];
    let none_has_a_vault = || {
        for words in commands {
            let problem = home.fails(18, words, MARK);
            assert!(problem.contains("`kexat setup`"), "{words:?}");
        }
    };
    none_has_a_vault();
    assert!(!home.folder().join("run").exists());
    // The `kexatd` of a setup that was killed can still run. The next setup uses it.
    let kexatd = Path::new(KEXAT).with_file_name("kexatd");
    let mut left = home.command(&kexatd, &[]).spawn().unwrap();
    while !home.folder().join("run/agent.sock").exists() {
        assert!(left.try_wait().unwrap().is_none());
        thread::sleep(Duration::from_millis(10));
    }
    none_has_a_vault();
    home.works(&["setup"], "");
    assert!(left.try_wait().unwrap().is_none());
    home.works(&["add", "mail"], MARK);
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    assert!(home.folder().join("keep").exists());
    home.works(&["stop"], "");
    assert!(left.wait().unwrap().success());
}

#[test]
fn a_stop_and_a_start_can_follow_each_other_at_once() {
    let home = Home::new("cli-quick");
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    for _ in 0..20 {
        home.works(&["stop"], "");
        home.works(&["start"], "");
        assert_eq!(home.works(&["get", "mail"], ""), MARK);
    }
    // Here both run at the same time. A `kexatd` that ends never takes the socket of the next one.
    for _ in 0..20 {
        let mut stop = home.command(Path::new(KEXAT), &["stop"]).spawn().unwrap();
        let _ = home.run(&["start"], "");
        stop.wait().unwrap();
        home.works(&["start"], "");
        assert_eq!(home.works(&["get", "mail"], ""), MARK);
    }
}

#[test]
fn a_folder_that_others_can_enter_is_refused() {
    let home = Home::new("cli-open");
    DirBuilder::new().mode(0o755).create(home.folder()).unwrap();
    for words in [["setup"], ["start"]] {
        assert!(
            home.fails(1, &words, "").contains("chmod -h 0700"),
            "{words:?}"
        );
    }
    assert_eq!(fs::read_dir(home.folder()).unwrap().count(), 0);
}

#[test]
fn an_access_list_is_refused_until_the_named_command_was_run() {
    let home = Home::new("cli-access-list");
    let chmod = |words: &[&str], folder: &Path| {
        let mut chmod = Command::new("/bin/chmod");
        assert!(chmod.args(words).arg(folder).status().unwrap().success());
    };
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    home.works(&["stop"], "");
    chmod(&["+a", "everyone allow delete_child"], &home.folder());
    assert!(
        home.fails(1, &["start"], "")
            .contains("`/bin/chmod -h -N ~/kexat-demo`")
    );
    chmod(&["-h", "-N"], &home.folder());
    let run = home.folder().join("run");
    chmod(&["+a", "everyone allow delete_child"], &run);
    assert!(
        home.fails(1, &["start"], "")
            .contains("`mv ~/kexat-demo/run ~/kexat-demo/run.old`")
    );
    fs::rename(&run, home.folder().join("run.old")).unwrap();
    home.works(&["start"], "");
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
}

#[test]
fn a_vault_in_a_closed_folder_is_never_shown_as_missing() {
    let home = Home::new("cli-closed");
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    home.works(&["stop"], "");
    let mode = |mode| fs::set_permissions(home.folder(), Permissions::from_mode(mode)).unwrap();
    for closed in [0o000, 0o600] {
        mode(closed);
        let commands: [&[&str]; 5] = [
            &["setup"],
            &["start"],
            &["list"],
            &["add", "a"],
            &["get", "mail"],
        ];
        for words in commands {
            let problem = home.fails(1, words, MARK);
            assert!(problem.contains("chmod -h 0700"), "{words:?}: {problem}");
        }
    }
    mode(0o000);
    assert!(home.fails(1, &["stop"], "").contains("chmod -h 0700"));
    mode(0o700);
    home.works(&["start"], "");
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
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
        assert!(problem.contains("could not be opened (reason 4") && problem.contains("broken1"));
    }
    assert!(
        home.fails(1, &["setup"], "")
            .contains("nothing was changed")
    );

    // The way out that the message names.
    home.works(&["stop"], "");
    let aside = home.folder().join("data.broken1");
    fs::rename(home.folder().join("data"), &aside).unwrap();
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    assert!(fs::read_dir(aside).unwrap().count() > 0);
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

/// Runs a command, shows the state of the terminal, and reads one line, as a shell would.
const TYPING: &str = r#""$0" "$@"; echo "code:$?"; /bin/stty -a; read -r rest; echo "rest:$rest.""#;

/// The end of the question for a password.
const PASSWORD: &str = "clears it): ";
/// The end of the question before a change.
const SURE: &str = "[y/N] ";

/// Runs a command on a terminal, types these keys after each of these questions, and returns all that
/// the terminal shows. It has to be as before then, and no key may be left for the shell.
fn typed(home: &Home, words: &[&str], answers: &[(&str, &str)]) -> String {
    typed_while(home, words, answers, |_| ())
}

/// Like [`typed`], and calls `meanwhile` with each question before it is answered.
fn typed_while(
    home: &Home,
    words: &[&str],
    answers: &[(&str, &str)],
    meanwhile: impl Fn(&str),
) -> String {
    // `script` gives the command a terminal of its own.
    let shell = ["-q", "/dev/null", "/bin/sh", "-c", TYPING, KEXAT];
    let mut child = home
        .command(Path::new("/usr/bin/script"), &[&shell, words].concat())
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
    for (question, keys) in answers {
        wait_for(question);
        meanwhile(question);
        keyboard.write_all(keys.as_bytes()).unwrap();
    }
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
    let keys = format!("{MARK}\nexit\n");
    let shown = typed(&home, &["add", "mail"], &[(PASSWORD, &keys)]);
    assert!(shown.contains("code:0") && !shown.contains(MARK), "{shown}");
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
    // Ctrl-C needs no Enter key.
    let shown = typed(&home, &["add", "bank"], &[(PASSWORD, "made\x03")]);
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
    let add = |name, length| {
        let keys = "a".repeat(length) + "\n";
        typed(&home, &["add", name], &[(PASSWORD, &keys)])
    };
    assert!(add("long", 1_024).contains("code:0"));
    assert_eq!(home.works(&["get", "long"], "").len(), 1_024);
    for length in [1_025, 5_000] {
        let shown = add("bad", length);
        assert!(
            shown.contains("Nothing was saved") && shown.contains("code:2"),
            "{shown}"
        );
    }
    assert_eq!(home.works(&["list"], "").lines().count(), 1);
}

/// Checks that this is a password that the vault made.
fn is_generated(password: &str) {
    let is_plain = password.bytes().all(|byte| byte.is_ascii_alphanumeric());
    assert!(password.len() == 20 && is_plain, "{password}");
}

#[test]
fn a_website_and_a_generated_password_are_saved() {
    let home = Home::new("cli-generate");
    home.works(&["setup"], "");
    let words = ["add", "mail", "--website", "example.com", "--generate"];
    let saved = home.works(&words, "");
    let first = home.works(&["get", "mail"], "");
    is_generated(&first);
    assert!(!saved.contains(&first));
    let list = home.works(&["list"], "");
    assert!(list.ends_with("\tlogin\tmail\t-\texample.com\n"), "{list}");

    for host in ["https://example.com", "example.com/a", "a b", "a\u{7}"] {
        let problem = home.fails(13, &["add", "bank", "--website", host], MARK);
        assert!(problem.contains("such as example.com"), "{problem}");
    }
    assert_eq!(home.works(&["list"], "").lines().count(), 1);

    let shown = typed(&home, &["set-value", "mail", "--generate"], &[(SURE, "n")]);
    assert!(!shown.contains("code:0"), "{shown}");
    assert_eq!(home.works(&["get", "mail"], ""), first);
    let shown = typed(&home, &["set-value", "mail", "--generate"], &[(SURE, "y")]);
    let second = home.works(&["get", "mail"], "");
    is_generated(&second);
    assert!(
        shown.contains("the password of \"mail\" by a random one?")
            && shown.contains("code:0")
            && !shown.contains(&second),
        "{shown}"
    );
    assert_ne!(second, first);
}

#[test]
fn an_api_key_is_saved_shown_and_replaced() {
    let home = Home::new("cli-api-key");
    home.works(&["setup"], "");
    let shown = typed(
        &home,
        &["add", "cloud", "--api-key"],
        &[(PASSWORD, &format!("{MARK}\n"))],
    );
    assert!(
        shown.contains("Type the API key") && shown.contains("code:0") && !shown.contains(MARK),
        "{shown}"
    );
    assert_eq!(home.works(&["get", "cloud"], ""), MARK);
    let list = home.works(&["list"], "");
    assert!(list.ends_with("\tAPI key\tcloud\t-\t-\n"), "{list}");

    for words in [
        ["edit", "cloud", "--username", "ana"].as_slice(),
        &["set-value", "cloud", "--generate"],
    ] {
        assert!(home.fails(2, words, "").contains("This is an API key"));
    }
    let new = [(SURE, "y"), (PASSWORD, "another-made-up\n")];
    let shown = typed(&home, &["set-value", "cloud"], &new);
    assert!(
        shown.contains("Replace the API key of \"cloud\"?") && shown.contains("code:0"),
        "{shown}"
    );
    assert_eq!(home.works(&["get", "cloud"], ""), "another-made-up");
    assert_eq!(
        home.works(&["edit", "cloud", "--name", "server"], ""),
        "Saved as version 3.\n"
    );
}

#[test]
fn stop_ends_a_kexatd_whose_socket_is_gone() {
    let home = Home::new("cli-lost");
    home.works(&["setup"], "");
    fs::remove_dir_all(home.folder().join("run")).unwrap();
    assert_eq!(home.works(&["stop"], ""), "kexatd has ended.\n");
    assert_eq!(home.works(&["stop"], ""), "kexatd is not running.\n");
}

#[test]
fn stop_does_not_guess_when_the_folder_is_gone() {
    let home = Home::new("cli-no-folder");
    home.works(&["setup"], "");
    fs::remove_dir_all(home.folder()).unwrap();
    assert!(!home.works(&["stop"], "").contains("not running"));
}

#[test]
fn start_replaces_a_kexatd_whose_socket_is_gone() {
    let home = Home::new("cli-again");
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    fs::remove_file(home.folder().join("run/agent.sock")).unwrap();
    assert_eq!(home.works(&["start"], ""), "kexatd is running.\n");
}

#[test]
fn a_changed_login_keeps_its_earlier_versions() {
    let home = Home::new("cli-change");
    home.works(&["setup"], "");
    home.works(&["add", "mail", "--username", "ana"], MARK);
    let new = [(SURE, "y"), (PASSWORD, "another-made-up\n")];
    let shown = typed(&home, &["set-value", "mail"], &new);
    assert!(
        shown.contains("\"mail\" of ana? The present one stays as version 1.")
            && shown.contains("Saved as version 2.")
            && shown.contains("code:0")
            && !shown.contains("another"),
        "{shown}"
    );
    assert_eq!(home.works(&["get", "mail"], ""), "another-made-up");
    assert_eq!(home.works(&["get", "mail", "--version", "1"], ""), MARK);
    let missing = home.fails(3, &["get", "mail", "--version", "3"], "");
    assert!(missing.contains("no version"), "{missing}");

    let words = ["edit", "mail", "--name", "post", "--username", ""];
    assert_eq!(home.works(&words, ""), "Saved as version 3.\n");
    assert!(home.fails(3, &["get", "mail"], "").contains("No login"));
    assert!(home.works(&["list"], "").ends_with("\tlogin\tpost\t-\t-\n"));
    assert_eq!(home.works(&["get", "post"], ""), "another-made-up");

    let versions = home.works(&["versions", "post"], "");
    let lines: Vec<_> = versions.lines().collect();
    assert!(
        lines.len() == 3
            && lines[0].starts_with("1  20")
            && lines[0].ends_with(" UTC")
            && lines[2].starts_with("3  20")
            && lines[2].ends_with(" UTC  current"),
        "{versions}"
    );

    let words = ["restore", "post", "--version", "1"];
    let shown = typed(&home, &words, &[(SURE, "y")]);
    assert!(
        shown.contains("current version 3 of \"post\" by a copy of version 1?")
            && shown.contains("Version 4, a copy of version 1, is the current one now.")
            && shown.contains("code:0"),
        "{shown}"
    );
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
}

#[test]
fn a_command_waits_for_a_free_place() {
    let home = Home::new("cli-places");
    home.works(&["setup"], "");
    let socket = home.folder().join("run/agent.sock");
    // `kexatd` closes them after the time for the hello.
    let _full: [_; 8] = std::array::from_fn(|_| UnixStream::connect(&socket).unwrap());
    home.works(&["list"], "");
}

#[test]
fn a_command_that_waits_for_a_password_holds_no_place() {
    let home = Home::new("cli-prompts");
    home.works(&["setup"], "");
    let mut waiting: [_; 8] = std::array::from_fn(|number| {
        home.command(Path::new(KEXAT), &["add", &format!("login-{number}")])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    });
    thread::sleep(Duration::from_secs(1));
    home.works(&["list"], "");
    for child in &mut waiting {
        let mut input = child.stdin.take().unwrap();
        input.write_all(MARK.as_bytes()).unwrap();
        drop(input);
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(home.works(&["list"], "").lines().count(), 8);
}

/// A vault whose `kexatd` can write only a few more logins: a process that may not write files beyond
/// 512 blocks gets the errors of a full disk.
fn small_disk(name: &str) -> Home {
    const FULL: &str = "trap '' XFSZ; ulimit -f 512; exec \"$0\" start";
    let home = Home::new(name);
    home.works(&["setup"], "");
    home.works(&["stop"], "");
    let mut started = home.command(Path::new("/bin/sh"), &["-c", FULL, KEXAT]);
    assert!(started.status().unwrap().success());
    home
}

/// Saves logins until there is no room, and returns their number and the problem of the last one.
fn fill(home: &Home) -> (usize, String) {
    let password = "x".repeat(1_024);
    for saved in 0..1_000 {
        let output = home.run(&["add", &format!("login-{saved}")], &password);
        if !output.status.success() {
            return (saved, String::from_utf8(output.stderr).unwrap());
        }
    }
    panic!("there is always room");
}

#[test]
fn after_a_failed_save_nobody_is_told_that_nothing_was_saved() {
    let home = small_disk("cli-full");
    let (saved, problem) = fill(&home);
    assert!(problem.contains("not known"), "{problem}");
    assert!(saved > 0);
    // The steps that the text names show how it is.
    home.works(&["stop"], "");
    home.works(&["start"], "");
    let there = home.works(&["list"], "").lines().count();
    assert!(there == saved || there == saved + 1, "{there} of {saved}");
}

/// Replaces the vault of a running `kexatd` in one of the ways in which an owner can do it.
fn replace(home: &Home, way: &str) {
    let folder = home.folder();
    let (data, away) = (folder.join("data"), folder.join("away"));
    match way {
        "deleted" => fs::remove_dir_all(&data).unwrap(),
        "moved" => fs::rename(&data, &away).unwrap(),
        _ => {
            fs::rename(&data, &away).unwrap();
            let copied = Command::new("/bin/cp")
                .args(["-Rp".as_ref(), away.as_os_str(), data.as_os_str()])
                .status()
                .unwrap();
            assert!(copied.success());
        }
    }
}

#[test]
fn nothing_is_saved_in_a_vault_that_left_the_folder() {
    for way in ["deleted", "moved", "replaced by a copy"] {
        let home = Home::new("cli-moved");
        home.works(&["setup"], "");
        home.works(&["add", "mail"], MARK);
        replace(&home, way);
        // `kexatd` refuses this, or has seen it and ended already.
        let output = home.run(&["add", "bank"], MARK);
        let problem = String::from_utf8(output.stderr).unwrap();
        assert!(
            !output.status.success() && output.stdout.is_empty(),
            "{way}"
        );
        home.works(&["stop"], "");
        if way == "replaced by a copy" {
            assert!(problem.contains("kexat start"), "{way}: {problem}");
            home.works(&["start"], "");
            let list = home.works(&["list"], "");
            assert!(list.contains("mail") && !list.contains("bank"), "{list}");
        } else {
            let problem = home.fails(18, &["start"], "");
            assert!(problem.contains("kexat setup"), "{way}: {problem}");
            home.works(&["setup"], "");
        }
    }
}

#[test]
fn a_vault_that_comes_back_is_opened_by_a_new_start() {
    let home = Home::new("cli-back");
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    replace(&home, "moved");
    assert!(!home.run(&["get", "mail"], "").status.success());
    home.works(&["stop"], "");
    fs::rename(home.folder().join("away"), home.folder().join("data")).unwrap();
    home.works(&["start"], "");
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
}

#[test]
fn a_deleted_login_can_be_brought_back() {
    let home = Home::new("cli-delete");
    home.works(&["setup"], "");
    assert!(
        home.works(&["list", "--deleted"], "")
            .contains("no deleted logins")
    );
    home.works(&["add", "mail"], MARK);
    let shown = typed(&home, &["delete", "mail"], &[(SURE, "Y")]);
    assert!(
        shown.contains("Delete \"mail\"?") && shown.contains("code:0"),
        "{shown}"
    );
    let command = shown.split('`').nth(1).unwrap().to_owned();
    assert!(home.works(&["list"], "").contains("no logins yet"));
    assert_eq!(home.works(&["list", "--deleted"], "").lines().count(), 1);
    for words in [["get", "mail"], ["delete", "mail"]] {
        assert!(home.fails(3, &words, "").contains("`kexat list --deleted`"));
    }
    assert!(
        home.works(&["versions", "mail"], "")
            .ends_with("current until the login was deleted\n")
    );

    // The id in the answer finds the login also when another one has its name now.
    home.works(&["add", "mail"], "another-made-up");
    let words: Vec<_> = command.split(' ').skip(1).collect();
    home.works(&words, "");
    let id = words[1];
    assert_eq!(home.works(&["get", id], ""), MARK);
    assert!(home.fails(3, &["restore", id], "").contains("No login"));
    assert!(
        home.works(&["list", "--deleted"], "")
            .contains("no deleted logins")
    );
}

#[test]
fn nothing_changes_without_a_yes() {
    let home = Home::new("cli-no");
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    let commands: [&[&str]; 3] = [
        &["delete", "mail"],
        &["set-value", "mail"],
        &["restore", "mail", "--version", "1"],
    ];
    for words in commands {
        // The Enter key alone, Ctrl-C and a word.
        for keys in ["\n", "\x03", "no\n"] {
            let shown = typed(&home, words, &[(SURE, keys)]);
            assert!(
                shown.contains("Nothing was changed.") && shown.contains("code:1"),
                "{shown}"
            );
        }
        // A session of its own has no terminal.
        let alone = "use POSIX; POSIX::setsid() > 0 or die; exec @ARGV or die";
        let output = home
            .command(
                Path::new("/usr/bin/perl"),
                &[&["-e", alone, KEXAT], words].concat(),
            )
            .output()
            .unwrap();
        let problem = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{problem}");
        assert!(problem.contains("no terminal"), "{problem}");
    }
    assert_eq!(home.works(&["versions", "mail"], "").lines().count(), 1);
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
}

#[test]
fn a_change_in_between_is_not_overwritten() {
    let home = Home::new("cli-between");
    home.works(&["setup"], "");
    home.works(&["add", "mail"], MARK);
    let answers = [(SURE, "y"), (PASSWORD, "another-made-up\n")];
    let shown = typed_while(&home, &["set-value", "mail"], &answers, |question| {
        if question == PASSWORD {
            home.works(&["edit", "mail", "--username", "ana"], "");
        }
    });
    assert!(
        shown.contains("so nothing was saved") && shown.contains("code:25"),
        "{shown}"
    );
    assert_eq!(home.works(&["get", "mail"], ""), MARK);
}
