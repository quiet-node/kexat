//! Tests of the running program. Every password here is made up.

#![cfg(test)]

use std::fs::{self, DirBuilder};
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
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
                // macOS refuses it once `kexatd` has closed the connection. No read waits then.
                let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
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
fn a_kexatd_that_nobody_can_reach_ends() {
    let gone: [fn(&Home); 4] = [
        |home| fs::remove_dir_all(home.folder()).unwrap(),
        |home| fs::rename(home.folder(), home.0.join("moved")).unwrap(),
        |home| fs::remove_dir_all(home.folder().join(RUN_FOLDER)).unwrap(),
        |home| {
            fs::remove_file(home.socket()).unwrap();
            drop(UnixListener::bind(home.socket()).unwrap());
        },
    ];
    for (case, lose) in gone.into_iter().enumerate() {
        let home = Home::new(&format!("lost-{case}"));
        let mut daemon = home.start();
        lose(&home);
        let ended = (0..200).any(|_| {
            thread::sleep(Duration::from_millis(50));
            daemon.0.try_wait().unwrap().is_some()
        });
        assert!(ended, "case {case}");
        assert_eq!(daemon.code(), Some(0), "case {case}");
    }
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
    use kexat_types::{BorrowedSecret, ItemId, RecordKind, VersionNumber};

    use super::*;

    const MARK: &[u8] = b"made-up-5f0c2b9e";
    const OTHER_MARK: &[u8] = b"made-up-77d1";
    const ALL: Call<'_> = Call::List {
        after: None,
        deleted: false,
    };
    const DELETED: Call<'_> = Call::List {
        after: None,
        deleted: true,
    };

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
            self.create(&Call::Create {
                kind: RecordKind::Login,
                name: &name,
                username: &username,
                website: &Text::new(Vec::new()).unwrap(),
                value: Some(BorrowedSecret::new(MARK)),
            })
        }

        fn create(&mut self, call: &Call<'_>) -> ItemId {
            match self.ask(Kind::Create, call) {
                Reply::Created { id, version } => {
                    assert_eq!(version, VersionNumber::FIRST);
                    id
                }
                other => panic!("{other:?}"),
            }
        }

        fn is_mark(&mut self, id: ItemId) {
            self.is(id, None, MARK);
        }

        fn is(&mut self, id: ItemId, version: Option<VersionNumber>, password: &[u8]) {
            let length = u32::try_from(password.len()).unwrap();
            assert_eq!(
                self.ask(Kind::Reveal, &Call::Reveal { id, version }),
                Reply::Value { length }
            );
            let mut value = vec![0; password.len()];
            self.0.read_exact(&mut value).unwrap();
            assert_eq!(value, password);
        }

        /// The name, the username and the version of each row.
        fn rows(&mut self, call: &Call<'_>) -> Vec<(String, String, u64)> {
            let Reply::Rows { rows, more: false } = self.ask(Kind::List, call) else {
                panic!("no rows");
            };
            let shown = |text: &Text| text.as_str().to_owned();
            rows.iter()
                .map(|row| (shown(&row.name), shown(&row.username), row.version.get()))
                .collect()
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
                for mark in [MARK, OTHER_MARK] {
                    let is_shown = bytes.windows(mark.len()).any(|part| part == mark);
                    assert!(!is_shown, "{entry:?}");
                }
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
            reason: 4,
            detail: 0,
        };
        let mut client = Client::new(&home, state);
        let locked = Reply::Refused(Refusal::VaultLocked);
        assert_eq!(client.ask(Kind::Setup, &Call::Setup), locked);
        assert_eq!(client.ask(Kind::List, &ALL), locked);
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
        assert_eq!(client.ask(Kind::List, &ALL), locked);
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
        let Reply::Rows { rows, more } = client.ask(Kind::List, &ALL) else {
            panic!("no rows");
        };
        assert_eq!((rows.len(), more), (2, false));
        let nobody = ItemId::from_bytes([0xFF; 16]).unwrap();
        let nothing = Reply::Refused(Refusal::NothingAvailable);
        assert_eq!(
            client.ask(
                Kind::Reveal,
                &Call::Reveal {
                    id: nobody,
                    version: None
                }
            ),
            nothing
        );
    }

    /// The password of a login that the vault made.
    fn generated(client: &mut Client, id: ItemId) -> String {
        let reveal = Call::Reveal { id, version: None };
        let reply = client.ask(Kind::Reveal, &reveal);
        assert_eq!(reply, Reply::Value { length: 20 });
        let mut value = [0; 20];
        client.0.read_exact(&mut value).unwrap();
        assert!(value.iter().all(u8::is_ascii_alphanumeric));
        String::from_utf8(value.to_vec()).unwrap()
    }

    #[test]
    fn a_website_an_api_key_and_a_generated_password_are_saved() {
        let home = Home::new("kinds");
        let _daemon = home.start();
        let mut client = Client::new(&home, VaultState::Uninitialized);
        assert_eq!(client.ask(Kind::Setup, &Call::Setup), Reply::Done);
        let text = |value: &str| Text::new(value.as_bytes().to_vec()).unwrap();
        let (name, none, host) = (text("bank"), text(""), text("example.com"));
        let login = |website| Call::Create {
            kind: RecordKind::Login,
            name: &name,
            username: &none,
            website,
            value: None,
        };
        let id = client.create(&login(&host));
        let first = generated(&mut client, id);
        let bad = text("https://example.com");
        let reply = client.ask(Kind::Create, &login(&bad));
        assert_eq!(reply, Reply::Refused(Refusal::BadHost));

        let set_value = Call::SetValue {
            id,
            expected: VersionNumber::FIRST,
            value: None,
        };
        let version = VersionNumber::new(2).unwrap();
        let reply = client.ask(Kind::SetValue, &set_value);
        assert_eq!(reply, Reply::Changed { version });
        assert_ne!(generated(&mut client, id), first);

        let api_key = client.create(&Call::Create {
            kind: RecordKind::ApiKey,
            name: &text("cloud"),
            username: &none,
            website: &none,
            value: Some(BorrowedSecret::new(MARK)),
        });
        client.is_mark(api_key);
        let set_value = Call::SetValue {
            id: api_key,
            expected: VersionNumber::FIRST,
            value: None,
        };
        let invalid = Reply::Refused(Refusal::InvalidRequest);
        assert_eq!(client.ask(Kind::SetValue, &set_value), invalid);

        let Reply::Rows { rows, more: false } = client.ask(Kind::List, &ALL) else {
            panic!("no rows");
        };
        let mut rows: Vec<_> = rows
            .iter()
            .map(|row| (row.name.as_str(), row.kind.number(), row.website.as_str()))
            .collect();
        rows.sort_unstable();
        assert_eq!(rows, [("bank", 3, "example.com"), ("cloud", 1, "")]);
        is_sealed(&home.folder());
    }

    #[test]
    fn a_login_is_changed_deleted_and_brought_back() {
        let home = Home::new("changes");
        let daemon = home.start();
        let mut client = Client::new(&home, VaultState::Uninitialized);
        assert_eq!(client.ask(Kind::Setup, &Call::Setup), Reply::Done);
        let id = client.add("mail");
        let version = |number| VersionNumber::new(number).unwrap();
        let changed = |number| Reply::Changed {
            version: version(number),
        };
        let conflict = Reply::Refused(Refusal::VersionConflict);
        let nothing = Reply::Refused(Refusal::NothingAvailable);

        let set_value = |expected| Call::SetValue {
            id,
            expected: version(expected),
            value: Some(BorrowedSecret::new(OTHER_MARK)),
        };
        assert_eq!(client.ask(Kind::SetValue, &set_value(1)), changed(2));
        assert_eq!(client.ask(Kind::SetValue, &set_value(1)), conflict);
        client.is(id, None, OTHER_MARK);
        client.is(id, Some(version(1)), MARK);

        let name = Text::new(b"post".to_vec()).unwrap();
        let edit = |expected| Call::Edit {
            id,
            expected: version(expected),
            name: Some(&name),
            username: None,
        };
        assert_eq!(client.ask(Kind::Edit, &edit(1)), conflict);
        assert_eq!(client.ask(Kind::Edit, &edit(2)), changed(3));
        let row = |number| vec![("post".to_owned(), "ana".to_owned(), number)];
        assert_eq!(client.rows(&ALL), row(3));

        let delete = |expected| Call::Delete {
            id,
            expected: version(expected),
        };
        assert_eq!(client.ask(Kind::Delete, &delete(2)), conflict);
        assert_eq!(client.ask(Kind::Delete, &delete(3)), changed(3));
        assert_eq!(client.ask(Kind::Delete, &delete(3)), nothing);
        let reveal = Call::Reveal { id, version: None };
        assert_eq!(client.ask(Kind::Reveal, &reveal), nothing);
        assert_eq!(client.ask(Kind::Stop, &Call::Stop), Reply::Done);
        assert_eq!(daemon.code(), Some(0));

        let _daemon = home.start();
        let mut client = Client::new(&home, VaultState::Unlocked);
        assert_eq!(client.rows(&ALL), []);
        assert_eq!(client.rows(&DELETED), row(3));
        let restore = |expected, number| Call::Restore {
            id,
            expected: version(expected),
            number: version(number),
        };
        assert_eq!(client.ask(Kind::Restore, &restore(2, 1)), conflict);
        assert_eq!(client.ask(Kind::Restore, &restore(3, 9)), nothing);
        assert_eq!(client.ask(Kind::Restore, &restore(3, 1)), changed(4));
        client.is_mark(id);
        assert_eq!(
            client.rows(&ALL),
            [("mail".to_owned(), "ana".to_owned(), 4)]
        );
        assert_eq!(client.rows(&DELETED), []);

        let call = Call::Versions {
            id,
            after: Some(version(1)),
        };
        let Reply::Versions {
            versions,
            more: false,
        } = client.ask(Kind::Versions, &call)
        else {
            panic!("no versions");
        };
        let numbers: Vec<_> = versions.iter().map(|one| one.number.get()).collect();
        assert_eq!(numbers, [2, 3, 4]);
        assert!(versions.iter().all(|one| one.saved_at > 1_700_000_000));
        is_sealed(&home.folder());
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
