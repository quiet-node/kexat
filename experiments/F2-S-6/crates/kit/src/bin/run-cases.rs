//! `run-cases <courier> <names|system> <system> <run> <cases folder> <output folder>`: runs every
//! case and writes `results.tsv` and one event log per case to the output folder.
//!
//! `system` is the name and build of the operating system and `run` the name of this run. Both are
//! copied to each line. The program fails when a case fails.

#![forbid(unsafe_code)]

use std::env;
use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::path::Path;

use kit::cases;
use kit::driver::{self, Courier};
use kit::judge;
use kit::server::plain;

/// The build of the client. No result of this build counts as a pass of the row: it has no TLS.
const BUILD: &str = "tcp";
/// The longest total time of a job, so no case is shortened.
const DEADLINE_MS: u32 = 55_000;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [program, resolver, system, run, root, out] = arguments.as_slice() else {
        return Err("usage: run-cases <courier> <names|system> <system> <run> \
                    <cases folder> <output folder>"
            .into());
    };
    let courier = Courier {
        program: program.into(),
        resolver: resolver.clone(),
    };
    let out = Path::new(out);
    let mut results = File::create(out.join("results.tsv"))?;
    writeln!(results, "{}", judge::COLUMNS)?;
    let mut failed = 0_usize;
    for case in cases::all(Path::new(root))? {
        let log = out.join(format!("{}.events", case.id));
        let observed = driver::run(&case, &courier, &log, DEADLINE_MS, &plain)
            .map_err(|error| format!("{}: {error}", case.id))?;
        let failures = judge::failures(&case.expected, &observed)?;
        failed += usize::from(!failures.is_empty());
        let line = judge::line([run, BUILD, system], &case, &observed, &failures);
        writeln!(results, "{line}")?;
    }
    if failed > 0 {
        return Err(format!("{failed} cases failed, see results.tsv").into());
    }
    Ok(())
}
