//! Tests of the running program. Every password here is made up.

#![cfg(test)]

use std::fs::{self, DirBuilder};
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use kexat_ipc::{EXIT_FOLDER, EXIT_RUNNING, FOLDER, RUN_FOLDER, SOCKET};

/// A home folder of its own for one test, with the trial folder in it.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        if home.exists() {
            fs::remove_dir_all(&home).unwrap();
        }
        fs::create_dir(&home).unwrap();
        DirBuilder::new()
            .mode(0o700)
            .create(home.join(FOLDER))
            .unwrap();
        Self(home)
    }

    fn folder(&self) -> PathBuf {
        self.0.join(FOLDER)
    }

    fn socket(&self) -> PathBuf {
        self.folder().join(RUN_FOLDER).join(SOCKET)
    }

    fn spawn(&self) -> Daemon {
        let child = Command::new(env!("CARGO_BIN_EXE_kexatd"))
            .env_clear()
            .env("HOME", &self.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        Daemon(child.unwrap())
    }

    /// Starts `kexatd` and waits until it accepts connections.
    fn start(&self) -> Daemon {
        let daemon = self.spawn();
        drop(self.connect());
        daemon
    }

    fn connect(&self) -> UnixStream {
        for _ in 0..200 {
            if let Ok(stream) = UnixStream::connect(self.socket()) {
                stream
                    .set_read_timeout(Some(Duration::from_secs(20)))
                    .unwrap();
                return stream;
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("kexatd does not answer");
    }
}

/// A running `kexatd`, which ends with the test.
struct Daemon(Child);

impl Daemon {
    fn kill(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }

    /// Waits for the end, checks that nothing was printed, and returns the exit code.
    fn code(mut self) -> Option<i32> {
        let code = self.0.wait().unwrap().code();
        let mut printed = String::new();
        self.0
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut printed)
            .unwrap();
        self.0
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut printed)
            .unwrap();
        assert_eq!(printed, "");
        code
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_second_kexatd_ends_and_the_first_goes_on() {
    let home = Home::new("second");
    let _first = home.start();
    assert_eq!(home.spawn().code(), Some(EXIT_RUNNING.into()));
    home.connect();
}

#[test]
fn deleting_the_run_folder_does_not_make_room_for_a_second_kexatd() {
    let home = Home::new("lock");
    let _first = home.start();
    fs::remove_dir_all(home.folder().join(RUN_FOLDER)).unwrap();
    assert_eq!(home.spawn().code(), Some(EXIT_RUNNING.into()));
}

#[test]
fn a_folder_that_is_missing_or_open_to_others_is_refused() {
    let home = Home::new("open");
    fs::set_permissions(home.folder(), PermissionsExt::from_mode(0o750)).unwrap();
    assert_eq!(home.spawn().code(), Some(EXIT_FOLDER.into()));
    fs::remove_dir(home.folder()).unwrap();
    assert_eq!(home.spawn().code(), Some(EXIT_FOLDER.into()));
    assert!(!home.folder().exists());
    let other = home.0.join("other");
    DirBuilder::new().mode(0o700).create(&other).unwrap();
    std::os::unix::fs::symlink(&other, home.folder()).unwrap();
    assert_eq!(home.spawn().code(), Some(EXIT_FOLDER.into()));
}

#[test]
fn the_socket_of_a_killed_kexatd_is_replaced() {
    let home = Home::new("killed");
    home.start().kill();
    assert!(home.socket().exists());
    assert!(UnixStream::connect(home.socket()).is_err());
    home.start();
}

/// Without `getpeereid` the user of a peer is not known, and nobody gets in.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_peer_that_cannot_be_checked_is_closed() {
    let home = Home::new("peer");
    let _daemon = home.start();
    assert_eq!(home.connect().read(&mut [0]).unwrap(), 0);
}

#[cfg(target_os = "macos")]
mod with_peers {
    use std::os::unix::fs::symlink;

    use kexat_ipc::{
        BUILD, Call, Kind, Refusal, Reply, Text, VAULT_FOLDER, VaultState, read_reply, write_call,
    };
    use kexat_types::{BorrowedSecret, ItemId};

    use super::*;

    const MARK: &[u8] = b"made-up-5f0c2b9e";

    /// A connection after its hello.
    struct Client(UnixStream, u64);

    impl Client {
        fn new(home: &Home, state: VaultState) -> Self {
            let mut client = Self(home.connect(), 0);
            let reply = client.ask(Kind::Hello, &Call::Hello { build: BUILD });
            assert_eq!(
                reply,
                Reply::Hello {
                    build: BUILD,
                    state
                }
            );
            client
        }

        fn ask(&mut self, kind: Kind, call: &Call<'_>) -> Reply {
            self.1 = self.1.checked_add(1).unwrap();
            write_call(&mut &self.0, self.1, call).unwrap();
            read_reply(&mut &self.0, self.1, kind).unwrap()
        }

        fn add(&mut self, name: &str) -> ItemId {
            let name = Text::new(name.as_bytes().to_vec()).unwrap();
            let username = Text::new(b"ana".to_vec()).unwrap();
            let value = BorrowedSecret::new(MARK);
            let call = Call::Create {
                name: &name,
                username: &username,
                value,
            };
            match self.ask(Kind::Create, &call) {
                Reply::Created { id } => id,
                other => panic!("{other:?}"),
            }
        }

        fn is_mark(&mut self, id: ItemId) {
            let length = u32::try_from(MARK.len()).unwrap();
            assert_eq!(
                self.ask(Kind::Reveal, &Call::Reveal { id }),
                Reply::Value { length }
            );
            let mut value = vec![0; MARK.len()];
            self.0.read_exact(&mut value).unwrap();
            assert_eq!(value, MARK);
        }
    }

    /// Checks that no file under the folder holds the password in the clear.
    fn is_sealed(folder: &Path) {
        for entry in fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                is_sealed(&entry.path());
            } else if kind.is_file() {
                let bytes = fs::read(entry.path()).unwrap();
                assert!(
                    !bytes.windows(MARK.len()).any(|part| part == MARK),
                    "{entry:?}"
                );
            }
        }
    }

    #[test]
    fn a_link_that_changes_does_not_move_a_running_kexatd() {
        let (first, second) = (Home::new("link-first"), Home::new("link-second"));
        let link = Home(first.0.with_file_name("link"));
        let _ = fs::remove_file(&link.0);
        symlink(&first.0, &link.0).unwrap();
        let _daemon = link.start();
        fs::remove_file(&link.0).unwrap();
        symlink(&second.0, &link.0).unwrap();
        let mut client = Client::new(&first, VaultState::Uninitialized);
        assert_eq!(client.ask(Kind::Setup, &Call::Setup), Reply::Done);
        assert!(first.folder().join(VAULT_FOLDER).exists());
        assert!(!second.folder().join(VAULT_FOLDER).exists());
    }

    #[test]
    fn a_damaged_vault_is_named_and_kexatd_can_still_be_ended() {
        let home = Home::new("damaged");
        let data = home.folder().join("data");
        DirBuilder::new().mode(0o700).create(&data).unwrap();
        fs::write(data.join("CURRENT"), "no name of a generation").unwrap();
        let daemon = home.start();
        let state = VaultState::Degraded {
            reason: 5,
            detail: 0,
        };
        let mut client = Client::new(&home, state);
        let locked = Reply::Refused(Refusal::VaultLocked);
        assert_eq!(client.ask(Kind::Setup, &Call::Setup), locked);
        assert_eq!(client.ask(Kind::List, &Call::List { after: None }), locked);
        assert_eq!(client.ask(Kind::Stop, &Call::Stop), Reply::Done);
        assert_eq!(daemon.code(), Some(0));
        assert_eq!(fs::read_dir(&data).unwrap().count(), 1);
    }

    #[test]
    fn a_login_survives_a_stop_and_a_kill() {
        let home = Home::new("whole");
        let daemon = home.start();
        let mut client = Client::new(&home, VaultState::Uninitialized);
        let locked = Reply::Refused(Refusal::VaultLocked);
        assert_eq!(client.ask(Kind::List, &Call::List { after: None }), locked);
        assert_eq!(client.ask(Kind::Setup, &Call::Setup), Reply::Done);
        let first = client.add("mail");
        client.is_mark(first);
        assert_eq!(client.ask(Kind::Stop, &Call::Stop), Reply::Done);
        assert_eq!(daemon.code(), Some(0));
        is_sealed(&home.folder());

        let mut daemon = home.start();
        let mut client = Client::new(&home, VaultState::Unlocked);
        client.is_mark(first);
        let second = client.add("bank");
        daemon.kill();
        is_sealed(&home.folder());

        let _daemon = home.start();
        let mut client = Client::new(&home, VaultState::Unlocked);
        client.is_mark(first);
        client.is_mark(second);
        let Reply::Rows { rows, more } = client.ask(Kind::List, &Call::List { after: None }) else {
            panic!("no rows");
        };
        assert_eq!((rows.len(), more), (2, false));
        let nobody = ItemId::from_bytes([0xFF; 16]).unwrap();
        let nothing = Reply::Refused(Refusal::NothingAvailable);
        assert_eq!(
            client.ask(Kind::Reveal, &Call::Reveal { id: nobody }),
            nothing
        );
    }

    #[test]
    fn a_second_setup_changes_nothing() {
        let home = Home::new("twice");
        let _daemon = home.start();
        let mut client = Client::new(&home, VaultState::Uninitialized);
        assert_eq!(client.ask(Kind::Setup, &Call::Setup), Reply::Done);
        let id = client.add("mail");
        let refused = Reply::Refused(Refusal::InvalidRequest);
        assert_eq!(client.ask(Kind::Setup, &Call::Setup), refused);
        client.is_mark(id);
    }

    #[test]
    fn the_ninth_connection_is_closed_and_the_others_go_on() {
        let home = Home::new("ninth");
        let _daemon = home.start();
        // The connection of `start` may still hold its place for a moment.
        thread::sleep(Duration::from_millis(500));
        let mut eight: Vec<_> = (0..8)
            .map(|_| Client::new(&home, VaultState::Uninitialized))
            .collect();
        assert_eq!(home.connect().read(&mut [0]).unwrap(), 0);
        assert_eq!(eight[7].ask(Kind::Setup, &Call::Setup), Reply::Done);
    }
}
