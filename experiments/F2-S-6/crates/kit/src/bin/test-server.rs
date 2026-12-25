//! `test-server <address:port> <step file> <log file> [keep]`: a plain TCP server for the scripts.
//!
//! It serves connections side by side until it is stopped, each one from the first step. When a
//! connection ends, the log file gets one line: its number in the order of arrival, the clock in
//! milliseconds, the address of the client and the count of received bytes, with tabs between them.
//!
//! With `keep`, the bytes of connection `n` are written to `<log file>.<n>` before that line. They
//! hold the throwaway value of a `send` job, so keep them only where a check reads them.

#![forbid(unsafe_code)]

use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;

use kit::server::{Connection, plain, serve};
use kit::steps;
use spike_sys::now_ms;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let (address, step_file, log_file, keep) = match arguments.as_slice() {
        [address, steps, log] => (address, steps, log, false),
        [address, steps, log, keep] if keep == "keep" => (address, steps, log, true),
        _ => return Err("usage: test-server <address:port> <step file> <log file> [keep]".into()),
    };
    let steps = steps::read(&fs::read_to_string(step_file)?)
        .map_err(|line| format!("{step_file}: line {line} is no step"))?;
    let log = File::create(log_file)?;
    let write = |connection: Connection| {
        let Connection {
            number,
            client,
            received,
        } = connection;
        if keep {
            fs::write(format!("{log_file}.{number}"), &received)?;
        }
        let line = format!("{number}\t{}\t{client}\t{}\n", now_ms(), received.len());
        (&log).write_all(line.as_bytes())
    };
    let listener = TcpListener::bind(address)?;
    serve(
        &listener,
        &steps,
        &AtomicBool::new(false),
        &plain,
        |connection| {
            write(connection).expect("the log can be written");
        },
    )?;
    Ok(())
}
