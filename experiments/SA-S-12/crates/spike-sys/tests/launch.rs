//! The connection on the standard descriptors, tried in a second process because it replaces them.

use std::env;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};

use spike_sys::take_launch_socket;

const CHILD: &str = "SPIKE_SYS_LAUNCH_CHILD";

#[test]
fn only_the_taken_socket_reaches_the_peer() {
    if env::var_os(CHILD).is_some() {
        child();
        return;
    }
    let (mut peer, end) = UnixStream::pair().unwrap();
    let standard = |end: &UnixStream| Stdio::from(OwnedFd::from(end.try_clone().unwrap()));
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", "only_the_taken_socket_reaches_the_peer"])
        .env(CHILD, "1")
        .stdin(standard(&end))
        .stdout(Stdio::null())
        .stderr(standard(&end))
        .spawn()
        .unwrap();
    drop(end);

    peer.write_all(b"job").unwrap();
    let mut got = Vec::new();
    peer.read_to_end(&mut got).unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(got, b"job");
}

/// Sends back what it got, with a stray message before it.
fn child() {
    let mut socket = take_launch_socket().unwrap();
    assert!(std::io::stderr().write_all(b"stray").is_err());
    assert_eq!(std::io::stdin().read(&mut [0]).unwrap(), 0);
    let mut job = [0; 3];
    socket.read_exact(&mut job).unwrap();
    socket.write_all(&job).unwrap();
}
