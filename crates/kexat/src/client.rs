//! The connection to `kexatd`: the hello and what is asked after it.

use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use kexat_ipc::message::{
    CreateError, Edit, Edited, ListError, ListedLogin, ReplyError, Revealed, SetupError,
    VaultState, read_create_secret_reply, read_edit_reply, read_hello_reply, read_list_reply,
    read_reveal_reply, read_setup_reply, write_create_secret, write_delete_item, write_hello,
    write_list, write_reveal, write_set_value, write_setup,
};
use kexat_ipc::stream::TimedStream;
use kexat_sys::{PeerRefused, SecretBuf, check_peer, monotonic_now};
use kexat_types::MasterPassword;

use crate::add::Login;
use crate::problem::Problem;

/// The operation id of the first request, the second frame of its connection.
const REQUEST_OP_ID: u64 = 2;

/// The most parts of a list that are asked for, which is 100,000 logins. So a `kexatd` that never ends its
/// list cannot fill the memory (ADR 0060, amendment of 2027-01-01 on the list, point 2).
const MOST_PARTS: usize = 1_000;

/// Connects to `kexatd` and exchanges the hello. Returns the connection with the state of the vault, or
/// `None` if nobody listens. Every error of the connect counts as that: `kexatd` judges the folder of
/// the socket, and it gives the exact reason when it is started.
///
/// # Errors
///
/// [`Problem::NoAnswer`] if the other side closed the connection, broke the format or took longer than
/// `limit`. Nothing was asked of it then, so the caller may try again. [`Problem::OtherUser`] and
/// [`Problem::OtherBuild`] are final.
pub(crate) fn connect(
    socket: &Path,
    limit: Duration,
) -> Result<Option<(UnixStream, VaultState)>, Problem> {
    let Ok(stream) = UnixStream::connect(socket) else {
        return Ok(None);
    };
    // Before the first byte (ADR 0059, amendment of 2026-12-31, item 3).
    check_peer(&stream).map_err(|refused| match refused {
        PeerRefused::OtherUser => Problem::OtherUser,
        PeerRefused::Unknown(_) => Problem::NoAnswer,
    })?;
    let state = hello(&stream, limit)?;
    Ok(Some((stream, state)))
}

/// Exchanges the hello and returns the state of the vault.
fn hello(stream: &UnixStream, limit: Duration) -> Result<VaultState, Problem> {
    exchange(stream, limit, write_hello, read_hello_reply)
}

/// Asks for a new vault with the two entries of its master password, on a connection after its hello. The
/// connection ends with this call.
///
/// # Errors
///
/// The problem that `kexatd` names, and [`Problem::NoAnswer`] if it is not known what became of the
/// request.
pub(crate) fn setup(
    stream: UnixStream,
    limit: Duration,
    first: &MasterPassword<'_>,
    again: &MasterPassword<'_>,
) -> Result<(), Problem> {
    let write = |stream: &mut TimedStream<'_>| write_setup(stream, REQUEST_OP_ID, first, again);
    let read = |stream: &mut TimedStream<'_>| read_setup_reply(stream, REQUEST_OP_ID);
    match exchange(&stream, limit, write, read)? {
        (Ok(()), VaultState::Locked) => Ok(()),
        (Err(SetupError::VaultExists), _) => Err(Problem::VaultExists),
        (Err(SetupError::EntriesDiffer), _) => Err(Problem::EntriesDiffer),
        (Err(SetupError::StorageError), VaultState::Uninitialized) => Err(Problem::Storage),
        (Err(SetupError::VaultLocked | SetupError::StorageError), VaultState::Degraded(fault)) => {
            Err(Problem::of(fault))
        }
        // `read_setup_reply` refuses these.
        (Ok(()) | Err(SetupError::VaultLocked | SetupError::StorageError), _) => {
            Err(Problem::NoAnswer)
        }
    }
}

/// Saves a login, on a connection after its hello. The connection ends with this call. The password
/// leaves its locked buffer only here, and nothing is sent a second time.
///
/// # Errors
///
/// The problem that `kexatd` names. [`Problem::SaveUnknown`] for `storage_error` and for every missing or
/// invalid answer: the login may have been saved before the answer was lost (ADR 0060 section 1, the
/// client's side).
pub(crate) fn save(
    stream: UnixStream,
    limit: Duration,
    login: &Login,
    password: &[u8],
    master_password: &MasterPassword<'_>,
) -> Result<(), Problem> {
    let write = |stream: &mut TimedStream<'_>| {
        write_create_secret(
            stream,
            REQUEST_OP_ID,
            &login.name,
            &login.username,
            password,
            master_password,
        )
    };
    let read = |stream: &mut TimedStream<'_>| read_create_secret_reply(stream, REQUEST_OP_ID);
    let answer = exchange(&stream, limit, write, read).map_err(|_| Problem::SaveUnknown)?;
    match answer {
        (Ok(_), VaultState::Locked) => Ok(()),
        (Err(CreateError::LoginExists), _) => Err(Problem::LoginExists),
        (Err(CreateError::KeyNotOpened), _) => Err(Problem::KeyNotOpened),
        (Err(CreateError::InvalidRequest), _) => Err(Problem::Names),
        (Err(CreateError::VaultLocked), VaultState::Uninitialized) => Err(Problem::NoVault),
        (Err(CreateError::VaultLocked), VaultState::Degraded(fault)) => Err(Problem::of(fault)),
        // `read_create_secret_reply` refuses the two pairs that are here beside `storage_error`.
        (Ok(_) | Err(CreateError::VaultLocked | CreateError::StorageError), _) => {
            Err(Problem::SaveUnknown)
        }
    }
}

/// Asks for the whole list, part after part, on a connection after its hello. The connection ends with this
/// call. The logins come in the order of their ids. One that is saved while this runs can be missing. Every
/// part needs the master password, because nothing stays open between two requests.
///
/// # Errors
///
/// The problem that `kexatd` names, and [`Problem::NoList`] for `storage_error`, for every missing or invalid
/// answer, and for a list with more than [`MOST_PARTS`] parts. No part of the list is given then.
pub(crate) fn list(
    stream: UnixStream,
    limit: Duration,
    master_password: &MasterPassword<'_>,
) -> Result<Vec<ListedLogin>, Problem> {
    let mut logins: Vec<ListedLogin> = Vec::new();
    for op_id in (REQUEST_OP_ID..).take(MOST_PARTS) {
        let after = logins.last().map(|login| login.id);
        let write =
            |stream: &mut TimedStream<'_>| write_list(stream, op_id, after, master_password);
        let read = |stream: &mut TimedStream<'_>| read_list_reply(stream, op_id, after);
        match exchange(&stream, limit, write, read).map_err(|_| Problem::NoList)? {
            (Ok(part), VaultState::Locked) => {
                logins.extend(part.logins);
                if !part.more {
                    return Ok(logins);
                }
            }
            // `read_list_reply` refuses this pair.
            (Ok(_), _) => return Err(Problem::NoList),
            (Err(error), state) => return Err(refused(error, state, Problem::NoList)),
        }
    }
    Err(Problem::NoList)
}

/// Asks for the login with this name and this username, or the only one with this name, on a connection after
/// its hello. The connection ends with this call. The password of one login is read straight into the start of
/// `password`, which has to be as long as the longest one.
///
/// # Errors
///
/// The problem that `kexatd` names, and [`Problem::NotArrived`] for `storage_error` and for every missing or
/// invalid answer.
pub(crate) fn reveal(
    stream: UnixStream,
    limit: Duration,
    (name, username): (&str, Option<&str>),
    master_password: &MasterPassword<'_>,
    password: &mut SecretBuf,
) -> Result<Revealed, Problem> {
    let write = |stream: &mut TimedStream<'_>| {
        write_reveal(stream, REQUEST_OP_ID, name, username, master_password)
    };
    let password = password.expose_mut().try_into();
    let password = password.map_err(|_| Problem::NotArrived)?;
    let read = |stream: &mut TimedStream<'_>| read_reveal_reply(stream, REQUEST_OP_ID, password);
    match exchange(&stream, limit, write, read).map_err(|_| Problem::NotArrived)? {
        (Ok(found), VaultState::Locked) => Ok(found),
        // `read_reveal_reply` refuses this pair.
        (Ok(_), _) => Err(Problem::NotArrived),
        (Err(error), state) => Err(refused(error, state, Problem::NotArrived)),
    }
}

/// Replaces the password of the login with this name and this username, or deletes the login without
/// `passwords`, on a connection after its hello. `passwords` are the two entries of the new password, which
/// `kexatd` compares. The connection ends with this call, and nothing is sent a second time.
///
/// # Errors
///
/// The problem that `kexatd` names. [`Problem::ChangeUnknown`] or [`Problem::DeleteUnknown`] for
/// `storage_error` and for every missing or invalid answer, as in [`save`].
pub(crate) fn edit(
    stream: UnixStream,
    limit: Duration,
    (name, username): (&str, Option<&str>),
    passwords: Option<[&[u8]; 2]>,
    master_password: &MasterPassword<'_>,
) -> Result<Edited, Problem> {
    let (edit, lost) = match passwords {
        Some(_) => (Edit::SetValue, Problem::ChangeUnknown),
        None => (Edit::DeleteItem, Problem::DeleteUnknown),
    };
    let write = |stream: &mut TimedStream<'_>| match passwords {
        Some(new) => write_set_value(stream, REQUEST_OP_ID, name, username, new, master_password),
        None => write_delete_item(stream, REQUEST_OP_ID, name, username, master_password),
    };
    let read = |stream: &mut TimedStream<'_>| read_edit_reply(stream, REQUEST_OP_ID, edit);
    match exchange(&stream, limit, write, read).map_err(|_| lost)? {
        (Ok(edited), VaultState::Locked) => Ok(edited),
        // `read_edit_reply` refuses this pair.
        (Ok(_), _) => Err(lost),
        (Err(error), state) => Err(refused(error, state, lost)),
    }
}

/// The problem of a request on saved logins, from its error and the state beside it. `lost` is the one for a
/// cause that nobody knows.
fn refused(error: ListError, state: VaultState, lost: Problem) -> Problem {
    match (error, state) {
        (ListError::KeyNotOpened, _) => Problem::KeyNotOpened,
        (ListError::VaultLocked, VaultState::Uninitialized) => Problem::NoVault,
        (ListError::VaultLocked, VaultState::Degraded(fault)) => Problem::of(fault),
        // The replies of `kexatd` never have `vault_locked` here.
        (ListError::VaultLocked | ListError::StorageError, _) => lost,
    }
}

/// Sends one request and reads its reply, both within `limit`.
fn exchange<'a, T>(
    stream: &'a UnixStream,
    limit: Duration,
    write: impl FnOnce(&mut TimedStream<'a>) -> io::Result<()>,
    read: impl FnOnce(&mut TimedStream<'a>) -> Result<T, ReplyError>,
) -> Result<T, Problem> {
    let mut stream =
        TimedStream::new(stream, monotonic_now, limit).map_err(|_| Problem::NoAnswer)?;
    // A `kexatd` that refuses and closes can end the writing early. Its refusal may still be there to
    // read, and if it is not, the read fails too (ADR 0060 section 1, refusal frame).
    let _ = write(&mut stream);
    read(&mut stream).map_err(|error| match error {
        ReplyError::Outdated => Problem::OtherBuild,
        ReplyError::Refused | ReplyError::Frame(_) => Problem::NoAnswer,
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::Shutdown;
    use std::thread;

    use kexat_ipc::frame::{FrameError, Rule, write_refusal};
    use kexat_ipc::message::{
        self, Fault, LONGEST_PASSWORD, ListPart, Request, read_hello, write_create_secret_reply,
        write_edit_reply, write_hello_reply, write_list_reply, write_reveal_reply,
        write_setup_reply,
    };
    use kexat_types::LONGEST_MASTER_PASSWORD;

    use super::*;

    /// Two made-up master passwords.
    const MASTER: &[u8] = b"made-up master password";
    const AGAIN: &[u8] = b"made-up master password again";

    /// The master password of these bytes.
    fn master(bytes: &[u8]) -> MasterPassword<'_> {
        MasterPassword::new(bytes).unwrap()
    }

    /// The second entry of a new password, which is never the first one here: both are sent as they are.
    const OTHER_ENTRY: &[u8] = b"made-up other entry";

    /// Reads a request, checks its master password and the second entry of a new password, and returns it with
    /// the other secret.
    fn read_request(
        theirs: &mut UnixStream,
        op_id: u64,
    ) -> Result<(Request, [u8; LONGEST_PASSWORD]), FrameError> {
        let (mut secret, mut password) = ([0; LONGEST_PASSWORD], [0; LONGEST_MASTER_PASSWORD]);
        let mut again = [0; LONGEST_PASSWORD];
        let request = message::read_request(theirs, op_id, &mut secret, &mut again, &mut password)?;
        if let Request::SetValue { again_length, .. } = &request {
            assert!(again[..*again_length] == *OTHER_ENTRY);
        }
        let length = match &request {
            Request::Setup {
                master_password_length,
                ..
            }
            | Request::CreateSecret {
                master_password_length,
                ..
            }
            | Request::List {
                master_password_length,
                ..
            }
            | Request::Reveal {
                master_password_length,
                ..
            }
            | Request::SetValue {
                master_password_length,
                ..
            }
            | Request::DeleteItem {
                master_password_length,
                ..
            } => *master_password_length,
        };
        assert!(password[..length] == *MASTER);
        Ok((request, secret))
    }

    const LONG: Duration = Duration::from_secs(5);

    /// Runs `ask` against a made-up `kexatd` that does `act` and holds its end open until `ask` is over.
    fn against<T>(
        act: impl FnOnce(&mut UnixStream) + Send + 'static,
        ask: impl FnOnce(UnixStream) -> T,
    ) -> T {
        let (ours, mut theirs) = UnixStream::pair().unwrap();
        let peer = thread::spawn(move || {
            act(&mut theirs);
            // The end of the stream, or an error for a connection that ended otherwise.
            let _ = theirs.read_to_end(&mut Vec::new());
        });
        let answer = ask(ours);
        peer.join().unwrap();
        answer
    }

    #[test]
    fn nobody_listens_on_a_path_that_is_not_there() {
        let nobody = connect(Path::new("/nonexistent/agent.sock"), LONG);
        assert!(matches!(nobody, Ok(None)));
    }

    #[test]
    fn the_hello_gives_the_state_or_the_reason_for_none() {
        let greeted = against(
            |theirs| {
                read_hello(theirs).unwrap();
                write_hello_reply(theirs, VaultState::Locked).unwrap();
            },
            |ours| hello(&ours, LONG),
        );
        assert_eq!(greeted, Ok(VaultState::Locked));
        let (op_id, rule) = (1, Rule::Kind);
        for (error, problem) in [
            (FrameError::Outdated { op_id }, Problem::OtherBuild),
            (FrameError::Invalid { op_id, rule }, Problem::NoAnswer),
        ] {
            let refuse = move |theirs: &mut UnixStream| write_refusal(theirs, &error).unwrap();
            assert_eq!(against(refuse, |ours| hello(&ours, LONG)), Err(problem));
        }
    }

    /// `kexatd` closes a connection that is one too many like this.
    #[test]
    fn a_closed_or_silent_connection_is_no_answer() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        drop(theirs);
        assert_eq!(hello(&ours, LONG), Err(Problem::NoAnswer));
        let limit = Duration::from_millis(100);
        let asked = against(
            |_| {},
            |ours| setup(ours, limit, &master(MASTER), &master(AGAIN)),
        );
        assert_eq!(asked, Err(Problem::NoAnswer));
    }

    #[test]
    fn each_outcome_of_setup_has_its_result() {
        let (none, open) = (VaultState::Uninitialized, VaultState::Locked);
        let damaged = VaultState::Degraded(Fault::new(5, 0).unwrap());
        for (outcome, state, result) in [
            (Ok(()), open, Ok(())),
            (
                Err(SetupError::VaultExists),
                open,
                Err(Problem::VaultExists),
            ),
            (
                Err(SetupError::EntriesDiffer),
                none,
                Err(Problem::EntriesDiffer),
            ),
            (Err(SetupError::VaultLocked), damaged, Err(Problem::Damaged)),
            (Err(SetupError::StorageError), none, Err(Problem::Storage)),
            (
                Err(SetupError::StorageError),
                damaged,
                Err(Problem::Damaged),
            ),
        ] {
            let act = move |theirs: &mut UnixStream| {
                let (request, again) = read_request(theirs, 2).unwrap();
                let Request::Setup { again_length, .. } = request else {
                    panic!("another request");
                };
                assert!(again[..again_length] == *AGAIN);
                write_setup_reply(theirs, 2, state, outcome).unwrap();
            };
            let asked = against(act, |ours| {
                setup(ours, LONG, &master(MASTER), &master(AGAIN))
            });
            assert_eq!(asked, result, "{outcome:?}");
        }
    }

    /// A made-up password.
    const PASSWORD: &[u8] = b"made-up password";

    /// What becomes of a made-up login against a `kexatd` that does `act` after it has read the request.
    fn save_against(
        limit: Duration,
        act: impl FnOnce(&mut UnixStream) + Send + 'static,
    ) -> Result<(), Problem> {
        let login = Login {
            name: "made-up site".into(),
            username: "made-up person".into(),
        };
        let serve = move |theirs: &mut UnixStream| {
            let (request, password) = read_request(theirs, 2).unwrap();
            let Request::CreateSecret { login: sent, .. } = request else {
                panic!("another request");
            };
            assert_eq!(sent.name, b"made-up site");
            assert_eq!(sent.username, b"made-up person");
            assert!(password[..sent.password_length] == *PASSWORD);
            act(theirs);
        };
        against(serve, |ours| {
            save(ours, limit, &login, PASSWORD, &master(MASTER))
        })
    }

    #[test]
    fn each_answer_to_a_login_has_its_result() {
        let (none, open) = (VaultState::Uninitialized, VaultState::Locked);
        let damaged = VaultState::Degraded(Fault::new(5, 0).unwrap());
        let unknown = Err(Problem::SaveUnknown);
        for (answer, state, result) in [
            (Ok([7; 16]), open, Ok(())),
            (
                Err(CreateError::LoginExists),
                open,
                Err(Problem::LoginExists),
            ),
            (
                Err(CreateError::KeyNotOpened),
                open,
                Err(Problem::KeyNotOpened),
            ),
            (Err(CreateError::InvalidRequest), open, Err(Problem::Names)),
            (Err(CreateError::VaultLocked), none, Err(Problem::NoVault)),
            (
                Err(CreateError::VaultLocked),
                damaged,
                Err(Problem::Damaged),
            ),
            (Err(CreateError::StorageError), none, unknown),
            (Err(CreateError::StorageError), open, unknown),
            (Err(CreateError::StorageError), damaged, unknown),
        ] {
            let act = move |theirs: &mut UnixStream| {
                write_create_secret_reply(theirs, 2, state, answer).unwrap();
            };
            assert_eq!(save_against(LONG, act), result, "{result:?} {state:?}");
        }
    }

    /// The login may have been saved in each of these cases.
    #[test]
    fn without_a_valid_answer_it_is_not_known_whether_a_login_was_saved() {
        let unknown = Err(Problem::SaveUnknown);
        // Silence until the limit.
        assert_eq!(save_against(Duration::from_secs(1), |_| {}), unknown);
        let closed = |theirs: &mut UnixStream| theirs.shutdown(Shutdown::Both).unwrap();
        assert_eq!(save_against(LONG, closed), unknown);
        let to_another = |theirs: &mut UnixStream| {
            write_create_secret_reply(theirs, 3, VaultState::Locked, Ok([7; 16])).unwrap();
        };
        assert_eq!(save_against(LONG, to_another), unknown);
        for error in [
            FrameError::Outdated { op_id: 2 },
            FrameError::Invalid {
                op_id: 2,
                rule: Rule::Kind,
            },
        ] {
            let refuse = move |theirs: &mut UnixStream| write_refusal(theirs, &error).unwrap();
            assert_eq!(save_against(LONG, refuse), unknown);
        }
    }

    /// What [`reveal`] makes of the answer that `act` gives, with the buffer for the password.
    fn reveal_from(
        act: impl FnOnce(&mut UnixStream) + Send + 'static,
    ) -> (Result<Revealed, Problem>, Vec<u8>) {
        let mut password = SecretBuf::new(LONGEST_PASSWORD).unwrap();
        let answer_once = |theirs: &mut UnixStream| {
            let (request, _) = read_request(theirs, 2).unwrap();
            let Request::Reveal { target, .. } = request else {
                panic!("another request");
            };
            assert_eq!(
                (&target.name[..], target.username.as_deref()),
                (&b"made up"[..], Some(&b"me"[..]))
            );
            act(theirs);
        };
        let found = against(answer_once, |ours| {
            let asked = ("made up", Some("me"));
            reveal(ours, LONG, asked, &master(MASTER), &mut password)
        });
        (found, password.expose().to_vec())
    }

    #[test]
    fn each_answer_to_a_login_to_show_has_its_result() {
        let (none, open) = (VaultState::Uninitialized, VaultState::Locked);
        let damaged = VaultState::Degraded(Fault::new(5, 0).unwrap());
        let one = Revealed::One {
            username: "me".to_owned(),
            password_length: 7,
        };
        for (answer, state, result) in [
            (Ok(Revealed::None), open, Ok(Revealed::None)),
            (Ok(one.clone()), open, Ok(one)),
            (
                Err(ListError::KeyNotOpened),
                open,
                Err(Problem::KeyNotOpened),
            ),
            (Err(ListError::VaultLocked), none, Err(Problem::NoVault)),
            (Err(ListError::VaultLocked), damaged, Err(Problem::Damaged)),
            (Err(ListError::StorageError), open, Err(Problem::NotArrived)),
            (Err(ListError::StorageError), none, Err(Problem::NotArrived)),
        ] {
            let is_one = matches!(answer, Ok(Revealed::One { .. }));
            let (found, password) = reveal_from(move |theirs| {
                let answer = answer.as_ref().map_err(|error| *error);
                write_reveal_reply(theirs, 2, state, answer, b"made up").unwrap();
            });
            assert_eq!(found, result);
            assert_eq!(password.starts_with(b"made up"), is_one);
        }
    }

    #[test]
    fn without_a_valid_answer_no_login_is_shown() {
        let lost = Err(Problem::NotArrived);
        let closed = |theirs: &mut UnixStream| theirs.shutdown(Shutdown::Both).unwrap();
        assert_eq!(reveal_from(closed).0, lost);
        let to_another = |theirs: &mut UnixStream| {
            write_reveal_reply(theirs, 3, VaultState::Locked, Ok(&Revealed::None), b"").unwrap();
        };
        assert_eq!(reveal_from(to_another).0, lost);
        let cut_off = |theirs: &mut UnixStream| {
            let one = Revealed::One {
                username: String::new(),
                password_length: 7,
            };
            let mut frame = Vec::new();
            let open = VaultState::Locked;
            write_reveal_reply(&mut frame, 2, open, Ok(&one), b"made up").unwrap();
            theirs.write_all(&frame[..frame.len() - 1]).unwrap();
            theirs.shutdown(Shutdown::Both).unwrap();
        };
        assert_eq!(reveal_from(cut_off).0, lost);
    }

    /// What becomes of a change, or of a delete without `password`, with a `kexatd` that reads the request and
    /// then does `act`.
    fn edit_from(
        password: Option<&'static [u8]>,
        act: impl FnOnce(&mut UnixStream) + Send + 'static,
    ) -> Result<Edited, Problem> {
        let act = move |theirs: &mut UnixStream| {
            let (target, sent) = match read_request(theirs, 2).unwrap() {
                (
                    Request::SetValue {
                        target,
                        password_length,
                        ..
                    },
                    secret,
                ) => (target, Some(secret[..password_length].to_vec())),
                (Request::DeleteItem { target, .. }, _) => (target, None),
                _ => panic!("another request"),
            };
            assert_eq!(target.name, b"made up");
            assert_eq!(target.username.as_deref(), Some(&b"me"[..]));
            assert!(sent.as_deref() == password);
            act(theirs);
        };
        let target = ("made up", Some("me"));
        against(act, |ours| {
            let passwords = password.map(|new| [new, OTHER_ENTRY]);
            edit(ours, LONG, target, passwords, &master(MASTER))
        })
    }

    #[test]
    fn each_answer_to_a_change_or_a_delete_has_its_result() {
        let (none, open) = (VaultState::Uninitialized, VaultState::Locked);
        let damaged = VaultState::Degraded(Fault::new(5, 0).unwrap());
        let (locked, storage) = (ListError::VaultLocked, ListError::StorageError);
        for (password, call, lost) in [
            (
                Some(&b"made-up new"[..]),
                Edit::SetValue,
                Problem::ChangeUnknown,
            ),
            (None, Edit::DeleteItem, Problem::DeleteUnknown),
        ] {
            let not_in_full = Edited::NotInFull(vec!["me".to_owned()]);
            let differ = password.map(|_| Edited::EntriesDiffer);
            let answers = [Edited::Done, Edited::NoLogin, not_in_full];
            for edited in answers.into_iter().chain(differ) {
                let answer = edited.clone();
                let reply = move |theirs: &mut UnixStream| {
                    write_edit_reply(theirs, 2, call, open, Ok(&answer)).unwrap();
                };
                assert_eq!(edit_from(password, reply), Ok(edited));
            }
            for (error, state, problem) in [
                (locked, none, Problem::NoVault),
                (locked, damaged, Problem::Damaged),
                (ListError::KeyNotOpened, open, Problem::KeyNotOpened),
                (storage, none, lost),
                (storage, open, lost),
                (storage, damaged, lost),
            ] {
                let reply = move |theirs: &mut UnixStream| {
                    write_edit_reply(theirs, 2, call, state, Err(error)).unwrap();
                };
                assert_eq!(edit_from(password, reply), Err(problem));
            }
            // No answer, one to another request, and one that is cut off.
            let closed = |theirs: &mut UnixStream| theirs.shutdown(Shutdown::Both).unwrap();
            assert_eq!(edit_from(password, closed), Err(lost));
            let to_another = move |theirs: &mut UnixStream| {
                write_edit_reply(theirs, 3, call, open, Ok(&Edited::Done)).unwrap();
            };
            assert_eq!(edit_from(password, to_another), Err(lost));
            let cut_off = move |theirs: &mut UnixStream| {
                let mut frame = Vec::new();
                write_edit_reply(&mut frame, 2, call, open, Ok(&Edited::Done)).unwrap();
                theirs.write_all(&frame[..frame.len() - 1]).unwrap();
                theirs.shutdown(Shutdown::Both).unwrap();
            };
            assert_eq!(edit_from(password, cut_off), Err(lost));
        }
    }

    /// A part of a made-up list with the logins of these numbers.
    fn part(numbers: impl Iterator<Item = u8>, more: bool) -> ListPart {
        let login = |number| ListedLogin {
            id: [number; 16],
            name: format!("made-up site {number}"),
            username: String::new(),
        };
        let logins = numbers.map(login).collect();
        ListPart { logins, more }
    }

    /// The list from a `kexatd` that gives these replies one after the other. Each request goes on from the
    /// login that is named beside the reply.
    fn list_from(
        replies: Vec<(Option<u8>, VaultState, Result<ListPart, ListError>)>,
        then: impl FnOnce(&mut UnixStream) + Send + 'static,
    ) -> Result<Vec<ListedLogin>, Problem> {
        let act = move |theirs: &mut UnixStream| {
            for (op_id, (after, state, answer)) in (2..).zip(replies) {
                let (request, _) = read_request(theirs, op_id).unwrap();
                let Request::List { after: asked, .. } = request else {
                    panic!("another request");
                };
                assert_eq!(asked, after.map(|number| [number; 16]));
                let answer = answer.as_ref().map_err(|error| *error);
                write_list_reply(theirs, op_id, state, answer).unwrap();
            }
            then(theirs);
        };
        against(act, |ours| list(ours, LONG, &master(MASTER)))
    }

    #[test]
    fn a_list_comes_whole_from_all_its_parts() {
        let open = VaultState::Locked;
        let nothing = list_from(vec![(None, open, Ok(part(0..0, false)))], |_| {});
        assert_eq!(nothing, Ok(vec![]));
        let replies = vec![
            (None, open, Ok(part(1..101, true))),
            (Some(100), open, Ok(part(101..102, true))),
            (Some(101), open, Ok(part(102..202, false))),
        ];
        assert_eq!(list_from(replies, |_| {}), Ok(part(1..202, false).logins));
        // The logins after the first part are gone.
        let replies = vec![
            (None, open, Ok(part(1..3, true))),
            (Some(2), open, Ok(part(0..0, false))),
        ];
        assert_eq!(list_from(replies, |_| {}), Ok(part(1..3, false).logins));
    }

    #[test]
    fn a_list_that_does_not_come_whole_is_a_problem() {
        let (none, open) = (VaultState::Uninitialized, VaultState::Locked);
        let damaged = VaultState::Degraded(Fault::new(5, 0).unwrap());
        let locked = ListError::VaultLocked;
        let storage = ListError::StorageError;
        for (error, state, problem) in [
            (locked, none, Problem::NoVault),
            (locked, damaged, Problem::Damaged),
            (ListError::KeyNotOpened, open, Problem::KeyNotOpened),
            (storage, none, Problem::NoList),
            (storage, open, Problem::NoList),
            (storage, damaged, Problem::NoList),
        ] {
            let first = || (None, open, Ok(part(1..2, true)));
            let replies = vec![(None, state, Err(error))];
            assert_eq!(list_from(replies, |_| {}), Err(problem));
            let replies = vec![first(), (Some(1), state, Err(error))];
            assert_eq!(list_from(replies, |_| {}), Err(problem));
        }
        let closed = |theirs: &mut UnixStream| theirs.shutdown(Shutdown::Both).unwrap();
        let first = || vec![(None, open, Ok(part(1..3, true)))];
        assert_eq!(list_from(vec![], closed), Err(Problem::NoList));
        assert_eq!(list_from(first(), closed), Err(Problem::NoList));
        // The second part starts with the last login of the first one. Who takes it gets a good end after it.
        let again = move |theirs: &mut UnixStream| {
            let (part, last) = (part(2..4, true), part(4..5, false));
            for (op_id, part) in [(3, part), (4, last)] {
                if read_request(theirs, op_id).is_ok() {
                    write_list_reply(theirs, op_id, open, Ok(&part)).unwrap();
                }
            }
        };
        assert_eq!(list_from(first(), again), Err(Problem::NoList));
    }

    /// Each part is valid and has a higher id than the one before.
    #[test]
    fn a_list_without_an_end_is_a_problem() {
        let endless = |theirs: &mut UnixStream| {
            for op_id in 2_u64.. {
                let Ok((Request::List { .. }, _)) = read_request(theirs, op_id) else {
                    return;
                };
                let mut part = part(0..1, true);
                part.logins[0].id[..8].copy_from_slice(&op_id.to_be_bytes());
                write_list_reply(theirs, op_id, VaultState::Locked, Ok(&part)).unwrap();
            }
        };
        assert_eq!(
            against(endless, |ours| list(ours, LONG, &master(MASTER))),
            Err(Problem::NoList)
        );
    }
}
