//! Throwaway spike code for F5/SP-6: the exit codes that `lib.sh` and `run.sh` turn into verdicts.
//!
//! Every identity here is generated for the test, and every recovery key is a public synthetic one of `vectors.tsv`. None is printed.

use std::io::Write;
use std::process::{Command, Output, Stdio};

use age::pq::Identity;
use age::secrecy::ExposeSecret;

const DONE: Option<i32> = Some(0);
const NOT_CHECKED: Option<i32> = Some(2);
const REFUSED: Option<i32> = Some(3);

fn run(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kexat-spike-f5-sp-6"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    // The program may end before it has read everything.
    let _ = child
        .stdin
        .take()
        .expect("standard input is a pipe")
        .write_all(input.as_bytes());
    child.wait_with_output().expect("the program ends")
}

#[test]
fn a_good_identity_gives_its_recipient() {
    let identity = Identity::generate();
    let output = run(
        &["recipient"],
        &format!("{}\n", identity.to_string().expose_secret()),
    );
    assert_eq!(output.status.code(), DONE);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("{}\n", identity.to_public())
    );
}

#[test]
fn a_malformed_identity_is_refused() {
    let output = run(&["recipient"], "AGE-SECRET-KEY-PQ-1GARBAGE\n");
    assert_eq!(output.status.code(), REFUSED);
}

#[test]
fn a_lower_case_identity_is_refused() {
    let lower = Identity::generate()
        .to_string()
        .expose_secret()
        .to_lowercase();
    let output = run(&["recipient"], &format!("{lower}\n"));
    assert_eq!(output.status.code(), REFUSED);
}

#[test]
fn a_missing_identity_is_not_a_refusal() {
    for input in ["", "AGE-SECRET-KEY-PQ-1"] {
        assert_eq!(run(&["recipient"], input).status.code(), NOT_CHECKED);
    }
}

#[test]
fn a_malformed_recipient_is_refused() {
    let output = run(&["encrypt", "age1pq1garbage"], "plaintext");
    assert_eq!(output.status.code(), REFUSED);
}

/// `run.sh` tells a refused identity from a refused file by this text.
#[test]
fn a_reader_names_a_refused_identity() {
    let output = run(&["decrypt", "/dev/null"], "AGE-SECRET-KEY-PQ-1GARBAGE\n");
    assert_eq!(output.status.code(), REFUSED);
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("refused: identity: "));
}

#[test]
fn a_missing_file_is_not_a_refusal() {
    let identity = Identity::generate();
    let output = run(
        &["decrypt", "/nonexistent/backup.age"],
        &format!("{}\n", identity.to_string().expose_secret()),
    );
    assert_eq!(output.status.code(), NOT_CHECKED);
}

/// The committed vectors hold the seed of the label with its zero byte. The negative control of `run.sh` needs the other label to be refused.
#[test]
fn a_committed_seed_matches_only_the_terminated_label() {
    let mut keys = Vec::new();
    for line in include_str!("../vectors.tsv").lines() {
        if line.starts_with('#') {
            continue;
        }
        let mut columns = line.split('\t');
        let key = columns.next().expect("a recovery key");
        let seed = columns.next().expect("a seed");
        let input = format!("{key}\n{seed}\n");
        assert_eq!(run(&["seed-check"], &input).status.code(), DONE);
        assert_eq!(
            run(&["seed-check", "unterminated"], &input).status.code(),
            REFUSED
        );
        keys.push(key);
    }
    assert_eq!(
        keys,
        [
            "00000000000000000000000000",
            "00000000000000000000000001",
            "0123456789ABCDEFGHJKMNPQRS",
            "ZZZZZZZZZZZZZZZZZZZZZZZZZZ",
            "TVWXYZ0123456789ABCDEFGHJK",
        ],
        "one vector for each synthetic key of lib.sh"
    );
}
