//! One connection: the hello, then one request after the other.

use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{SyncSender, sync_channel};

use kexat_ipc::{
    Answer, BUILD, Deadline, FRAME_TIME, FrameError, HELLO_TIME, Kind, Request, Text, TimedStream,
    VaultState, is_password, read_request, write_answer, write_refusal,
};
use kexat_sys::SecretBuf;
use kexat_types::{BorrowedSecret, RecordKind, VersionNumber};

use crate::vault::{Job, Outcome, Task};

/// How a connection ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// The peer is done, or it broke a rule.
    Closed,
    /// The peer asked for the end of `kexatd`, and the vault is closed.
    Stopped,
}

/// Serves one connection until its end. The caller has checked the peer already.
pub(crate) fn serve(stream: &UnixStream, jobs: &SyncSender<Job>) -> End {
    match requests(stream, jobs) {
        Ok(end) => end,
        Err(error) => {
            // The connection ends in every case, so a refusal that cannot be sent changes nothing.
            let _ = write_refusal(&mut limited(stream), &error);
            End::Closed
        }
    }
}

/// The socket with the time for one frame.
fn limited(stream: &UnixStream) -> TimedStream<'_> {
    TimedStream::new(stream, Deadline::after(FRAME_TIME))
}

/// Reads the hello and then each request, and answers it.
fn requests(stream: &UnixStream, jobs: &SyncSender<Job>) -> Result<End, FrameError> {
    let mut op_id = 1;
    let mut hello = TimedStream::new(stream, Deadline::after(HELLO_TIME));
    let request = read_request(&mut hello, op_id)?;
    if request != (Request::Hello { build: BUILD }) {
        return Err(FrameError::Outdated { op_id });
    }
    let (state, _) = ask(jobs, Task::State)?;
    let answer = Answer::Hello { build: BUILD };
    write_answer(&mut limited(stream), op_id, Kind::Hello, state, &answer)?;
    loop {
        op_id = op_id.checked_add(1).ok_or(FrameError::Invalid { op_id })?;
        let mut frame = TimedStream::next_frame(stream)?;
        let request = read_request(&mut frame, op_id)?;
        let (kind, task) = task(&mut frame, op_id, request)?;
        let (state, outcome) = ask(jobs, task)?;
        let sent = reply(stream, op_id, kind, state, &outcome);
        if kind == Kind::Stop {
            return Ok(End::Stopped);
        }
        sent?;
    }
}

/// Reads the password, if there is one, and checks what the decoder leaves open.
fn task(frame: &mut impl Read, op_id: u64, request: Request) -> Result<(Kind, Task), FrameError> {
    let invalid = FrameError::Invalid { op_id };
    let text = |bytes| Text::new(bytes).map_err(|_| invalid);
    Ok(match request {
        Request::Hello { .. } => return Err(invalid),
        Request::Setup => (Kind::Setup, Task::Setup),
        Request::Create {
            kind,
            name,
            username,
            website,
            value_length,
        } => {
            let value = password(frame, op_id, value_length)?;
            let name = text(name)?;
            let task = match (kind, value) {
                (RecordKind::Login, password) => Task::AddLogin {
                    name,
                    username: text(username)?,
                    website: text(website)?,
                    password,
                },
                (RecordKind::ApiKey, Some(value)) => Task::AddApiKey { name, value },
                (RecordKind::ApiKey, None) => return Err(invalid),
            };
            (Kind::Create, task)
        }
        Request::SetValue {
            id,
            expected,
            value_length,
        } => {
            let value = password(frame, op_id, value_length)?;
            let task = Task::SetValue {
                id,
                expected,
                value,
            };
            (Kind::SetValue, task)
        }
        Request::Edit {
            id,
            expected,
            name,
            username,
        } => {
            let task = Task::Edit {
                id,
                expected,
                name: name.map(text).transpose()?,
                username: username.map(text).transpose()?,
            };
            (Kind::Edit, task)
        }
        Request::Delete { id, expected } => (Kind::Delete, Task::Delete { id, expected }),
        Request::Restore {
            id,
            expected,
            number,
        } => {
            let task = Task::Restore {
                id,
                expected,
                number,
            };
            (Kind::Restore, task)
        }
        Request::Reveal { id, version } => (Kind::Reveal, Task::Reveal(id, version)),
        Request::List { after, deleted } => (Kind::List, Task::List { after, deleted }),
        Request::Stop => (Kind::Stop, Task::Stop),
        Request::Versions { id, after } => (Kind::Versions, Task::Versions(id, after)),
    })
}

/// Reads the password that is still on the stream, if there is one.
fn password(
    frame: &mut impl Read,
    op_id: u64,
    length: Option<u32>,
) -> Result<Option<SecretBuf>, FrameError> {
    let invalid = FrameError::Invalid { op_id };
    let Some(length) = length else {
        return Ok(None);
    };
    let length = usize::try_from(length).map_err(|_| invalid)?;
    let no_memory = FrameError::Stream(io::ErrorKind::OutOfMemory);
    let mut value = SecretBuf::new(length).map_err(|_| no_memory)?;
    frame.read_exact(value.expose_mut())?;
    if is_password(&BorrowedSecret::new(value.expose())) {
        Ok(Some(value))
    } else {
        Err(invalid)
    }
}

/// Hands a task to the thread of the vault and waits for its outcome. That thread is gone only when
/// `kexatd` is about to end.
fn ask(jobs: &SyncSender<Job>, task: Task) -> Result<(VaultState, Outcome), FrameError> {
    let gone = FrameError::Stream(io::ErrorKind::BrokenPipe);
    let (reply, outcome) = sync_channel(1);
    jobs.send(Job { task, reply }).map_err(|_| gone)?;
    outcome.recv().map_err(|_| gone)
}

/// Writes the outcome as the answer.
fn reply(
    stream: &UnixStream,
    op_id: u64,
    kind: Kind,
    state: VaultState,
    outcome: &Outcome,
) -> io::Result<()> {
    let answer = match outcome {
        Outcome::Done => Answer::Done,
        Outcome::Added(id) => Answer::Created {
            id: *id,
            version: VersionNumber::FIRST,
        },
        Outcome::Changed(version) => Answer::Changed { version: *version },
        Outcome::Value(value) => Answer::Value(BorrowedSecret::new(value.expose())),
        Outcome::Rows(rows, more) => Answer::Rows { rows, more: *more },
        Outcome::Versions(versions, more) => Answer::Versions {
            versions,
            more: *more,
        },
        Outcome::Refused(refusal) => Answer::Refused(*refusal),
    };
    write_answer(&mut limited(stream), op_id, kind, state, &answer)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::thread;
    use std::time::Duration;

    use kexat_ipc::{Call, Refusal, Reply, read_reply, write_call};
    use kexat_types::{ItemId, VersionNumber};

    use super::*;

    fn id() -> ItemId {
        ItemId::from_bytes([7; 16]).unwrap()
    }

    fn secret(bytes: &[u8]) -> SecretBuf {
        let mut value = SecretBuf::new(bytes.len()).unwrap();
        value.expose_mut().copy_from_slice(bytes);
        value
    }

    /// Runs `client` against a connection whose vault answers with `outcome`, and returns how the
    /// connection ended and how many tasks other than the state reached the vault.
    fn with(outcome: fn(Task) -> Outcome, client: impl FnOnce(&UnixStream)) -> (End, usize) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (jobs, inbox) = sync_channel::<Job>(1);
        let vault = thread::spawn(move || {
            let mut count = 0_usize;
            for Job { task, reply } in inbox {
                let outcome = if matches!(task, Task::State) {
                    Outcome::Done
                } else {
                    count = count.checked_add(1).unwrap();
                    outcome(task)
                };
                reply.send((VaultState::Unlocked, outcome)).unwrap();
            }
            count
        });
        let end = thread::scope(|scope| {
            let served = scope.spawn(move || {
                let end = serve(&theirs, &jobs);
                drop((theirs, jobs));
                end
            });
            client(&ours);
            drop(ours);
            served.join().unwrap()
        });
        (end, vault.join().unwrap())
    }

    fn hello(stream: &UnixStream) {
        write_call(&mut &*stream, 1, &Call::Hello { build: BUILD }).unwrap();
        let state = VaultState::Unlocked;
        let reply = read_reply(&mut &*stream, 1, Kind::Hello);
        assert_eq!(
            reply,
            Ok(Reply::Hello {
                build: BUILD,
                state
            })
        );
    }

    fn text(value: &str) -> Text {
        Text::new(value.as_bytes().to_vec()).unwrap()
    }

    /// Checks that the refusal frame comes and then the end of the stream.
    fn is_refused(stream: &UnixStream, op_id: u64, refusal: Refusal) {
        let reply = read_reply(&mut &*stream, op_id, Kind::List);
        assert_eq!(reply, Ok(Reply::Refused(refusal)));
        assert_eq!((&mut &*stream).read(&mut [0]).unwrap(), 0);
    }

    #[test]
    fn a_password_goes_to_the_vault_and_comes_back() {
        let vault = |task| match task {
            Task::AddLogin {
                name,
                username,
                website,
                password,
            } => {
                let texts = [name.as_str(), username.as_str(), website.as_str()];
                assert_eq!(texts, ["mail", "ana", "example.com"]);
                assert_eq!(password.unwrap().expose(), b"made-up");
                Outcome::Added(id())
            }
            Task::SetValue {
                id: login,
                expected,
                value,
            } => {
                assert_eq!((login, expected), (id(), VersionNumber::FIRST));
                assert_eq!(value.unwrap().expose(), b"new-made-up");
                Outcome::Changed(VersionNumber::new(2).unwrap())
            }
            Task::Reveal(..) => Outcome::Value(secret(b"made-up")),
            _ => panic!("another task"),
        };
        let ended = with(vault, |stream| {
            hello(stream);
            let (name, username) = (text("mail"), text("ana"));
            let call = Call::Create {
                kind: RecordKind::Login,
                name: &name,
                username: &username,
                website: &text("example.com"),
                value: Some(BorrowedSecret::new(b"made-up")),
            };
            write_call(&mut &*stream, 2, &call).unwrap();
            let reply = read_reply(&mut &*stream, 2, Kind::Create);
            let created = Reply::Created {
                id: id(),
                version: VersionNumber::FIRST,
            };
            assert_eq!(reply, Ok(created));
            let call = Call::Reveal {
                id: id(),
                version: None,
            };
            write_call(&mut &*stream, 3, &call).unwrap();
            let reply = read_reply(&mut &*stream, 3, Kind::Reveal);
            assert_eq!(reply, Ok(Reply::Value { length: 7 }));
            let mut value = [0; 7];
            (&mut &*stream).read_exact(&mut value).unwrap();
            assert_eq!(&value, b"made-up");
            let call = Call::SetValue {
                id: id(),
                expected: VersionNumber::FIRST,
                value: Some(BorrowedSecret::new(b"new-made-up")),
            };
            write_call(&mut &*stream, 4, &call).unwrap();
            let version = VersionNumber::new(2).unwrap();
            let reply = read_reply(&mut &*stream, 4, Kind::SetValue);
            assert_eq!(reply, Ok(Reply::Changed { version }));
        });
        assert_eq!(ended, (End::Closed, 3));
    }

    #[test]
    fn another_build_is_refused_before_anything_else() {
        let ended = with(
            |_| Outcome::Done,
            |stream| {
                write_call(&mut &*stream, 1, &Call::Hello { build: BUILD + 1 }).unwrap();
                is_refused(stream, 1, Refusal::ClientOutdated);
            },
        );
        assert_eq!(ended, (End::Closed, 0));
    }

    #[test]
    fn a_call_that_breaks_a_rule_does_not_reach_the_vault() {
        let bad_password = |stream: &UnixStream| {
            let (name, username) = (text("mail"), text(""));
            let value = BorrowedSecret::new(b"two\nlines");
            let call = Call::Create {
                kind: RecordKind::Login,
                name: &name,
                username: &username,
                website: &text(""),
                value: Some(value),
            };
            write_call(&mut &*stream, 2, &call).unwrap();
        };
        let bad_name = |stream: &UnixStream| {
            let mut frame = Vec::new();
            let (name, username) = (text("mail"), text(""));
            let value = BorrowedSecret::new(b"made-up");
            let call = Call::Create {
                kind: RecordKind::Login,
                name: &name,
                username: &username,
                website: &text(""),
                value: Some(value),
            };
            write_call(&mut frame, 2, &call).unwrap();
            let place = frame.windows(4).position(|part| part == b"mail").unwrap();
            frame[place] = 0x1B;
            (&mut &*stream).write_all(&frame).unwrap();
        };
        let no_hello = |stream: &UnixStream| {
            let call = Call::List {
                after: None,
                deleted: false,
            };
            write_call(&mut &*stream, 1, &call).unwrap()
        };
        let bad_new_password = |stream: &UnixStream| {
            let call = Call::SetValue {
                id: id(),
                expected: VersionNumber::FIRST,
                value: Some(BorrowedSecret::new(b"two\nlines")),
            };
            write_call(&mut &*stream, 2, &call).unwrap();
        };
        let bad_new_name = |stream: &UnixStream| {
            let mut frame = Vec::new();
            let call = Call::Edit {
                id: id(),
                expected: VersionNumber::FIRST,
                name: Some(&text("mail")),
                username: None,
            };
            write_call(&mut frame, 2, &call).unwrap();
            let place = frame.windows(4).position(|part| part == b"mail").unwrap();
            frame[place] = 0x1B;
            (&mut &*stream).write_all(&frame).unwrap();
        };
        type Client<'a> = &'a dyn Fn(&UnixStream);
        let cases: [(bool, u64, Client<'_>); 5] = [
            (true, 2, &bad_password),
            (true, 2, &bad_name),
            (true, 2, &bad_new_password),
            (true, 2, &bad_new_name),
            (false, 1, &no_hello),
        ];
        for (greets, op_id, bad) in cases {
            let ended = with(
                |_| Outcome::Done,
                |stream| {
                    if greets {
                        hello(stream);
                    }
                    bad(stream);
                    is_refused(stream, op_id, Refusal::InvalidRequest);
                },
            );
            assert_eq!(ended, (End::Closed, 0));
        }
    }

    #[test]
    fn a_peer_that_says_nothing_is_closed_after_the_time_of_the_hello() {
        let ended = with(
            |_| Outcome::Done,
            |stream| {
                stream
                    .set_read_timeout(Some(HELLO_TIME + Duration::from_secs(5)))
                    .unwrap();
                assert_eq!((&mut &*stream).read(&mut [0]).unwrap(), 0);
            },
        );
        assert_eq!(ended, (End::Closed, 0));
    }

    #[test]
    fn a_call_that_is_cut_off_does_not_reach_the_vault() {
        let ended = with(
            |_| Outcome::Done,
            |stream| {
                hello(stream);
                let mut frame = Vec::new();
                let (name, username) = (text("mail"), text(""));
                let value = BorrowedSecret::new(b"made-up");
                write_call(
                    &mut frame,
                    2,
                    &Call::Create {
                        kind: RecordKind::Login,
                        name: &name,
                        username: &username,
                        website: &text(""),
                        value: Some(value),
                    },
                )
                .unwrap();
                (&mut &*stream)
                    .write_all(&frame[..frame.len() - 1])
                    .unwrap();
            },
        );
        assert_eq!(ended, (End::Closed, 0));
    }

    #[test]
    fn the_end_is_answered_first() {
        let ended = with(
            |_| Outcome::Done,
            |stream| {
                hello(stream);
                write_call(&mut &*stream, 2, &Call::Stop).unwrap();
                assert_eq!(read_reply(&mut &*stream, 2, Kind::Stop), Ok(Reply::Done));
            },
        );
        assert_eq!(ended, (End::Stopped, 1));
    }
}
