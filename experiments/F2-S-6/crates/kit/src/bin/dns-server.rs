//! `dns-server <address:port> <log file>`: answers each name as the module `names` of the kit reads
//! it. The log file gets one line per question: the clock in milliseconds, the name and the number
//! of the record type, with tabs between them.

#![forbid(unsafe_code)]

use std::env;
use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::net::UdpSocket;

use kit::dns;
use spike_sys::now_ms;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [address, log_file] = arguments.as_slice() else {
        return Err("usage: dns-server <address:port> <log file>".into());
    };
    let log = File::create(log_file)?;
    let socket = UdpSocket::bind(address)?;
    match dns::serve(&socket, |question| {
        let line = format!("{}\t{}\t{}\n", now_ms(), question.name, question.kind);
        (&log)
            .write_all(line.as_bytes())
            .expect("the log can be written");
    })? {}
}
