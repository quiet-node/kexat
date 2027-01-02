//! `kexat get` without a terminal as its output, on every system. `add.rs` has its other tests.

#![cfg(test)]

use std::process::Command;

#[test]
fn an_output_that_is_no_terminal_is_refused_before_everything_else() {
    for name in ["made up", ""] {
        let mut kexat = Command::new(env!("CARGO_BIN_EXE_kexat"));
        let output = kexat.args(["get", name]).env_clear().output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let sentence = String::from_utf8(output.stderr).unwrap();
        assert!(sentence.starts_with("Kexat shows a password only in a terminal window"));
    }
}
