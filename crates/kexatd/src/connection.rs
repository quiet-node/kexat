//! The connections: who gets one, and the hello and the requests on it (ADR 0060, sections 1 to 3).

use std::io::{self, Read};
use std::mem;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard};
use std::thread;

use kexat_ipc::frame::{FrameError, write_refusal};
use kexat_ipc::message::{
    LONGEST_PASSWORD, ListError, Request, read_hello, read_request, write_create_secret_reply,
    write_hello_reply, write_list_reply, write_setup_reply,
};
use kexat_ipc::stream::{FRAME_TIME, HELLO_TIME, TimedStream};
use kexat_sys::{SecretBuf, check_peer, monotonic_now};

use crate::vault::{Job, Opening};

/// The most connections at one time (SA 3.2). One more is closed at once.
const MOST_CONNECTIONS: usize = 32;

/// The most jobs that can wait for the vault: one of each connection, which asks for the next one only
/// after the answer, and the one that ends the process. So handing over that last one never blocks.
pub(crate) const MOST_JOBS: usize = MOST_CONNECTIONS + 1;

/// Each connection holds this for reading while it has a buffer for a password.
static PASSWORDS: RwLock<()> = RwLock::new(());

/// Waits until no connection has a password any more, and lets none read one again. A return from `main`
/// wipes no buffer of another thread, so the process calls this before (ADR 0045, amendment of 2026-12-31
/// with corrections before the secret buffer, point 4).
///
/// The caller has dropped the receiver of the jobs, and with it the passwords in them. So a connection
/// holds its password for the time of one frame at most, and then needs the time for its reply.
pub(crate) fn wait_for_passwords() {
    // Never unlocked again.
    mem::forget(PASSWORDS.write());
}

/// Accepts connections and gives each a thread of its own, until an `accept` fails. Nothing here waits
/// for a peer (ADR 0055, item 2).
///
/// No error is tried again, because it could come back at once for ever and keep a processor busy. The
/// standard library already repeats a call that a signal has interrupted. An aborted connection is no
/// exception: by the source of XNU, which was read on 2027-01-01 and not tested, macOS accepts a local
/// connection whose peer is gone like any other, and gives that error again and again for a listener
/// that takes no more.
///
/// The end of the process is safe: the vault first finishes the job that it has begun. A setup that is
/// cut off still leaves no vault or a whole one, and a save that is cut off leaves the whole login or
/// nothing of it. The next `kexat` starts `kexatd` again.
pub(crate) fn accept_all(listener: &UnixListener, jobs: &SyncSender<Job>) {
    // Each connection holds a copy, so the number of copies beside this one is that of the connections.
    let places = Arc::new(());
    while let Ok((stream, _)) = listener.accept() {
        if Arc::strong_count(&places) > MOST_CONNECTIONS {
            continue;
        }
        let (place, jobs) = (Arc::clone(&places), jobs.clone());
        // When the system gives no thread, the connection is closed and the next one gets its chance.
        let _ = thread::Builder::new().spawn(move || {
            // It goes before the stream, so a peer that sees the end finds the place free.
            let _place = place;
            // The time of the hello runs from here, so that the check of the peer counts too.
            let Ok(hello) = TimedStream::new(&stream, monotonic_now, HELLO_TIME) else {
                return;
            };
            if check_peer(&stream).is_ok() {
                serve(&stream, hello, &jobs);
            }
        });
    }
    // This fails only when the vault has ended, and the process with it.
    let _ = jobs.send(Job::End);
}

/// Serves a connection whose peer has passed the check, until its end. `hello` is the same stream with
/// the time for the hello, which runs already. The caller closes the stream.
fn serve(stream: &UnixStream, hello: TimedStream<'_>, jobs: &SyncSender<Job>) {
    if let Err(error) = requests(stream, hello, jobs)
        && let Ok(mut frame) = limited(stream)
    {
        // The connection ends in every case, so nothing changes when the refusal does not arrive.
        let _ = write_refusal(&mut frame, &error);
    }
}

/// Reads the hello and then one request after the other, and answers each before the next one.
///
/// # Errors
///
/// The reason for the end. That the peer has closed the connection is one too.
fn requests(
    stream: &UnixStream,
    mut hello: TimedStream<'_>,
    jobs: &SyncSender<Job>,
) -> Result<(), FrameError> {
    read_hello(&mut hello)?;
    let state = ask(jobs, Job::State)?;
    write_hello_reply(&mut limited(stream)?, state).map_err(ended)?;
    // The open of the vault that gave the first part of the list that this connection reads.
    let mut listed: Option<Opening> = None;
    // The hello has the operation id 1.
    for op_id in 2..=u64::MAX {
        let (request, _held, password) = next_request(stream, op_id)?;
        match request {
            Request::Setup => {
                let (outcome, state) = ask(jobs, Job::Setup)?;
                write_setup_reply(&mut limited(stream)?, op_id, state, outcome)
            }
            Request::CreateSecret(login) => {
                let (outcome, state) = ask(jobs, |answer| Job::Save(login, password, answer))?;
                write_create_secret_reply(&mut limited(stream)?, op_id, state, outcome)
            }
            Request::List(after) => {
                let (outcome, state) = ask(jobs, |answer| Job::List(after, answer))?;
                // All parts of a list are from one open. In between, somebody can have put another vault in
                // the place, and a list of both would be true for none (ADR 0060, amendment of 2027-01-01 on
                // the list, point 2).
                if after.is_none() {
                    listed = None;
                }
                let outcome = outcome.and_then(|(part, opening)| {
                    let first = listed.get_or_insert_with(|| Opening::clone(&opening));
                    if Arc::ptr_eq(first, &opening) {
                        Ok(part)
                    } else {
                        Err(ListError::StorageError)
                    }
                });
                let outcome = outcome.as_ref().map_err(|error| *error);
                write_list_reply(&mut limited(stream)?, op_id, state, outcome)
            }
        }
        .map_err(ended)?;
    }
    Ok(())
}

/// Waits without a limit for the first byte of the next request, then reads the rest in the time for a
/// frame (ADR 0060 section 1, Deadlines). The buffer holds the password of a login at its start, and only
/// zero bytes for another request. Its drop wipes it, also after an error in the middle of the password.
/// The guard of [`PASSWORDS`] has to outlive it.
///
/// # Errors
///
/// As [`requests`]. Without locked memory for a password the connection ends too: nothing of the request
/// but its first byte has been read then, so nobody knows which reply it waits for.
fn next_request(
    stream: &UnixStream,
    op_id: u64,
) -> Result<(Request, RwLockReadGuard<'static, ()>, SecretBuf), FrameError> {
    let mut idle = stream;
    let mut first = [0];
    // The frame before has left its timeout on the socket. macOS refuses this call when the peer has
    // closed the connection: a request that still waits there is dropped, as nobody reads its answer.
    idle.set_read_timeout(None).map_err(ended)?;
    idle.read_exact(&mut first).map_err(ended)?;
    let held = PASSWORDS.read().unwrap_or_else(PoisonError::into_inner);
    let no_memory = FrameError::Stream(io::ErrorKind::OutOfMemory);
    let mut password = SecretBuf::new(LONGEST_PASSWORD).map_err(|_| no_memory)?;
    let buffer = <&mut [u8; LONGEST_PASSWORD]>::try_from(password.expose_mut());
    let mut frame = first.as_slice().chain(limited(stream)?);
    let request = read_request(&mut frame, op_id, buffer.map_err(|_| no_memory)?)?;
    Ok((request, held, password))
}

/// The stream with the time for one frame, which starts now.
///
/// # Errors
///
/// The error of the clock, as the end of the stream: without a clock there is no limit.
fn limited(stream: &UnixStream) -> Result<TimedStream<'_>, FrameError> {
    TimedStream::new(stream, monotonic_now, FRAME_TIME).map_err(ended)
}

/// An error of the stream, without its text. No refusal frame follows it.
fn ended(error: io::Error) -> FrameError {
    FrameError::Stream(error.kind())
}

/// Hands a job to the thread of the vault and waits for the answer.
///
/// # Errors
///
/// An error of the stream when that thread has ended, which it does only with the process.
fn ask<T>(jobs: &SyncSender<Job>, job: impl FnOnce(SyncSender<T>) -> Job) -> Result<T, FrameError> {
    let gone = FrameError::Stream(io::ErrorKind::BrokenPipe);
    let (answer, result) = sync_channel(1);
    jobs.send(job(answer)).map_err(|_| gone)?;
    result.recv().map_err(|_| gone)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::Shutdown;
    use std::path::Path;
    use std::process::{self, Command};
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Receiver;
    use std::time::Duration;
    use std::{env, fs};

    use kexat_ipc::message::{
        CreateError, ListPart, ListedLogin, ReplyError, SetupError, VaultState,
        read_create_secret_reply, read_hello_reply, read_list_reply, read_setup_reply,
        write_create_secret, write_hello, write_list, write_setup,
    };

    use super::*;
    use crate::run_folder::tests::Home;
    use crate::vault::{self, Saved, tests::place};

    /// Long enough for every answer, so that a test fails instead of waiting for ever.
    const PATIENCE: Duration = Duration::from_secs(20);

    /// A made-up vault that can be set up once and saves nothing. Gives back how many requests have
    /// reached it.
    fn vault(jobs: &Receiver<Job>) -> usize {
        let mut requests: usize = 0;
        let mut state = VaultState::Uninitialized;
        for job in jobs {
            match job {
                Job::State(answer) => answer.send(state).unwrap(),
                Job::Setup(answer) => {
                    let outcome = match state {
                        VaultState::Uninitialized => Ok(()),
                        _ => Err(SetupError::VaultExists),
                    };
                    requests = requests.saturating_add(1);
                    state = VaultState::Unlocked;
                    answer.send((outcome, state)).unwrap();
                }
                Job::Save(_, _, answer) => {
                    requests = requests.saturating_add(1);
                    answer.send((Err(CreateError::VaultLocked), state)).unwrap();
                }
                Job::List(_, answer) => {
                    requests = requests.saturating_add(1);
                    answer.send((Err(ListError::VaultLocked), state)).unwrap();
                }
                Job::End => break,
            }
        }
        requests
    }

    /// Runs `client` against a connection with this limit for the hello. Gives back how many requests
    /// have reached the vault when the connection has ended.
    fn requests_of(limit: Duration, client: impl FnOnce(&UnixStream)) -> usize {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_read_timeout(Some(PATIENCE)).unwrap();
        let (jobs, inbox) = sync_channel(1);
        let vault = thread::spawn(move || vault(&inbox));
        let served = thread::spawn(move || {
            let hello = TimedStream::new(&theirs, monotonic_now, limit).unwrap();
            serve(&theirs, hello, &jobs);
        });
        client(&ours);
        drop(ours);
        served.join().unwrap();
        vault.join().unwrap()
    }

    /// Greets, and returns the state in the reply.
    fn greet(mut stream: &UnixStream) -> Result<VaultState, ReplyError> {
        write_hello(&mut stream).unwrap();
        read_hello_reply(&mut stream)
    }

    /// Whether the other side closes the connection with nothing more on it. Linux reports the bytes that
    /// the other side has not read as a reset.
    fn is_closed(mut stream: &UnixStream) -> bool {
        match stream.read(&mut [0]) {
            Ok(count) => count == 0,
            Err(error) => error.kind() == io::ErrorKind::ConnectionReset,
        }
    }

    #[test]
    fn another_build_is_refused() {
        let count = requests_of(HELLO_TIME, |mut stream| {
            let mut frame = Vec::new();
            write_hello(&mut frame).unwrap();
            // The first byte of the build, after the header and the tag and length of the field.
            frame[22] = 1;
            stream.write_all(&frame).unwrap();
            assert_eq!(read_hello_reply(&mut stream), Err(ReplyError::Outdated));
            assert!(is_closed(stream));
        });
        assert_eq!(count, 0);
    }

    #[test]
    fn a_request_that_breaks_a_rule_is_refused_and_does_not_reach_the_vault() {
        // A setup in the place of the hello, a second hello, and a setup with a wrong id.
        for (greets, op_id) in [(false, 1), (true, 1), (true, 3)] {
            let count = requests_of(HELLO_TIME, |mut stream| {
                if greets {
                    greet(stream).unwrap();
                }
                if greets && op_id == 1 {
                    write_hello(&mut stream).unwrap();
                } else {
                    write_setup(&mut stream, op_id).unwrap();
                }
                let reply = read_setup_reply(&mut stream, op_id);
                assert_eq!(reply, Err(ReplyError::Refused), "{greets} {op_id}");
                assert!(is_closed(stream), "{greets} {op_id}");
            });
            assert_eq!(count, 0, "{greets} {op_id}");
        }
    }

    #[test]
    fn a_silent_peer_is_closed_without_an_answer_when_the_time_of_the_hello_is_over() {
        let limit = Duration::from_millis(200);
        requests_of(limit, |stream| assert!(is_closed(stream)));
        requests_of(limit, |mut stream| {
            stream.write_all(&[0]).unwrap();
            assert!(is_closed(stream));
        });
    }

    /// Longer than the limit of the hello, whose timeout stays on the socket.
    #[test]
    fn the_wait_between_two_requests_has_no_limit() {
        let count = requests_of(Duration::from_secs(1), |mut stream| {
            greet(stream).unwrap();
            thread::sleep(Duration::from_secs(2));
            write_setup(&mut stream, 2).unwrap();
            let reply = read_setup_reply(&mut stream, 2);
            assert_eq!(reply, Ok((Ok(()), VaultState::Unlocked)));
            // Each request has the next operation id.
            write_setup(&mut stream, 3).unwrap();
            let reply = read_setup_reply(&mut stream, 3);
            assert_eq!(
                reply,
                Ok((Err(SetupError::VaultExists), VaultState::Unlocked))
            );
        });
        assert_eq!(count, 2);
    }

    #[test]
    fn a_request_that_stops_after_its_first_byte_ends_the_connection() {
        let count = requests_of(HELLO_TIME, |mut stream| {
            greet(stream).unwrap();
            stream.write_all(&[0]).unwrap();
            assert!(is_closed(stream));
        });
        assert_eq!(count, 0);
    }

    /// What the thread of the vault does: [`vault::run`], or the same with a test in front of the save.
    type RunVault = fn(&Path, &Receiver<Job>);

    /// Runs `clients` beside a real vault, which is not set up yet and runs as `run` says. Gives them its
    /// folder and a function that makes one more connection, with the hello behind it.
    fn beside_a_vault(
        test: &str,
        run: RunVault,
        clients: impl FnOnce(&Path, &dyn Fn() -> UnixStream),
    ) {
        let home = Home::new(test);
        let folder = place(&home);
        let (jobs, inbox) = sync_channel(MOST_JOBS);
        let vault = {
            let folder = folder.clone();
            thread::spawn(move || run(&folder, &inbox))
        };
        let connect = || {
            let (ours, theirs) = UnixStream::pair().unwrap();
            ours.set_read_timeout(Some(PATIENCE)).unwrap();
            let jobs = jobs.clone();
            thread::spawn(move || {
                let hello = TimedStream::new(&theirs, monotonic_now, HELLO_TIME).unwrap();
                serve(&theirs, hello, &jobs);
            });
            greet(&ours).unwrap();
            ours
        };
        clients(&folder, &connect);
        jobs.send(Job::End).unwrap();
        vault.join().unwrap();
    }

    /// Asks for a new vault in the first request of a connection.
    fn set_up(mut stream: &UnixStream) {
        write_setup(&mut stream, 2).unwrap();
        let reply = read_setup_reply(&mut stream, 2);
        assert_eq!(reply, Ok((Ok(()), VaultState::Unlocked)));
    }

    /// Asks to save a login with a made-up password, and gives back the answer and the state beside it.
    fn save(mut stream: &UnixStream, op_id: u64, name: &str) -> (Saved, VaultState) {
        write_create_secret(&mut stream, op_id, name, "", b"made up").unwrap();
        read_create_secret_reply(&mut stream, op_id).unwrap()
    }

    #[test]
    fn a_login_is_saved_once_over_all_connections() {
        beside_a_vault("save", vault::run, |_, connect| {
            let (first, second) = (connect(), connect());
            let locked = Err(CreateError::VaultLocked);
            let none = VaultState::Uninitialized;
            assert_eq!(save(&first, 2, "made up"), (locked, none));
            // The connection goes on after an error, with the next operation id.
            write_setup(&mut &first, 3).unwrap();
            let reply = read_setup_reply(&mut &first, 3);
            assert_eq!(reply, Ok((Ok(()), VaultState::Unlocked)));

            let (saved, state) = save(&first, 4, "made up");
            assert!(saved.is_ok());
            assert_eq!(state, VaultState::Unlocked);
            let exists = (Err(CreateError::LoginExists), VaultState::Unlocked);
            assert_eq!(save(&second, 2, "made up"), exists);
            let (other, _) = save(&second, 3, "made up too");
            assert!(other.is_ok());
            assert_ne!(other, saved);

            let invalid = (Err(CreateError::InvalidRequest), VaultState::Unlocked);
            assert_eq!(save(&second, 4, "made\nup"), invalid);
            assert!(save(&second, 5, "made up last").0.is_ok());
        });
    }

    /// A made-up password that no name has.
    const CANARY: &[u8] = b"made-up canary password;";

    /// Asks for a part of the list. No byte of the reply is from [`CANARY`].
    fn list(
        mut stream: &UnixStream,
        op_id: u64,
        after: Option<[u8; 16]>,
    ) -> (Result<ListPart, ListError>, VaultState) {
        write_list(&mut stream, op_id, after).unwrap();
        let mut frame = vec![0; 16];
        stream.read_exact(&mut frame).unwrap();
        let length = u32::from_be_bytes(frame[..4].try_into().unwrap());
        let mut payload = vec![0; usize::try_from(length).unwrap()];
        stream.read_exact(&mut payload).unwrap();
        assert!(!payload.windows(CANARY.len()).any(|part| part == CANARY));
        frame.extend(payload);
        read_list_reply(&mut &frame[..], op_id, after).unwrap()
    }

    /// Every login has the longest name and the longest username, so each full part is the largest one.
    #[test]
    fn a_long_list_comes_in_parts_and_has_each_login_once() {
        beside_a_vault("list-parts", vault::run, |_, connect| {
            let locked = (Err(ListError::VaultLocked), VaultState::Uninitialized);
            assert_eq!(list(&connect(), 2, None), locked);
            set_up(&connect());
            let (stream, username) = (connect(), "u".repeat(256));
            let names: Vec<String> = (0..201).map(|number| format!("{number:0>256}")).collect();
            for (name, op_id) in names.iter().zip(2..) {
                write_create_secret(&mut &stream, op_id, name, &username, CANARY).unwrap();
                let (saved, _) = read_create_secret_reply(&mut &stream, op_id).unwrap();
                assert!(saved.is_ok());
            }
            let (stream, mut logins) = (connect(), Vec::new());
            for (op_id, count, more) in [(2, 100, true), (3, 100, true), (4, 1, false)] {
                let after = logins.last().map(|login: &ListedLogin| login.id);
                let (part, state) = list(&stream, op_id, after);
                let part = part.unwrap();
                let found = (part.logins.len(), part.more, state);
                assert_eq!(found, (count, more, VaultState::Unlocked));
                logins.extend(part.logins);
            }
            assert!(logins.iter().all(|login| login.username == username));
            let mut listed: Vec<String> = logins.into_iter().map(|login| login.name).collect();
            listed.sort_unstable();
            assert!(listed == names);
        });
    }

    /// Between two parts somebody deletes the vault and sets up a new one. The rest of the list is refused, and
    /// a new list is the one of the new vault.
    #[test]
    fn the_parts_of_a_list_are_from_one_open_of_the_vault() {
        beside_a_vault("list-two-vaults", vault::run, |folder, connect| {
            set_up(&connect());
            let stream = connect();
            for op_id in 2..103 {
                assert!(save(&stream, op_id, &format!("made up {op_id}")).0.is_ok());
            }
            let (part, _) = list(&stream, 103, None);
            let part = part.unwrap();
            assert!(part.more);
            fs::remove_dir_all(folder).unwrap();
            set_up(&connect());
            let last = part.logins.last().map(|login| login.id);
            let refused = (Err(ListError::StorageError), VaultState::Unlocked);
            for op_id in [104, 105] {
                assert_eq!(list(&stream, op_id, last), refused);
            }
            let empty = ListPart {
                logins: vec![],
                more: false,
            };
            assert_eq!(list(&stream, 106, None), (Ok(empty), VaultState::Unlocked));
        });
    }

    /// Every byte arrives at the step that saves. That `OpenVault::add_login` keeps every byte of this login
    /// is the test `a_saved_login_is_there_after_a_new_open` of the store.
    #[test]
    fn every_byte_of_a_login_gets_to_the_step_that_saves_it() {
        const NAME: &str = "made-up whole name";
        const USERNAME: &str = "made-up whole username";
        /// Made up. Each pair of bytes is there once, so that a cut, a shift or a repeat shows.
        fn password() -> Vec<u8> {
            (0x4000_u16..0x4200).flat_map(u16::to_be_bytes).collect()
        }
        assert_eq!(password().len(), LONGEST_PASSWORD);

        // A difference ends the thread of the vault, and the client gets no answer.
        let run: RunVault = |folder, jobs| {
            vault::run_with(folder, jobs, |vault, name, username, bytes| {
                assert_eq!((name, username), (NAME, USERNAME));
                assert!(bytes == password());
                vault.add_login(name, username, bytes)
            });
        };
        beside_a_vault("bytes", run, |_, connect| {
            let stream = connect();
            set_up(&stream);
            write_create_secret(&mut &stream, 3, NAME, USERNAME, &password()).unwrap();
            let (saved, _) = read_create_secret_reply(&mut &stream, 3).unwrap();
            assert!(saved.is_ok());
        });
    }

    #[test]
    fn of_two_saves_of_one_pair_at_the_same_time_exactly_one_is_done() {
        beside_a_vault("same-time", vault::run, |_, connect| {
            let streams = [connect(), connect()];
            set_up(&connect());
            let start = Barrier::new(streams.len());
            // Many rounds, because the two seldom meet.
            for op_id in 2..=20 {
                let name = format!("made up {op_id}");
                let save_with_other = |stream: &UnixStream| {
                    start.wait();
                    save(stream, op_id, &name).0
                };
                let answers = thread::scope(|scope| {
                    let other = scope.spawn(|| save_with_other(&streams[0]));
                    [save_with_other(&streams[1]), other.join().unwrap()]
                });
                let saved = answers.iter().filter(|answer| answer.is_ok()).count();
                assert_eq!(saved, 1, "{op_id}");
                assert!(answers.contains(&Err(CreateError::LoginExists)), "{op_id}");
            }
        });
    }

    #[test]
    fn a_save_into_a_deleted_vault_is_not_reported_as_done() {
        beside_a_vault("gone", vault::run, |folder, connect| {
            let stream = connect();
            set_up(&stream);
            fs::remove_dir_all(folder).unwrap();
            let none = VaultState::Uninitialized;
            let answer = save(&stream, 3, "made up");
            assert_eq!(answer, (Err(CreateError::StorageError), none));
        });
    }

    #[test]
    fn a_save_that_is_cut_off_does_not_reach_the_vault() {
        let mut frame = Vec::new();
        write_create_secret(&mut frame, 2, "made up", "", b"made up").unwrap();
        // In the header, in the names, and before the last byte of the password.
        for end in [1, 20, frame.len().saturating_sub(1)] {
            let count = requests_of(HELLO_TIME, |mut stream| {
                greet(stream).unwrap();
                stream.write_all(&frame[..end]).unwrap();
                stream.shutdown(Shutdown::Write).unwrap();
                assert!(is_closed(stream), "{end}");
            });
            assert_eq!(count, 0, "{end}");
        }
    }

    #[test]
    fn a_client_that_does_not_wait_for_its_answer_stops_nobody() {
        beside_a_vault("left", vault::run, |_, connect| {
            let other = connect();
            set_up(&other);
            let stream = connect();
            write_create_secret(&mut &stream, 2, "made up", "", b"made up").unwrap();
            drop(stream);
            // That save can come before this one, after it, or on macOS never.
            let (answer, state) = save(&other, 3, "made up");
            assert!(matches!(answer, Ok(_) | Err(CreateError::LoginExists)));
            assert_eq!(state, VaultState::Unlocked);
            let exists = Err(CreateError::LoginExists);
            assert_eq!(save(&other, 4, "made up").0, exists);
        });
    }

    /// Tells a copy of this test program to do the wait, after which no connection of its process can
    /// read a password.
    const WAIT: &str = "KEXATD_TEST_WAIT";

    #[test]
    fn the_end_waits_until_no_connection_has_a_password() {
        if env::var_os(WAIT).is_none() {
            let ended = Command::new(env::current_exe().unwrap())
                .arg("--exact")
                .arg("connection::tests::the_end_waits_until_no_connection_has_a_password")
                .env(WAIT, "1")
                .status()
                .unwrap();
            assert_eq!(ended.code(), Some(9));
            return;
        }
        // While a connection waits for the answer to a save, it still holds the lock.
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (jobs, inbox) = sync_channel(1);
        let served = thread::spawn(move || {
            let hello = TimedStream::new(&theirs, monotonic_now, HELLO_TIME).unwrap();
            serve(&theirs, hello, &jobs);
        });
        write_hello(&mut &ours).unwrap();
        write_create_secret(&mut &ours, 2, "made up", "", b"made up").unwrap();
        let Ok(Job::State(state)) = inbox.recv() else {
            panic!("no hello");
        };
        state.send(VaultState::Unlocked).unwrap();
        let save = inbox.recv().unwrap();
        assert!(matches!(save, Job::Save(..)));
        assert!(PASSWORDS.try_write().is_err());
        // Without an answer the connection ends.
        drop(save);
        served.join().unwrap();
        assert!(PASSWORDS.try_write().is_ok());

        // The wait ends only after the one that still reads a request.
        let (ours, theirs) = UnixStream::pair().unwrap();
        thread::spawn(move || assert!(next_request(&theirs, 2).is_err()));
        (&ours).write_all(&[0]).unwrap();
        let is_held = (0..2_000).any(|_| {
            thread::sleep(Duration::from_millis(10));
            PASSWORDS.try_write().is_err()
        });
        assert!(is_held);
        let is_closed = AtomicBool::new(false);
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(200));
                is_closed.store(true, Ordering::SeqCst);
                ours.shutdown(Shutdown::Both).unwrap();
            });
            wait_for_passwords();
            assert!(is_closed.load(Ordering::SeqCst));
        });
        assert!(PASSWORDS.try_read().is_err());
        // Only a copy that has run this test ends with this code.
        process::exit(9);
    }

    /// The error is that nobody waits at a listener that does not block. It would come again at once.
    #[test]
    fn a_failed_accept_ends_the_process() {
        let home = crate::run_folder::tests::Home::new("accept");
        let listener = UnixListener::bind(home.0.join("socket")).unwrap();
        listener.set_nonblocking(true).unwrap();
        let (jobs, inbox) = sync_channel(MOST_JOBS);
        thread::spawn(move || accept_all(&listener, &jobs));
        assert!(matches!(inbox.recv_timeout(PATIENCE), Ok(Job::End)));
    }
}
