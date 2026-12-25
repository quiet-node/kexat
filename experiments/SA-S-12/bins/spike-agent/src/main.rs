//! `spike-agent load <run folder> <plan file>`, `spike-agent squat <socket> <connections>`,
//! `spike-agent push <socket> <update job file>` or
//! `spike-agent direct <send job file> <value file> <event file>`. The records go to standard output.
//!
//! `spike-agent planted <record file>` is the program of a launchd job on the courier's socket. Its
//! standard output is the socket, so the record is added to the file.
//!
//! `spike-agent leave <socket> <go file> <record file>` says `ready` and ends. It starts
//! `spike-agent keep <record file>`, whose standard input is the connection.

#![forbid(unsafe_code)]

use std::fs::File;
use std::os::fd::AsFd;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::{env, fs, io};

use spike_agent::{direct, keep, leave, load, planted, push, squat};
use spike_sys::take_launch_socket;
use test_channel::TestChannel;

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let out = &mut io::stdout();
    let done = match arguments[..] {
        ["load", run, plan] => {
            fs::read_to_string(plan).and_then(|plan| load(Path::new(run), &plan, out))
        }
        ["squat", socket, connections] => connections
            .parse()
            .map_err(|_| io::ErrorKind::InvalidInput.into())
            .and_then(|connections| squat(Path::new(socket), connections, out)),
        ["planted", record] => take_launch_socket()
            .and_then(|socket| planted(socket, &mut File::options().append(true).open(record)?)),
        ["leave", socket, go, record] => env::current_exe().and_then(|program| {
            let mut keeper = Command::new(program);
            leave(
                Path::new(socket),
                Path::new(go),
                keeper.args(["keep", record]),
                out,
            )
        }),
        ["keep", record] => io::stdin().as_fd().try_clone_to_owned().and_then(|socket| {
            keep(
                socket.into(),
                &mut File::options().append(true).open(record)?,
            )
        }),
        ["push", socket, job] => {
            fs::read_to_string(job).and_then(|job| push(Path::new(socket), &job, out))
        }
        ["direct", job, value, events] => fs::read_to_string(job).and_then(|job| {
            let channel = TestChannel::open(Path::new(events))?;
            direct(&job, Path::new(value), &channel, out)
        }),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("spike-agent: {error}");
            ExitCode::FAILURE
        }
    }
}
