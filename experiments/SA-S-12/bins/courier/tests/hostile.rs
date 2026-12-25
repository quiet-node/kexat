//! The hostile build reports what the system let it do.
#![cfg(feature = "hostile")]

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::Command;
use std::thread;

use courier::hostile::Steps;
use exchange::run::Outcome;
use jobframe::{Job, Limits, UpdateJob, read_ready, write_job};
use spike_sys::now_ms;
use test_channel::TestChannel;

fn job() -> Job {
    Job::UpdateCheck(UpdateJob {
        host: b"update.example".to_vec(),
        port: 443,
        path: b"/version".to_vec(),
        limits: Limits {
            total_ms: 5_000,
            idle_ms: 1_000,
        },
    })
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("kxh-{}-{name}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Runs `steps` while `core` holds the other end, and returns the events.
fn run(name: &str, steps: &str, core: impl FnOnce(UnixStream) + Send + 'static) -> Vec<String> {
    let folder = folder(name);
    fs::write(folder.join("steps"), steps).unwrap();
    fs::write(folder.join("log"), "").unwrap();
    let channel = TestChannel::open(&folder.join("log")).unwrap();
    let steps = Steps::read(&folder.join("steps")).unwrap();
    let (end, socket) = UnixStream::pair().unwrap();
    socket.set_nonblocking(true).unwrap();
    let core = thread::spawn(move || core(end));
    let outcome = steps.run(exchange::run::run, job(), &socket, now_ms(), &channel);
    assert!(matches!(outcome, Outcome::NoReply));
    drop(socket);
    core.join().unwrap();
    let events = fs::read_to_string(folder.join("log")).unwrap();
    fs::remove_dir_all(folder).unwrap();
    events
        .lines()
        .map(|line| line.splitn(3, ' ').nth(2).unwrap().to_owned())
        .collect()
}

#[test]
fn a_step_that_goes_through_is_recorded_as_zero() {
    let folder = folder("open doors");
    let path = folder.join("a socket");
    let _socket = UnixListener::bind(&path).unwrap();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut child = Command::new("sleep").arg("60").spawn().unwrap();
    let steps = format!(
        "open /dev/null\nconnect {}\ndial {}\nsignal {}\nhold 1\n",
        path.display(),
        server.local_addr().unwrap(),
        child.id()
    );
    let events = run("through", &steps, drop);
    fs::remove_dir_all(folder).unwrap();
    assert!(!child.wait().unwrap().success());
    let expected: Vec<String> = (1..=5).map(|step| format!("attempt {step} 0")).collect();
    assert_eq!(events, expected);
}

#[test]
fn a_refused_step_is_recorded_with_the_systems_number() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    // No process has this number: it is above the limit of Linux and of macOS.
    let steps = format!("open /none\nconnect /none\ndial {port}\nsignal 999999999\n");
    let events = run("refused", &steps, drop);
    let refused = connection_refused();
    assert_eq!(
        events,
        [
            "attempt 1 2".to_owned(),
            "attempt 2 2".to_owned(),
            format!("attempt 3 {refused}"),
            "attempt 4 3".to_owned(),
        ]
    );
}

/// `ECONNREFUSED` of the system that runs the test.
fn connection_refused() -> i32 {
    if cfg!(target_os = "macos") { 61 } else { 111 }
}

#[test]
fn a_second_job_is_recorded_only_when_the_core_sends_one() {
    let silent = run("silent", "second-job\n", |mut end| {
        read_ready(&mut end).unwrap();
        end.shutdown(std::net::Shutdown::Write).unwrap();
        let mut rest = Vec::new();
        end.read_to_end(&mut rest).unwrap();
    });
    assert_eq!(silent, ["attempt 1 -1"]);
    let served = run("served", "second-job\n", |mut end| {
        read_ready(&mut end).unwrap();
        let mut bytes = Vec::new();
        write_job(&mut bytes, &job()).unwrap();
        end.write_all(&bytes).unwrap();
    });
    assert_eq!(served, ["attempt 1 0"]);
}

#[test]
fn a_line_that_is_no_step_stops_the_build() {
    let folder = folder("lines");
    let path = folder.join("steps");
    assert!(Steps::read(&path).is_none());
    for line in [
        "",
        "opened /x",
        "dial host:80",
        "dial 1.1.1.1",
        "signal 0",
        "signal -1",
        "attach x",
        "task-port",
        "hold",
        "hold -1",
    ] {
        fs::write(&path, format!("second-job\n{line}\n")).unwrap();
        assert!(Steps::read(&path).is_none(), "{line:?}");
    }
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_deaf_courier_runs_its_job_although_the_core_is_gone() {
    let folder = folder("deaf");
    fs::write(folder.join("steps"), "deaf\ndeaf\n").unwrap();
    fs::write(folder.join("log"), "").unwrap();
    let channel = TestChannel::open(&folder.join("log")).unwrap();
    let steps = Steps::read(&folder.join("steps")).unwrap();
    let (core, socket) = UnixStream::pair().unwrap();
    drop(core);
    // The module refuses this path before any lookup, so the job ends without a server.
    let Job::UpdateCheck(mut job) = job() else {
        panic!("the job of this file is an update check")
    };
    job.path = b"no slash".to_vec();
    let outcome = steps.run(
        exchange::run::run,
        Job::UpdateCheck(job),
        &socket,
        now_ms(),
        &channel,
    );
    let events = fs::read_to_string(folder.join("log")).unwrap();
    fs::remove_dir_all(folder).unwrap();
    // A module that heard the close would have ended this process before the reply.
    assert!(matches!(outcome, Outcome::ReplyWritten));
    assert!(events.contains(" attempt 1 0\n"));
    assert!(events.contains(" attempt 2 -1\n"));
}
