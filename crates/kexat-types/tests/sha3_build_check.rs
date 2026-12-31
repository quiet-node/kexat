//! A build for Apple silicon stops when the compiler does not set `sha3` (ADR 0045, amendment of
//! 2026-12-27, rule 1).

#![cfg(all(target_vendor = "apple", target_arch = "aarch64"))]

use std::path::Path;
use std::process::Command;

/// The message of the check. It names the record that keeps the check in place.
const MESSAGE: &str = "the compiler does not set `sha3` for Apple silicon: do not remove this check, raise it as a question (ADR 0045, rule 1)";

/// Compiles this crate with the features that the compiler sets by itself and once without `sha3`:
/// only the second build stops, and with the message of the check.
#[test]
fn a_build_without_sha3_stops() {
    let compile = |codegen_options: &[&str]| {
        Command::new("rustc")
            .args(["--edition=2024", "--crate-type=lib", "--emit=metadata"])
            .args(["--target", "aarch64-apple-darwin"])
            .args(["--out-dir", env!("CARGO_TARGET_TMPDIR")])
            .args(codegen_options)
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"))
            .output()
            .expect("rustc starts")
    };

    let accepted = compile(&[]);
    let message = String::from_utf8_lossy(&accepted.stderr);
    assert!(accepted.status.success(), "{message}");

    let refused = compile(&["-C", "target-feature=-sha3"]);
    assert!(!refused.status.success());
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(message.contains(MESSAGE), "{message}");
}
