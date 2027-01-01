//! The connection to `kexatd`: the hello and the one request after it.

use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use kexat_ipc::message::{
    CreateError, ReplyError, SetupError, VaultState, read_create_secret_reply, read_hello_reply,
    read_setup_reply, write_create_secret, write_hello, write_setup,
};
use kexat_ipc::stream::TimedStream;
use kexat_sys::{PeerRefused, check_peer, monotonic_now};

use crate::add::Login;
use crate::problem::Problem;

/// The operation id of the request, the second frame of its connection.
const REQUEST_OP_ID: u64 = 2;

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

/// Asks for a new vault, on a connection after its hello. The connection ends with this call.
///
/// # Errors
///
/// The problem that `kexatd` names, and [`Problem::NoAnswer`] if it is not known what became of the
/// request.
pub(crate) fn setup(stream: UnixStream, limit: Duration) -> Result<(), Problem> {
    let write = |stream: &mut TimedStream<'_>| write_setup(stream, REQUEST_OP_ID);
    let read = |stream: &mut TimedStream<'_>| read_setup_reply(stream, REQUEST_OP_ID);
    match exchange(&stream, limit, write, read)? {
        (Ok(()), VaultState::Unlocked) => Ok(()),
        (Err(SetupError::VaultExists), _) => Err(Problem::VaultExists),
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
) -> Result<(), Problem> {
    let write = |stream: &mut TimedStream<'_>| {
        write_create_secret(
            stream,
            REQUEST_OP_ID,
            &login.name,
            &login.username,
            password,
        )
    };
    let read = |stream: &mut TimedStream<'_>| read_create_secret_reply(stream, REQUEST_OP_ID);
    let answer = exchange(&stream, limit, write, read).map_err(|_| Problem::SaveUnknown)?;
    match answer {
        (Ok(_), VaultState::Unlocked) => Ok(()),
        (Err(CreateError::LoginExists), _) => Err(Problem::LoginExists),
        (Err(CreateError::InvalidRequest), _) => Err(Problem::Names),
        (Err(CreateError::VaultLocked), VaultState::Uninitialized) => Err(Problem::NoVault),
        (Err(CreateError::VaultLocked), VaultState::Degraded(fault)) => Err(Problem::of(fault)),
        // `read_create_secret_reply` refuses the two pairs that are here beside `storage_error`.
        (Ok(_) | Err(CreateError::VaultLocked | CreateError::StorageError), _) => {
            Err(Problem::SaveUnknown)
        }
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
    use std::io::Read;
    use std::net::Shutdown;
    use std::thread;

    use kexat_ipc::frame::{FrameError, Rule, write_refusal};
    use kexat_ipc::message::{
        Fault, LONGEST_PASSWORD, Request, read_hello, read_request, write_create_secret_reply,
        write_hello_reply, write_setup_reply,
    };

    use super::*;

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
                write_hello_reply(theirs, VaultState::Unlocked).unwrap();
            },
            |ours| hello(&ours, LONG),
        );
        assert_eq!(greeted, Ok(VaultState::Unlocked));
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
        let asked = against(|_| {}, |ours| setup(ours, limit));
        assert_eq!(asked, Err(Problem::NoAnswer));
    }

    #[test]
    fn each_outcome_of_setup_has_its_result() {
        let (none, open) = (VaultState::Uninitialized, VaultState::Unlocked);
        let damaged = VaultState::Degraded(Fault::new(5, 0).unwrap());
        for (outcome, state, result) in [
            (Ok(()), open, Ok(())),
            (
                Err(SetupError::VaultExists),
                open,
                Err(Problem::VaultExists),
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
                let request = read_request(theirs, 2, &mut [0; LONGEST_PASSWORD]).unwrap();
                assert!(matches!(request, Request::Setup));
                write_setup_reply(theirs, 2, state, outcome).unwrap();
            };
            let asked = against(act, |ours| setup(ours, LONG));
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
            let mut password = [0; LONGEST_PASSWORD];
            let request = read_request(theirs, 2, &mut password).unwrap();
            let Request::CreateSecret(sent) = request else {
                panic!("another request");
            };
            assert_eq!(sent.name, b"made-up site");
            assert_eq!(sent.username, b"made-up person");
            assert!(password[..sent.password_length] == *PASSWORD);
            act(theirs);
        };
        against(serve, |ours| save(ours, limit, &login, PASSWORD))
    }

    #[test]
    fn each_answer_to_a_login_has_its_result() {
        let (none, open) = (VaultState::Uninitialized, VaultState::Unlocked);
        let damaged = VaultState::Degraded(Fault::new(5, 0).unwrap());
        let unknown = Err(Problem::SaveUnknown);
        for (answer, state, result) in [
            (Ok([7; 16]), open, Ok(())),
            (
                Err(CreateError::LoginExists),
                open,
                Err(Problem::LoginExists),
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
            write_create_secret_reply(theirs, 3, VaultState::Unlocked, Ok([7; 16])).unwrap();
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
}
