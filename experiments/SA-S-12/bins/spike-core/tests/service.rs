//! The spike core from a client's socket to a courier's socket and back, with a courier made here.

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::num::NonZeroU32;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use jobframe::{Job, Response, read_job, write_ready, write_send_reply, write_update_reply};
use spike_core::{PeerSource, PeerToken, serve};

const COURIER: u32 = 460;
const CLIENT: u32 = 501;
/// Made up for these tests. It guards nothing.
const THROWAWAY: &[u8] = b"throwaway-value";

const COMMON: &str = "0011 612e74657374\n0012 01bb\n0015 2f\n001c 000003e8\n";
const SEND: &str = "0010 612e74657374\n0013 00\n0014 474554\n0016 \n0017 58\n0018 \n0019 @VALUE\n";

/// Every client is `client`, and every other end is the courier behind a socket of launchd.
struct Kernel {
    client: u32,
    courier: u32,
}

impl PeerSource for Kernel {
    fn uid(&self, socket: &UnixStream) -> io::Result<u32> {
        // The core's end of a job connection has no name, and its end of a client's has one.
        let is_client = socket.local_addr()?.as_pathname().is_some();
        Ok(if is_client { self.client } else { 0 })
    }

    fn token(&self, _: &UnixStream) -> io::Result<PeerToken> {
        Ok(PeerToken {
            uid: self.courier,
            pid: 7,
        })
    }
}

/// A folder with the files of one core, and that core on its own threads until the tests end.
struct Installed(PathBuf);

impl Installed {
    fn new(name: &str, setting: &str, client: u32, courier: u32) -> Self {
        let root = std::env::temp_dir().join(format!("kxs-{}-{name}", std::process::id()));
        for folder in ["run", "data", "backup", "jobs", "courier", "test"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        fs::write(root.join("core.setting"), setting).unwrap();
        fs::write(root.join("data/value"), THROWAWAY).unwrap();
        fs::write(root.join("test/core.log"), "").unwrap();
        for (job, total) in [("long", "0000d6d8"), ("short", "000000c8")] {
            let text = format!("{SEND}{COMMON}001b {total}\n");
            fs::write(root.join("jobs").join(job), text).unwrap();
        }
        fs::write(root.join("jobs/update"), format!("{COMMON}001b 0000d6d8\n")).unwrap();
        let path = root.clone();
        thread::spawn(move || {
            serve(
                &path,
                NonZeroU32::new(COURIER).unwrap(),
                Kernel { client, courier },
            )
        });
        while UnixStream::connect(root.join("run/fill.sock")).is_err() {
            thread::sleep(Duration::from_millis(1));
        }
        Self(root)
    }

    /// Sends one command and returns the whole reply.
    fn ask(&self, socket: &str, command: &str) -> String {
        let mut socket = UnixStream::connect(self.0.join("run").join(socket)).unwrap();
        // The core closes without reading the command of a client that it refuses.
        let _ = socket.write_all(command.as_bytes());
        let mut reply = String::new();
        let _ = BufReader::new(socket).read_line(&mut reply);
        reply
    }

    fn log(&self) -> String {
        fs::read_to_string(self.0.join("test/core.log")).unwrap()
    }

    /// The columns of the first job record.
    fn job_columns(&self) -> Vec<String> {
        let log = self.log();
        let line = log.lines().find(|line| line.contains("\tjob\t")).unwrap();
        line.split('\t').map(str::to_owned).collect()
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Serves `jobs` connections, one after another, with `courier`.
fn couriers(root: &Path, jobs: usize, courier: impl Fn(UnixStream) + Send + 'static) {
    let listener = UnixListener::bind(root.join("courier/job.sock")).unwrap();
    thread::spawn(move || {
        for socket in listener.incoming().take(jobs) {
            courier(socket.unwrap());
        }
    });
}

fn answer(mut socket: UnixStream) {
    write_ready(&mut socket).unwrap();
    match read_job(&mut socket).unwrap() {
        Job::Send(job) => {
            assert_eq!(job.secret.bytes(), THROWAWAY);
            assert!(job.limits.total_ms <= 55_000);
            let response = Response {
                status: 204,
                truncated: false,
                scrubbed: false,
                location: None,
                headers: Vec::new(),
                body: Vec::new(),
            };
            write_send_reply(&mut socket, &Ok(response)).unwrap();
        }
        Job::UpdateCheck(_) => write_update_reply(&mut socket, &Ok(b"{}".to_vec())).unwrap(),
    }
}

#[test]
fn an_agent_and_the_update_check_get_the_couriers_answer() {
    let core = Installed::new("answer", "4 2 1000 501\n", CLIENT, COURIER);
    couriers(&core.0, 2, answer);
    assert_eq!(core.ask("agent.sock", "7 long\n"), "status 204\n");
    assert_eq!(core.ask("owner.sock", "update update\n"), "update 2\n");

    let columns = core.job_columns();
    assert_eq!(columns.len(), 14);
    assert_eq!(columns[13], "status 204");
    assert_eq!(columns[1..5], ["job", "1", "7", "long"]);
    assert_eq!((&*columns[8], &*columns[9]), ("0", "460:7"));
    assert_eq!((&*columns[11], &*columns[12]), ("460:7", "-"));
}

#[test]
fn a_peer_that_is_not_the_courier_gets_no_job_and_the_record_says_why() {
    let core = Installed::new("squat", "4 2 1000 501\n", CLIENT, CLIENT);
    couriers(&core.0, 1, |mut socket| {
        write_ready(&mut socket).unwrap();
        let mut got = Vec::new();
        socket.read_to_end(&mut got).unwrap();
        assert!(got.is_empty());
    });
    let reply = core.ask("agent.sock", "7 long\n");
    assert_eq!(reply, "failure Upstream(CourierEnded)\n");
    let columns = core.job_columns();
    assert_eq!((&*columns[11], &*columns[12]), ("501:7", "Token"));
}

#[test]
fn a_courier_that_ends_or_stays_silent_gives_the_two_reasons_of_the_core() {
    let core = Installed::new("ends", "4 2 1000 501\n", CLIENT, COURIER);
    // Without a courier socket there is nothing to connect to.
    let ended = "failure Upstream(CourierEnded)\n";
    assert_eq!(core.ask("agent.sock", "7 long\n"), ended);
    assert_eq!(core.job_columns()[12], "Call(NotFound)");

    couriers(&core.0, 2, |mut socket| {
        write_ready(&mut socket).unwrap();
        if let Job::Send(job) = read_job(&mut socket).unwrap()
            && job.limits.total_ms <= 200
        {
            // The core closes at its own deadline.
            let _ = socket.read(&mut [0]);
        }
    });
    assert_eq!(core.ask("agent.sock", "7 long\n"), ended);
    let late = "failure Upstream(Deadline)\n";
    assert_eq!(core.ask("agent.sock", "7 short\n"), late);
}

#[test]
fn a_second_request_of_a_session_waits_and_then_gets_the_busy_reply() {
    let core = Installed::new("busy", "3 1 100 501\n", CLIENT, COURIER);
    couriers(&core.0, 1, |mut socket| {
        write_ready(&mut socket).unwrap();
        read_job(&mut socket).unwrap();
        thread::sleep(Duration::from_secs(1));
    });
    thread::scope(|scope| {
        scope.spawn(|| core.ask("agent.sock", "7 long\n"));
        thread::sleep(Duration::from_millis(200));
        assert_eq!(core.ask("agent.sock", "7 long\n"), "busy Waited\n");
    });
}

#[test]
fn only_the_client_account_is_served() {
    let core = Installed::new("client", "4 2 1000 501\n", COURIER, COURIER);
    for socket in ["owner.sock", "agent.sock", "ssh-agent.sock", "fill.sock"] {
        assert_eq!(core.ask(socket, "backup\n"), "");
        assert!(
            core.log()
                .contains(&format!("accept\t{socket}\t460\trefused\n"))
        );
    }
    assert!(!core.0.join("backup/value").exists());
}

#[test]
fn a_wrong_command_runs_nothing() {
    let core = Installed::new("wrong", "4 2 1000 501\n", CLIENT, COURIER);
    for (socket, command) in [
        ("agent.sock", "7\n"),
        ("agent.sock", "x long\n"),
        ("agent.sock", "7 none\n"),
        ("agent.sock", "7 ../jobs/long\n"),
        ("agent.sock", "7 update\n"),
        ("agent.sock", "backup\n"),
        ("owner.sock", "update long\n"),
        ("owner.sock", "7 long\n"),
        ("owner.sock", "restore\n"),
    ] {
        assert_eq!(core.ask(socket, command), "bad-command\n", "{command:?}");
    }
    let endless = "7".repeat(97) + "\n";
    assert_eq!(core.ask("agent.sock", &endless), "");
    assert!(!core.log().contains("\tjob\t"));
}

#[test]
fn backup_and_restore_copy_the_vault_file() {
    let core = Installed::new("backup", "4 2 1000 501\n", CLIENT, COURIER);
    assert_eq!(core.ask("owner.sock", "backup\n"), "copied\n");
    fs::write(core.0.join("data/value"), "changed").unwrap();
    assert_eq!(core.ask("owner.sock", "restore\n"), "copied\n");
    assert_eq!(fs::read(core.0.join("data/value")).unwrap(), THROWAWAY);
}

#[test]
fn a_wrong_setting_starts_nothing() {
    let core = Installed::new("setting", "4 2 1000 501\n", CLIENT, COURIER);
    for setting in [
        "",
        "4 2 1000\n",
        "4 3 1000 501\n",
        "4 2 1000 501 1\n",
        "4 2 x 501\n",
    ] {
        fs::write(core.0.join("core.setting"), setting).unwrap();
        let kernel = Kernel {
            client: CLIENT,
            courier: COURIER,
        };
        let error = serve(&core.0, NonZeroU32::new(COURIER).unwrap(), kernel).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{setting:?}");
    }
}
