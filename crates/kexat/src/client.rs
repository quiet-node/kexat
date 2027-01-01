//! The connection to `kexatd`: the hello and the setup request.

use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use kexat_ipc::message::{
    ReplyError, SetupError, VaultState, read_hello_reply, read_setup_reply, write_hello,
    write_setup,
};
use kexat_ipc::stream::TimedStream;
use kexat_sys::{PeerRefused, check_peer, monotonic_now};

use crate::problem::Problem;

/// The operation id of the setup request, the second frame of its connection.
const SETUP_OP_ID: u64 = 2;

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
    let write = |stream: &mut TimedStream<'_>| write_setup(stream, SETUP_OP_ID);
    let read = |stream: &mut TimedStream<'_>| read_setup_reply(stream, SETUP_OP_ID);
    match exchange(&stream, limit, write, read)? {
        (Ok(()), VaultState::Unlocked) => Ok(()),
        (Err(SetupError::VaultExists), _) => Err(Problem::VaultExists),
        // The last flush can fail for a vault that has its name already, and that then opens or not.
        (Err(SetupError::StorageError), VaultState::Unlocked) => Err(Problem::NotFlushed),
        (Err(SetupError::StorageError), VaultState::Uninitialized) => Err(Problem::Storage),
        (Err(SetupError::VaultLocked | SetupError::StorageError), VaultState::Degraded(fault)) => {
            Err(Problem::of(fault))
        }
        (Err(SetupError::RandomError), _) => Err(Problem::NoRandom),
        // `read_setup_reply` refuses these.
        (Ok(()) | Err(SetupError::VaultLocked), _) => Err(Problem::NoAnswer),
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
    use kexat_ipc::message::{Fault, read_hello, read_setup, write_hello_reply, write_setup_reply};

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

    /// The result of a hello that gets these bytes as its answer.
    fn greeted_with(answer: Vec<u8>) -> Result<VaultState, Problem> {
        let act = move |theirs: &mut UnixStream| {
            read_hello(theirs).unwrap();
            theirs.write_all(&answer).unwrap();
            // macOS gives an error if the other side has closed already.
            let _ = theirs.shutdown(Shutdown::Write);
        };
        against(act, |ours| hello(&ours, LONG))
    }

    /// The reply to the hello as `kexatd` writes it.
    fn hello_reply(state: VaultState) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_hello_reply(&mut bytes, state).unwrap();
        bytes
    }

    /// The refusal frame for this error.
    fn refusal(error: FrameError) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_refusal(&mut bytes, &error).unwrap();
        bytes
    }

    /// The result of a setup that gets this reply.
    fn asked(outcome: Result<(), SetupError>, state: VaultState) -> Result<(), Problem> {
        let act = move |theirs: &mut UnixStream| {
            read_setup(theirs, 2).unwrap();
            write_setup_reply(theirs, 2, state, outcome).unwrap();
        };
        against(act, |ours| setup(ours, LONG))
    }

    /// The state of a vault that does not open for this reason.
    fn degraded(reason: u16) -> VaultState {
        VaultState::Degraded(Fault::new(reason, 0).unwrap())
    }

    #[test]
    fn nobody_listens_on_a_path_that_is_not_there() {
        let nobody = connect(Path::new("/nonexistent/agent.sock"), LONG);
        assert!(matches!(nobody, Ok(None)));
    }

    #[test]
    fn the_hello_returns_the_state() {
        for state in [VaultState::Uninitialized, degraded(5), VaultState::Unlocked] {
            assert_eq!(greeted_with(hello_reply(state)), Ok(state));
        }
    }

    #[test]
    fn another_build_is_told_from_no_answer() {
        let outdated = refusal(FrameError::Outdated { op_id: 1 });
        assert_eq!(greeted_with(outdated), Err(Problem::OtherBuild));
        // The build is the last field.
        let mut other = hello_reply(VaultState::Unlocked);
        *other.last_mut().unwrap() ^= 1;
        assert_eq!(greeted_with(other), Err(Problem::OtherBuild));
    }

    #[test]
    fn an_answer_that_breaks_the_format_is_no_answer() {
        let whole = hello_reply(VaultState::Unlocked);
        let mut other_kind = whole.clone();
        other_kind[7] ^= 1;
        let invalid = refusal(FrameError::Invalid {
            op_id: 1,
            rule: Rule::Kind,
        });
        let mut cut = whole;
        cut.pop();
        for answer in [Vec::new(), cut, other_kind, invalid] {
            assert_eq!(greeted_with(answer), Err(Problem::NoAnswer));
        }
    }

    /// As `kexatd` does with a connection that is one too many.
    #[test]
    fn a_connection_closed_without_a_byte_is_no_answer() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        drop(theirs);
        assert_eq!(hello(&ours, LONG), Err(Problem::NoAnswer));
        let (ours, theirs) = UnixStream::pair().unwrap();
        drop(theirs);
        assert_eq!(setup(ours, LONG), Err(Problem::NoAnswer));
    }

    #[test]
    fn a_silent_peer_costs_no_more_than_the_limit() {
        let limit = Duration::from_millis(100);
        let silent = |_: &mut UnixStream| {};
        let greeted = against(silent, |ours| hello(&ours, limit));
        assert_eq!(greeted, Err(Problem::NoAnswer));
        let asked = against(silent, |ours| setup(ours, limit));
        assert_eq!(asked, Err(Problem::NoAnswer));
    }

    #[test]
    fn setup_is_done_only_after_the_reply_done() {
        let (none, open) = (VaultState::Uninitialized, VaultState::Unlocked);
        assert_eq!(asked(Ok(()), open), Ok(()));
        for (outcome, state, problem) in [
            (Err(SetupError::VaultExists), open, Problem::VaultExists),
            (Err(SetupError::VaultLocked), degraded(5), Problem::Damaged),
            (
                Err(SetupError::VaultLocked),
                degraded(13),
                Problem::NotOpened,
            ),
            (Err(SetupError::StorageError), none, Problem::Storage),
            (Err(SetupError::StorageError), open, Problem::NotFlushed),
            (Err(SetupError::StorageError), degraded(5), Problem::Damaged),
            (Err(SetupError::RandomError), none, Problem::NoRandom),
        ] {
            assert_eq!(asked(outcome, state), Err(problem), "{outcome:?}");
        }
    }
}
