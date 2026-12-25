//! Each peer against a planted other side.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use jobframe::{Job, read_job, read_ready};
use spike_agent::{direct, load, planted, push, squat};
use test_channel::TestChannel;

const UPDATE: &str = "\
0011 7570646174652e6578616d706c65
0012 01bb
0015 2f76657273696f6e
001b 00001388
001c 000003e8
";

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("kxa-{}-{name}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn columns(out: &[u8]) -> Vec<Vec<String>> {
    std::str::from_utf8(out)
        .unwrap()
        .lines()
        .map(|line| line.split('\t').map(str::to_owned).collect())
        .collect()
}

#[test]
fn each_request_goes_out_at_its_time_and_the_records_keep_the_order_of_the_plan() {
    let run = folder("load");
    let agent = UnixListener::bind(run.join("agent.sock")).unwrap();
    // The later request is accepted second, and it is the first line of the plan.
    let core = thread::spawn(move || {
        for reply in ["status 200\n", "busy Waited\n"] {
            let (mut socket, _) = agent.accept().unwrap();
            let mut command = String::new();
            BufReader::new(&socket).read_line(&mut command).unwrap();
            socket.write_all(reply.as_bytes()).unwrap();
        }
    });
    let mut out = Vec::new();
    let plan = "300 agent.sock 2 short\n0 agent.sock 1 long\n0 owner.sock backup\n";
    load(&run, plan, &mut out).unwrap();
    core.join().unwrap();
    fs::remove_dir_all(run).unwrap();
    let lines = columns(&out);
    assert_eq!(lines[0][2..], ["agent.sock", "2 short", "busy Waited"]);
    assert_eq!(lines[1][2..], ["agent.sock", "1 long", "status 200"]);
    assert_eq!(lines[2][2..], ["owner.sock", "backup", "error NotFound"]);
    let sent = |line: usize| lines[line][0].parse::<u64>().unwrap();
    assert!(sent(0) >= sent(1) + 250);
}

#[test]
fn a_line_that_is_no_request_stops_the_load_before_it_starts() {
    let run = folder("lines");
    let agent = UnixListener::bind(run.join("agent.sock")).unwrap();
    agent.set_nonblocking(true).unwrap();
    for line in ["", "x agent.sock 1 a", "0 agent.sock", "-1 agent.sock 1 a"] {
        let plan = format!("0 agent.sock 1 a\n{line}\n");
        assert!(load(&run, &plan, &mut Vec::new()).is_err(), "{line:?}");
    }
    assert!(agent.accept().is_err());
    fs::remove_dir_all(run).unwrap();
}

#[test]
fn a_planted_job_says_ready_and_counts_what_it_gets() {
    let (near, mut core) = UnixStream::pair().unwrap();
    let job = thread::spawn(move || {
        let mut out = Vec::new();
        planted(near, &mut out).unwrap();
        out
    });
    read_ready(&mut core).unwrap();
    core.write_all(b"123").unwrap();
    drop(core);
    let lines = columns(&job.join().unwrap());
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0][1..], ["3", "closed"]);
}

/// Keeps what each call wrote.
#[derive(Default)]
struct Calls(Vec<Vec<u8>>);

impl Write for Calls {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.push(bytes.to_vec());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_planted_job_writes_its_line_with_one_call_so_that_two_jobs_can_share_a_record() {
    let (near, core) = UnixStream::pair().unwrap();
    drop(core);
    let mut out = Calls::default();
    planted(near, &mut out).unwrap();
    assert_eq!(out.0.len(), 1);
    assert_eq!(columns(&out.0[0])[0][1..], ["0", "closed"]);
}

#[test]
fn a_squatter_says_ready_and_counts_what_it_gets() {
    let run = folder("squat");
    let path = run.join("job.sock");
    let squatter = thread::spawn({
        let path = path.clone();
        move || {
            let mut out = Vec::new();
            squat(&path, 2, &mut out).unwrap();
            out
        }
    });
    for bytes in [b"".as_slice(), b"12345"] {
        let mut socket = loop {
            match UnixStream::connect(&path) {
                Ok(socket) => break socket,
                Err(_) => thread::sleep(Duration::from_millis(5)),
            }
        };
        read_ready(&mut socket).unwrap();
        socket.write_all(bytes).unwrap();
    }
    let lines = columns(&squatter.join().unwrap());
    fs::remove_dir_all(run).unwrap();
    assert_eq!(lines[0][1..], ["0", "closed"]);
    assert_eq!(lines[1][1..], ["5", "closed"]);
}

#[test]
fn a_peer_that_leaves_says_ready_after_the_go_file_and_ends_while_another_keeps_the_connection() {
    let run = folder("leave");
    let [path, go, record] = ["job.sock", "go", "record"].map(|name| run.join(name));
    File::create(&record).unwrap();
    let mut peer = Command::new(env!("CARGO_BIN_EXE_spike-agent"))
        .arg("leave")
        .args([&path, &go, &record])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = BufReader::new(peer.stdout.take().unwrap()).lines();
    let listening = said.next().unwrap().unwrap();
    assert_eq!(listening, format!("listening {}", peer.id()));
    let mut core = UnixStream::connect(&path).unwrap();
    assert_eq!(said.next().unwrap().unwrap(), "accepted");
    core.set_nonblocking(true).unwrap();
    assert!(
        core.read(&mut [0]).is_err(),
        "ready came before the go file"
    );
    core.set_nonblocking(false).unwrap();
    File::create(&go).unwrap();
    read_ready(&mut core).unwrap();
    assert!(peer.wait().unwrap().success());
    // The connection is still open, and the process that keeps it counts what comes.
    core.write_all(b"123").unwrap();
    drop(core);
    let lines = loop {
        let lines = columns(&fs::read(&record).unwrap());
        if !lines.is_empty() {
            break lines;
        }
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(lines[0][1..], ["3", "closed"]);
    fs::remove_dir_all(run).unwrap();
}

#[test]
fn a_pushed_job_is_a_whole_one_and_the_answer_is_counted() {
    let run = folder("push");
    let path = run.join("job.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let courier = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        assert!(matches!(
            read_job(&mut socket).unwrap(),
            Job::UpdateCheck(_)
        ));
        socket.write_all(b"123").unwrap();
        drop(socket);
        let (mut socket, _) = listener.accept().unwrap();
        socket.read_exact(&mut [0]).unwrap();
    });
    let mut out = Vec::new();
    push(&path, UPDATE, &mut out).unwrap();
    // A courier that closes with bytes of the job unread resets the connection.
    push(&path, UPDATE, &mut out).unwrap();
    courier.join().unwrap();
    let lines = columns(&out);
    assert_eq!(lines[0][1..], ["3", "closed"]);
    assert_eq!(lines[1][1], "0");
    let send = format!("{UPDATE}0019 @VALUE\n");
    assert!(push(&path, &send, &mut out).is_err());
    fs::remove_dir_all(run).unwrap();
}

#[test]
fn a_direct_request_reaches_the_server_and_gives_its_status() {
    let run = folder("direct");
    let events = run.join("events");
    File::create(&events).unwrap();
    let value = run.join("value");
    fs::write(&value, "throwaway-direct").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut head = String::new();
        let mut lines = BufReader::new(socket.try_clone().unwrap());
        while !head.ends_with("\r\n\r\n") {
            assert_ne!(lines.read_line(&mut head).unwrap(), 0);
        }
        thread::sleep(Duration::from_millis(50));
        socket
            .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            .unwrap();
        head
    });
    // The host is 127.0.0.1, recorded as private, and the header is `X-Key`.
    let job = format!(
        "0010 3132372e302e302e31\n0011 3132372e302e302e31\n0012 {port:04x}\n0013 01\n\
         0014 474554\n0015 2f\n0016 \n0017 582d4b6579\n0018 \n0019 @VALUE\n\
         001b 00001388\n001c 000003e8\n"
    );
    let channel = TestChannel::open(&events).unwrap();
    let mut out = Vec::new();
    direct(&job, &value, &channel, &mut out).unwrap();
    let head = server.join().unwrap();
    assert!(
        head.to_ascii_lowercase()
            .contains("x-key: throwaway-direct")
    );
    let lines = columns(&out);
    assert!(lines[0][0].parse::<u64>().unwrap() >= 50);
    assert_eq!(lines[0][1], "status 204");
    assert!(direct(UPDATE, &value, &channel, &mut out).is_err());
    fs::write(&value, "").unwrap();
    assert!(direct(&job, &value, &channel, &mut out).is_err());
    fs::remove_dir_all(run).unwrap();
}
