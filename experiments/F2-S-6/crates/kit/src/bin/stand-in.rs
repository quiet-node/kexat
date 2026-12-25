//! `stand-in <event log> <names|system>`: a courier without launchd, accounts and a sandbox.
//!
//! It takes the job connection at standard input and serves one job with the code of the real
//! courier. With `names` the module `names` of the kit answers each lookup, with `system` the
//! resolver of the system does.

#![forbid(unsafe_code)]

use std::cell::Cell;
use std::env;
use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;
use std::time::Duration;

use exchange::link::plain;
use exchange::run::{run, run_with};
use kit::names::{Answer, answer};
use test_channel::{Event, TestChannel};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [log, resolver] = arguments.as_slice() else {
        return Err("usage: stand-in <event log> <names|system>".into());
    };
    let is_system = match resolver.as_str() {
        "names" => false,
        "system" => true,
        _ => return Err("the resolver is neither names nor system".into()),
    };
    let socket = UnixStream::from(io::stdin().as_fd().try_clone_to_owned()?);
    let channel = TestChannel::open(Path::new(log))?;
    channel.record(Event::Start);
    let lookups = Cell::new(0);
    let resolve = |host: &str, port: u16| {
        let lookup = lookups.replace(lookups.get() + 1);
        look_up(host, port, lookup)
    };
    let reason = courier::serve(
        &socket,
        NonZeroU32::MIN,
        &channel,
        // The peer check needs two accounts. It is tested with the real courier (SA/S-12).
        |_| Ok(NonZeroU32::MIN.get()),
        || Ok(()),
        |job, socket, start_ms, channel| {
            if is_system {
                run(job, socket, start_ms, channel)
            } else {
                run_with(job, socket, start_ms, channel, resolve, plain)
            }
        },
    );
    channel.record(Event::Exit(reason));
    Ok(())
}

fn look_up(host: &str, port: u16, lookup: usize) -> io::Result<Vec<SocketAddr>> {
    match answer(host, lookup) {
        Answer::Addresses(list) => Ok(list
            .into_iter()
            .map(|address| SocketAddr::new(address, port))
            .collect()),
        Answer::NoSuchName => Err(io::ErrorKind::NotFound.into()),
        Answer::Stall => loop {
            thread::sleep(Duration::from_secs(60));
        },
    }
}
