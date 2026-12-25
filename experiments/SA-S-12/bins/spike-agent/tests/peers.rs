//! Each peer against a planted other side.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use jobframe::{Job, read_job, read_ready};
use spike_agent::{load, push, squat};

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
