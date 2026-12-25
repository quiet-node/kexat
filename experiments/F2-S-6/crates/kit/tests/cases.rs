//! Runs every case against the stand-in courier.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use kit::cases;
use kit::driver::{self, Courier};
use kit::judge;
use kit::server::plain;

/// A case that has to reach its deadline gets this much time instead of 55 seconds.
const DEADLINE_MS: u32 = 1_500;

#[test]
fn every_case_passes() {
    let courier = Courier {
        program: env!("CARGO_BIN_EXE_stand-in").into(),
        resolver: "names".to_owned(),
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cases");
    let logs = Path::new(env!("CARGO_TARGET_TMPDIR")).join("events");
    fs::create_dir_all(&logs).unwrap();

    let cases = cases::all(&root).unwrap();
    let ids: BTreeSet<&str> = cases.iter().map(|case| case.id.as_str()).collect();
    assert_eq!(ids.len(), cases.len(), "an id is used twice");

    let mut failed = Vec::new();
    for case in &cases {
        let log = logs.join(format!("{}.events", case.id));
        match driver::run(case, &courier, &log, DEADLINE_MS, &plain) {
            Ok(observed) => {
                let failures = judge::failures(&case.expected, &observed).unwrap();
                if !failures.is_empty() {
                    failed.push(judge::line(
                        ["test", "tcp", "-"],
                        case,
                        &observed,
                        &failures,
                    ));
                }
            }
            Err(error) => failed.push(format!("{}: {error}", case.id)),
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
