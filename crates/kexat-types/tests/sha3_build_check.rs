//! A build for Apple silicon stops when the compiler does not set `sha3` (ADR 0045, amendment of
//! 2026-12-27, rule 1).

#![cfg(all(target_vendor = "apple", target_arch = "aarch64"))]

use std::path::Path;
use std::process::Command;

/// Compiles this crate as it is and once without `sha3`: only the second build stops, and with the
/// message of the check.
#[test]
fn a_build_without_sha3_stops() {
    let compile = |target_feature: &str| {
        Command::new("rustc")
            .args(["--edition=2024", "--crate-type=lib", "--emit=metadata"])
            .args([
                "-C",
                target_feature,
                "--out-dir",
                env!("CARGO_TARGET_TMPDIR"),
            ])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"))
            .output()
            .expect("rustc starts")
    };

    assert!(compile("target-feature=+sha3").status.success());

    let refused = compile("target-feature=-sha3");
    assert!(!refused.status.success());
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(
        message.contains("the compiler does not set `sha3`"),
        "{message}"
    );
}
