//! The tests of the frame and the messages, from ADR 0060 sections 1 to 3 and its amendments for
//! 0.0.1. The frames are made by hand, so a mistake that a writer and a reader share shows too. Every
//! password here is made up.

use std::io::{self, Read, Write};

use kexat_types::{LONGEST_MASTER_PASSWORD, MasterPassword};

use crate::BUILD;
use crate::frame::Rule::{self, FieldLength, Kind, Length, OperationId, Tag, TrailingBytes, Value};
use crate::frame::{FrameError, write_refusal};
use crate::message::ReplyError::Frame;
use crate::message::*;

/// The length of a frame header and of the head of a field.
const HEADER: usize = 16;
const HEAD: usize = 6;

/// A peer that gives at most `step` bytes for each call, then ends the stream or fails.
struct Peer<'a>(&'a [u8], usize, Option<io::ErrorKind>);

impl Read for Peer<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let take = buffer.len().min(self.1);
        match self.2 {
            Some(failure) if self.0.is_empty() => Err(failure.into()),
            _ => self.0.read(&mut buffer[..take]),
        }
    }
}

/// The fourteen messages of the crate. A request has the operation id 2, since it follows the hello.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reader {
    Hello,
    HelloReply,
    Setup,
    SetupReply,
    Create,
    CreateReply,
    List,
    ListReply,
    Reveal,
    RevealReply,
    SetValue,
    SetValueReply,
    DeleteItem,
    DeleteItemReply,
}
use Reader::{
    Create, CreateReply, DeleteItem, DeleteItemReply, Hello, HelloReply, List, ListReply, Reveal,
    RevealReply, SetValue, SetValueReply, Setup, SetupReply,
};

const READERS: [Reader; 14] = [
    Hello,
    HelloReply,
    Setup,
    SetupReply,
    Create,
    CreateReply,
    List,
    ListReply,
    Reveal,
    RevealReply,
    SetValue,
    SetValueReply,
    DeleteItem,
    DeleteItemReply,
];
const REPLIES: [Reader; 7] = [
    HelloReply,
    SetupReply,
    CreateReply,
    ListReply,
    RevealReply,
    SetValueReply,
    DeleteItemReply,
];

/// The made-up login of these tests, and the id of its record.
const NAME: &[u8] = b"Made-up mail";
const USERNAME: &[u8] = b"somebody";
/// The secrets are statics, because a test compares their addresses, and a `const` has no fixed one.
static PASSWORD: &[u8] = b"made-up password";
/// The made-up master password, and another one as the second entry of setup, which shows that the two are
/// not compared here and that each lands in its own buffer.
static MASTER: &[u8] = b"made-up master password";
static AGAIN: &[u8] = b"another made-up entry";
const ID: [u8; 16] = *b"made-up item id.";

/// What a buffer for the password holds before the call.
const UNTOUCHED: u8 = 0xEE;

/// What a message says.
#[derive(Clone, Debug, PartialEq)]
enum Got {
    /// A hello.
    Nothing,
    State(VaultState),
    /// The two entries of the master password.
    Entries(Vec<u8>, Vec<u8>),
    Setup(Result<(), SetupError>, VaultState),
    /// The name, the username, the password and the master password.
    Login([Vec<u8>; 4]),
    Created(Answer, VaultState),
    /// The id after which the list goes on, and the master password.
    After(Option<[u8; 16]>, Vec<u8>),
    Listed(Result<ListPart, ListError>, VaultState),
    /// The request that names a login, the login, the new password, which only one of them has, and the
    /// master password.
    /// With both entries of a new password.
    Wanted(Reader, Target, Vec<Vec<u8>>, Vec<u8>),
    /// What was found, and the password.
    Found(Result<Revealed, ListError>, Vec<u8>, VaultState),
    Edited(Result<Edited, ListError>, VaultState),
}
type Outcome = Result<Got, ReplyError>;
type Answer = Result<[u8; 16], CreateError>;

impl Reader {
    /// The kind, the operation id and the cap, from the tables of section 2 and of the amendment.
    fn numbers(self) -> (u16, u64, usize) {
        match self {
            Hello => (0x0001, 1, 256),
            HelloReply => (0x8001, 1, 2048),
            Setup => (0x0060, 2, 512),
            SetupReply => (0x8060, 2, 4096),
            Create => (0x0013, 2, 256 * 1024),
            CreateReply => (0x8013, 2, 128 * 1024),
            List => (0x0061, 2, 4 * 1024),
            ListReply => (0x8061, 2, 128 * 1024),
            Reveal => (0x0018, 2, 4 * 1024),
            RevealReply => (0x8018, 2, 128 * 1024),
            SetValue => (0x0014, 2, 128 * 1024),
            SetValueReply => (0x8014, 2, 128 * 1024),
            DeleteItem => (0x0016, 2, 4 * 1024),
            DeleteItemReply => (0x8016, 2, 128 * 1024),
        }
    }

    fn read_from(self, peer: &mut Peer<'_>) -> Outcome {
        match self {
            Hello => read_hello(peer).map(|()| Got::Nothing).map_err(Frame),
            HelloReply => read_hello_reply(peer).map(Got::State),
            Setup | Create | List | Reveal | SetValue | DeleteItem => {
                let (outcome, [secret, again], master) = request(peer);
                let secret = |length| start(&secret, length);
                let again = |length| start(&again, length);
                let master = |length| start(&master, length);
                let outcome = outcome.map_err(Frame)?;
                if !matches!(outcome, Request::SetValue { .. }) {
                    assert_eq!(again(0), []);
                }
                Ok(match outcome {
                    Request::Setup {
                        master_password_length,
                        again_length,
                    } => Got::Entries(master(master_password_length), secret(again_length)),
                    Request::CreateSecret {
                        login,
                        master_password_length,
                    } => Got::Login([
                        login.name,
                        login.username,
                        secret(login.password_length),
                        master(master_password_length),
                    ]),
                    Request::List {
                        after,
                        master_password_length,
                    } => {
                        assert_eq!(secret(0), []);
                        Got::After(after, master(master_password_length))
                    }
                    Request::Reveal {
                        target,
                        master_password_length,
                    } => {
                        assert_eq!(secret(0), []);
                        Got::Wanted(Reveal, target, vec![], master(master_password_length))
                    }
                    Request::SetValue {
                        target,
                        password_length,
                        again_length,
                        master_password_length,
                    } => {
                        let entries = vec![secret(password_length), again(again_length)];
                        Got::Wanted(SetValue, target, entries, master(master_password_length))
                    }
                    Request::DeleteItem {
                        target,
                        master_password_length,
                    } => {
                        assert_eq!(secret(0), []);
                        Got::Wanted(DeleteItem, target, vec![], master(master_password_length))
                    }
                })
            }
            SetupReply => {
                read_setup_reply(peer, 2).map(|(result, state)| Got::Setup(result, state))
            }
            CreateReply => {
                read_create_secret_reply(peer, 2).map(|(answer, state)| Got::Created(answer, state))
            }
            ListReply => {
                read_list_reply(peer, 2, None).map(|(answer, state)| Got::Listed(answer, state))
            }
            RevealReply => {
                let mut password = [UNTOUCHED; LONGEST_PASSWORD];
                let (answer, state) = read_reveal_reply(peer, 2, &mut password)?;
                let length = match answer {
                    Ok(Revealed::One {
                        password_length, ..
                    }) => password_length,
                    _ => 0,
                };
                Ok(Got::Found(answer, start(&password, length), state))
            }
            SetValueReply | DeleteItemReply => read_edit_reply(peer, 2, self.edit())
                .map(|(answer, state)| Got::Edited(answer, state)),
        }
    }

    /// The call of a reply to a request to change or delete a login.
    fn edit(self) -> Edit {
        match self {
            SetValueReply => Edit::SetValue,
            _ => Edit::DeleteItem,
        }
    }

    /// [`EDITED`] for this reply. To delete a login has no answer on two entries.
    fn edited(self) -> [(EditExample, u32, &'static [u32]); 7] {
        EDITED.map(|(answer, code, beside)| {
            let never = code == 31 && self == DeleteItemReply;
            (answer, code, if never { &[] } else { beside })
        })
    }

    /// Reads the bytes with more behind them, and gives the number of bytes taken too.
    fn read(self, bytes: &[u8]) -> (Outcome, usize) {
        let input = [bytes, &[0xAA; 64]].concat();
        let mut peer = Peer(&input, usize::MAX, None);
        let outcome = self.read_from(&mut peer);
        (outcome, input.len().checked_sub(peer.0.len()).unwrap())
    }

    fn frame(self, fields: &[Vec<u8>]) -> Vec<u8> {
        let (kind, op_id, _) = self.numbers();
        frame(1, kind, op_id, &fields.concat())
    }

    /// The fields of a reply: the code, the eight of the fixed lines, then the build in a hello, the
    /// item id in the reply to a login that was saved, or the list of the one made-up login.
    fn reply(self, code: u32, [state, reason, detail]: [u32; 3], build: u32) -> Vec<Vec<u8>> {
        let tags = [1, 4, 5, 6, 7, 8, 9, 10, 11, 16];
        let sizes = [2, 1, 1, 2, 2, 4, 2, 1, 1, 4];
        let values = [code, 0, 0, state, reason, detail, 0, 0, 0, build];
        let field = |at: usize| number(tags[at], sizes[at], values[at]);
        let count = if self == HelloReply { 10 } else { 9 };
        let mut fields: Vec<_> = (0..count).map(field).collect();
        if (self, code) == (CreateReply, 0) {
            fields.push(self::field(0x10, &ID));
        }
        if (self, code) == (ListReply, 0) {
            fields.extend(listed(&part(1, false)));
        }
        if self == RevealReply {
            let own = FOUND.into_iter().find(|(_, own, _)| *own == code);
            let found = own.and_then(|(found, ..)| found().ok());
            fields.extend(found.iter().flat_map(shown));
        }
        if EDITS.contains(&self) && code == 6 {
            fields.push(self::field(0x11, USERNAME));
        }
        fields
    }

    /// Every code that the reply can have, with the numbers of the states that can be beside it.
    fn codes(self) -> Vec<(u32, &'static [u32])> {
        match self {
            HelloReply => vec![(0, &[1, 2, 3])],
            SetupReply => RESULTS.map(|(_, code, beside)| (code, beside)).to_vec(),
            CreateReply => ANSWERS.map(|(_, code, beside)| (code, beside)).to_vec(),
            ListReply => LISTS.map(|(_, code, beside)| (code, beside)).to_vec(),
            RevealReply => FOUND.map(|(_, code, beside)| (code, beside)).to_vec(),
            SetValueReply | DeleteItemReply => {
                let codes = self.edited().map(|(_, code, beside)| (code, beside));
                let given = codes.into_iter().filter(|(_, beside)| !beside.is_empty());
                given.collect()
            }
            Hello | Setup | Create | List | Reveal | SetValue | DeleteItem => Vec::new(),
        }
    }

    /// Lengths that the field at `place`, which has `size` bytes, cannot have.
    fn wrong_lengths(self, place: usize, size: usize) -> Vec<usize> {
        match (self, place) {
            (Create, 0) => vec![0, 257, 0x0100_0000, 0xFFFF_FFFF],
            (Create, 1) => vec![257, 0x0100_0000, 0xFFFF_FFFF],
            (Create | SetValue, 2) | (SetValue, 3) => vec![0, 1025, 0x0100_0000, 0xFFFF_FFFF],
            (Reveal | SetValue | DeleteItem, 0) => vec![0, 257, 0x0100_0000, 0xFFFF_FFFF],
            (Reveal | SetValue | DeleteItem, 1) | (RevealReply, 9) => {
                vec![257, 0x0100_0000, 0xFFFF_FFFF]
            }
            (RevealReply, 10) => vec![0, 1025, 0x0100_0000, 0xFFFF_FFFF],
            (Create | Setup | Reveal | SetValue | DeleteItem, _) => {
                vec![0, 14, 129, 0x0100_0000, 0xFFFF_FFFF]
            }
            _ => {
                let near = (0..=size.saturating_add(8)).filter(|length| *length != size);
                near.chain([0xFFFF_FFFF]).collect()
            }
        }
    }

    /// The fields of one valid message.
    fn fields(self) -> Vec<Vec<u8>> {
        match self {
            Hello => hello(BUILD, 1),
            Setup => vec![field(0x20, MASTER), field(0x21, AGAIN)],
            HelloReply => self.reply(0, [2, 4, 12], BUILD),
            SetupReply => self.reply(3, [2, 4, 12], BUILD),
            Create => login(NAME, USERNAME, PASSWORD),
            SetValue => wanted(&target(NAME, Some(USERNAME)), &[PASSWORD, AGAIN], MASTER),
            CreateReply | ListReply | RevealReply | SetValueReply | DeleteItemReply => {
                self.reply(0, [3, 0, 0], BUILD)
            }
            List => vec![field(0x10, &ID), field(0x20, MASTER)],
            Reveal | DeleteItem => vec![
                field(0x10, NAME),
                field(0x11, USERNAME),
                field(0x20, MASTER),
            ],
        }
    }

    /// Expects a refusal for this rule, with no byte taken after the first `most`.
    #[track_caller]
    fn refuses(self, bytes: &[u8], rule: Rule, most: usize) {
        let op_id = u64::from_be_bytes(bytes[8..16].try_into().unwrap());
        self.fails(bytes, FrameError::Invalid { op_id, rule }, most);
    }

    #[track_caller]
    fn fails(self, bytes: &[u8], error: FrameError, most: usize) {
        let (outcome, taken) = self.read(bytes);
        let expected = match error {
            FrameError::Outdated { .. } if REPLIES.contains(&self) => ReplyError::Outdated,
            error => Frame(error),
        };
        assert_eq!(outcome, Err(expected), "{bytes:02x?}");
        assert!(taken <= most, "{taken} bytes, not {most}: {bytes:02x?}");
    }
}

fn header(length: u32, proto: u16, kind: u16, op_id: u64) -> Vec<u8> {
    let numbers = [proto.to_be_bytes(), kind.to_be_bytes()].concat();
    [&length.to_be_bytes()[..], &numbers, &op_id.to_be_bytes()].concat()
}

fn frame(proto: u16, kind: u16, op_id: u64, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).unwrap();
    [&header(length, proto, kind, op_id), payload].concat()
}

fn field(tag: u16, value: &[u8]) -> Vec<u8> {
    let length = u32::try_from(value.len()).unwrap();
    [&tag.to_be_bytes()[..], &length.to_be_bytes(), value].concat()
}

/// A field with a number of `size` bytes.
fn number(tag: u16, size: usize, value: u32) -> Vec<u8> {
    field(tag, value.to_be_bytes().rchunks(size).next().unwrap())
}

fn hello(build: u32, client_kind: u32) -> Vec<Vec<u8>> {
    vec![number(0x10, 4, build), number(0x11, 2, client_kind)]
}

fn login(name: &[u8], username: &[u8], password: &[u8]) -> Vec<Vec<u8>> {
    vec![
        field(0x10, name),
        field(0x11, username),
        field(0x15, password),
        field(0x20, MASTER),
    ]
}

/// The login that a request names.
fn target(name: &[u8], username: Option<&[u8]>) -> Target {
    Target {
        name: name.to_vec(),
        username: username.map(<[u8]>::to_vec),
    }
}

/// The fields of a request that names a login, with the two entries of a new password or none.
fn wanted(target: &Target, passwords: &[&[u8]], typed: &[u8]) -> Vec<Vec<u8>> {
    let username = target.username.iter().map(|text| field(0x11, text));
    let passwords = passwords.iter().zip([0x15, 0x16]);
    let passwords = passwords.map(|(entry, tag)| field(tag, entry));
    let name = [field(0x10, &target.name)].into_iter();
    let fields = name.chain(username).chain(passwords);
    fields.chain([field(0x20, typed)]).collect()
}

/// Reads a request with the operation id 2. Gives the three buffers too: that for the password of a login or
/// the second entry of setup, that for the second entry of a new password, and that for the master password.
fn request(
    peer: &mut impl Read,
) -> (
    Result<Request, FrameError>,
    [[u8; LONGEST_PASSWORD]; 2],
    [u8; LONGEST_MASTER_PASSWORD],
) {
    let mut secret = [UNTOUCHED; LONGEST_PASSWORD];
    let mut again = [UNTOUCHED; LONGEST_PASSWORD];
    let mut master = [UNTOUCHED; LONGEST_MASTER_PASSWORD];
    let outcome = read_request(peer, 2, &mut secret, &mut again, &mut master);
    (outcome, [secret, again], master)
}

/// The secret of `length` bytes at the start of `buffer`. Nothing may have been written behind it.
#[track_caller]
fn start(buffer: &[u8], length: usize) -> Vec<u8> {
    let (secret, rest) = buffer.split_at(length);
    assert!(rest.iter().all(|byte| *byte == UNTOUCHED));
    secret.to_vec()
}

fn master(bytes: &[u8]) -> MasterPassword<'_> {
    MasterPassword::new(bytes).unwrap()
}

/// Writes the request to save a login, with the made-up master password.
fn create(to: &mut impl Write, name: &str, username: &str, password: &[u8]) -> io::Result<()> {
    write_create_secret(to, 2, name, username, password, &master(MASTER))
}

/// A part of the list with `count` logins: made-up ids that rise from the one of these tests.
fn part(count: u128, more: bool) -> ListPart {
    let login = |at: u128| ListedLogin {
        id: u128::from_be_bytes(ID)
            .checked_add(at)
            .unwrap()
            .to_be_bytes(),
        name: str::from_utf8(NAME).unwrap().to_owned(),
        username: str::from_utf8(USERNAME).unwrap().to_owned(),
    };
    let logins = (0..count).map(login).collect();
    ListPart { logins, more }
}

/// The own fields of a part of the list: all ids, all names, all usernames, then whether it goes on.
fn listed(part: &ListPart) -> Vec<Vec<u8>> {
    let logins = part.logins.iter();
    let ids = logins.clone().map(|login| field(0x10, &login.id));
    let names = logins
        .clone()
        .map(|login| field(0x11, login.name.as_bytes()));
    let usernames = logins.map(|login| field(0x12, login.username.as_bytes()));
    let more = [field(0x13, &[u8::from(part.more)])];
    ids.chain(names).chain(usernames).chain(more).collect()
}

/// The own fields of the reply to the request to show a login, with the made-up password.
fn shown(found: &Revealed) -> Vec<Vec<u8>> {
    let username = |text: &String| field(0x11, text.as_bytes());
    match found {
        Revealed::None => vec![],
        Revealed::One { username: text, .. } => vec![username(text), field(0x15, PASSWORD)],
        Revealed::Several(usernames) => usernames.iter().map(username).collect(),
    }
}

/// One login with the made-up username and password.
fn one() -> Revealed {
    Revealed::One {
        username: str::from_utf8(USERNAME).unwrap().to_owned(),
        password_length: PASSWORD.len(),
    }
}

/// Several logins, whose usernames are made up.
fn several(count: usize) -> Revealed {
    Revealed::Several((0..count).map(|at| format!("somebody {at}")).collect())
}

/// Writes the reply to the request to show a login, with the made-up password.
fn write_found(
    to: &mut impl Write,
    state: VaultState,
    answer: Result<&Revealed, ListError>,
) -> io::Result<()> {
    write_reveal_reply(to, 2, state, answer, PASSWORD)
}

fn refusal(proto: u16, op_id: u64, code: u32) -> Vec<u8> {
    frame(proto, 0x8000, op_id, &number(0x01, 2, code))
}

fn hex(text: &str) -> Vec<u8> {
    let digits: Vec<u8> = text.bytes().filter(u8::is_ascii_hexdigit).collect();
    let byte = |pair: &[u8]| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16);
    digits.chunks(2).map(byte).map(Result::unwrap).collect()
}

fn written(write: impl FnOnce(&mut Vec<u8>) -> io::Result<()>) -> Vec<u8> {
    let mut bytes = Vec::new();
    write(&mut bytes).unwrap();
    bytes
}

/// Every state of 0.0.1 with its number, its reason and its detail, from point 4 of the amendment.
fn states() -> Vec<(VaultState, [u32; 3])> {
    let mut states = vec![(VaultState::Uninitialized, [1, 0, 0])];
    states.push((VaultState::Locked, [3, 0, 0]));
    let missing = (0..=12).map(|detail| (4, detail));
    for (reason, detail) in missing.chain([5, 10, 11, 12, 13].map(|reason| (reason, 0))) {
        let fault = Fault::new(reason, detail).unwrap();
        states.push((VaultState::Degraded(fault), [2, reason.into(), detail]));
    }
    states
}

/// Every result of a setup with its code, from the table of code numbers in section 2, and the
/// numbers of the states that can be beside it.
const RESULTS: [(Result<(), SetupError>, u32, &[u32]); 5] = [
    (Ok(()), 0, &[3]),
    (Err(SetupError::VaultExists), 2, &[3]),
    (Err(SetupError::VaultLocked), 3, &[2]),
    (Err(SetupError::StorageError), 17, &[1, 2]),
    (Err(SetupError::EntriesDiffer), 31, &[1]),
];

/// The same for a login that is to be saved, from the amendments on that call.
const ANSWERS: [(Answer, u32, &[u32]); 6] = [
    (Ok(ID), 0, &[3]),
    (Err(CreateError::InvalidRequest), 2, &[3]),
    (Err(CreateError::VaultLocked), 3, &[1, 2]),
    (Err(CreateError::StorageError), 17, &[1, 2, 3]),
    (Err(CreateError::LoginExists), 29, &[3]),
    (Err(CreateError::KeyNotOpened), 30, &[3]),
];

/// The same for a part of the list, which is that of [`part`] with one login.
const LISTS: [(Result<(), ListError>, u32, &[u32]); 4] = [
    (Ok(()), 0, &[3]),
    (Err(ListError::VaultLocked), 3, &[1, 2]),
    (Err(ListError::StorageError), 17, &[1, 2, 3]),
    (Err(ListError::KeyNotOpened), 30, &[3]),
];

/// The same for a login that is to be shown, with one example of each answer, from the amendment on that call.
type Example = fn() -> Result<Revealed, ListError>;
const FOUND: [(Example, u32, &[u32]); 6] = [
    (|| Ok(one()), 0, &[3]),
    (|| Err(ListError::VaultLocked), 3, &[1, 2]),
    (|| Ok(Revealed::None), 4, &[3]),
    (|| Ok(several(2)), 6, &[3]),
    (|| Err(ListError::StorageError), 17, &[1, 2, 3]),
    (|| Err(ListError::KeyNotOpened), 30, &[3]),
];

/// The replies to the requests to change or delete a login.
const EDITS: [Reader; 2] = [SetValueReply, DeleteItemReply];

/// The same for both of them, with one example of each answer, from the amendment on these calls.
type EditExample = fn() -> Result<Edited, ListError>;
const EDITED: [(EditExample, u32, &[u32]); 7] = [
    (|| Ok(Edited::Done), 0, &[3]),
    (|| Err(ListError::VaultLocked), 3, &[1, 2]),
    (|| Ok(Edited::NoLogin), 4, &[3]),
    (
        || Ok(Edited::NotInFull(vec!["somebody".to_owned()])),
        6,
        &[3],
    ),
    (|| Err(ListError::StorageError), 17, &[1, 2, 3]),
    (|| Err(ListError::KeyNotOpened), 30, &[3]),
    (|| Ok(Edited::EntriesDiffer), 31, &[3]),
];

const REFUSALS: [(ReplyError, u32); 2] = [(ReplyError::Outdated, 1), (ReplyError::Refused, 2)];

/// Every frame of protocol version 1 that a reader accepts, with what it means. Of the frames with a
/// login or an item id it is one example for each code and state.
fn valid(reader: Reader) -> Vec<(Vec<u8>, Outcome)> {
    if !REPLIES.contains(&reader) {
        let got = match reader {
            Setup => Got::Entries(MASTER.to_vec(), AGAIN.to_vec()),
            Create => Got::Login([NAME, USERNAME, PASSWORD, MASTER].map(<[u8]>::to_vec)),
            List => Got::After(Some(ID), MASTER.to_vec()),
            Reveal | SetValue | DeleteItem => {
                let passwords = if reader == SetValue {
                    &[PASSWORD, AGAIN][..]
                } else {
                    &[]
                };
                let passwords = passwords.iter().map(|entry| entry.to_vec()).collect();
                let target = target(NAME, Some(USERNAME));
                Got::Wanted(reader, target, passwords, MASTER.to_vec())
            }
            _ => Got::Nothing,
        };
        return vec![(reader.frame(&reader.fields()), Ok(got))];
    }
    let refused = |(error, code)| (refusal(1, reader.numbers().1, code), Err(error));
    let mut frames = REFUSALS.map(refused).to_vec();
    for (state, numbers) in states() {
        let mut add = |code, beside: &[u32], got| {
            if beside.contains(&numbers[0]) {
                let frame = reader.frame(&reader.reply(code, numbers, BUILD));
                frames.push((frame, Ok(got)));
            }
        };
        match reader {
            HelloReply => add(0, &[1, 2, 3], Got::State(state)),
            SetupReply => {
                for (result, code, beside) in RESULTS {
                    add(code, beside, Got::Setup(result, state));
                }
            }
            ListReply => {
                for (outcome, code, beside) in LISTS {
                    let answer = outcome.map(|()| part(1, false));
                    add(code, beside, Got::Listed(answer, state));
                }
            }
            RevealReply => {
                for (answer, code, beside) in FOUND {
                    let password = if code == 0 { PASSWORD } else { &[] };
                    add(code, beside, Got::Found(answer(), password.to_vec(), state));
                }
            }
            SetValueReply | DeleteItemReply => {
                for (answer, code, beside) in reader.edited() {
                    add(code, beside, Got::Edited(answer(), state));
                }
            }
            _ => {
                for (answer, code, beside) in ANSWERS {
                    add(code, beside, Got::Created(answer, state));
                }
            }
        }
    }
    frames
}

#[test]
fn one_example_of_each_message_has_the_bytes_of_the_record() {
    let is = |bytes: Vec<u8>, expected: &str| assert_eq!(bytes, hex(expected), "{expected}");
    let expected = "00000012 0001 0001 0000000000000001 0010 00000004 00000001 0011 00000002 0001";
    is(written(write_hello), expected);
    let state = VaultState::Degraded(Fault::new(4, 12).unwrap());
    let expected = "00000050 0001 8001 0000000000000001 0001 00000002 0000 0004 00000001 00
        0005 00000001 00 0006 00000002 0002 0007 00000002 0004 0008 00000004 0000000c
        0009 00000002 0000 000a 00000001 00 000b 00000001 00 0010 00000004 00000001";
    is(written(|to| write_hello_reply(to, state)), expected);
    let expected = "00000038 0001 0060 0000000000000002
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264
        0021 00000015 616e6f74686572206d6164652d757020656e747279";
    let setup = |to: &mut Vec<u8>| write_setup(to, 2, &master(MASTER), &master(AGAIN));
    is(written(setup), expected);
    let expected = "00000053 0001 0013 0000000000000002 0010 0000000c 4d6164652d7570206d61696c
        0011 00000008 736f6d65626f6479 0015 00000010 6d6164652d75702070617373776f7264
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264";
    let login = |to: &mut Vec<u8>| create(to, "Made-up mail", "somebody", PASSWORD);
    is(written(login), expected);
    let expected = "0000005c 0001 8013 0000000000000002 0001 00000002 0000 0004 00000001 00
        0005 00000001 00 0006 00000002 0003 0007 00000002 0000 0008 00000004 00000000
        0009 00000002 0000 000a 00000001 00 000b 00000001 00
        0010 00000010 6d6164652d7570206974656d2069642e";
    let saved = |to: &mut Vec<u8>| write_create_secret_reply(to, 2, VaultState::Locked, Ok(ID));
    is(written(saved), expected);
    let list = |after| written(|to| write_list(to, 2, after, &master(MASTER)));
    let expected = "0000001d 0001 0061 0000000000000002
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264";
    is(list(None), expected);
    let expected = "00000033 0001 0061 0000000000000002
        0010 00000010 6d6164652d7570206974656d2069642e
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264";
    is(list(Some(ID)), expected);
    let expected = "00000083 0001 8061 0000000000000002 0001 00000002 0000 0004 00000001 00
        0005 00000001 00 0006 00000002 0003 0007 00000002 0000 0008 00000004 00000000
        0009 00000002 0000 000a 00000001 00 000b 00000001 00
        0010 00000010 6d6164652d7570206974656d2069642e 0011 0000000c 4d6164652d7570206d61696c
        0012 00000008 736f6d65626f6479 0013 00000001 01";
    let list = |to: &mut Vec<u8>| write_list_reply(to, 2, VaultState::Locked, Ok(&part(1, true)));
    is(written(list), expected);
    let reveal =
        |username| written(|to| write_reveal(to, 2, "Made-up mail", username, &master(MASTER)));
    let expected = "0000002f 0001 0018 0000000000000002 0010 0000000c 4d6164652d7570206d61696c
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264";
    is(reveal(None), expected);
    let expected = "0000003d 0001 0018 0000000000000002 0010 0000000c 4d6164652d7570206d61696c
        0011 00000008 736f6d65626f6479
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264";
    is(reveal(Some("somebody")), expected);
    let common = "0004 00000001 00
        0005 00000001 00 0006 00000002 0003 0007 00000002 0000 0008 00000004 00000000
        0009 00000002 0000 000a 00000001 00 000b 00000001 00";
    let found = |answer| written(|to| write_found(to, VaultState::Locked, Ok(&answer)));
    let expected = format!(
        "0000006a 0001 8018 0000000000000002 0001 00000002 0000 {common}
        0011 00000008 736f6d65626f6479 0015 00000010 6d6164652d75702070617373776f7264"
    );
    is(found(one()), &expected);
    let expected = format!(
        "00000066 0001 8018 0000000000000002 0001 00000002 0006 {common}
        0011 0000000a 736f6d65626f64792030 0011 0000000a 736f6d65626f64792031"
    );
    is(found(several(2)), &expected);
    let typed = || master(MASTER);
    let entries = [PASSWORD, AGAIN];
    let set = |username| {
        written(|to| write_set_value(to, 2, "Made-up mail", username, entries, &typed()))
    };
    let expected = "0000006e 0001 0014 0000000000000002 0010 0000000c 4d6164652d7570206d61696c
        0011 00000008 736f6d65626f6479 0015 00000010 6d6164652d75702070617373776f7264
        0016 00000015 616e6f74686572206d6164652d757020656e747279
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264";
    is(set(Some("somebody")), expected);
    let expected = "00000060 0001 0014 0000000000000002 0010 0000000c 4d6164652d7570206d61696c
        0015 00000010 6d6164652d75702070617373776f7264
        0016 00000015 616e6f74686572206d6164652d757020656e747279
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264";
    is(set(None), expected);
    let delete =
        |username| written(|to| write_delete_item(to, 2, "Made-up mail", username, &typed()));
    let expected = "0000003d 0001 0016 0000000000000002 0010 0000000c 4d6164652d7570206d61696c
        0011 00000008 736f6d65626f6479
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264";
    is(delete(Some("somebody")), expected);
    let expected = "0000002f 0001 0016 0000000000000002 0010 0000000c 4d6164652d7570206d61696c
        0020 00000017 6d6164652d7570206d61737465722070617373776f7264";
    is(delete(None), expected);
    for (edit, kind) in [(Edit::SetValue, "8014"), (Edit::DeleteItem, "8016")] {
        let edited =
            |answer| written(|to| write_edit_reply(to, 2, edit, VaultState::Locked, Ok(&answer)));
        let expected = format!("00000046 0001 {kind} 0000000000000002 0001 00000002 0000 {common}");
        is(edited(Edited::Done), &expected);
        let expected = format!(
            "00000054 0001 {kind} 0000000000000002 0001 00000002 0006 {common}
            0011 00000008 736f6d65626f6479"
        );
        is(
            edited(Edited::NotInFull(vec!["somebody".to_owned()])),
            &expected,
        );
    }
    let refused = |error| written(|to| write_refusal(to, &error));
    let expected = "00000008 0001 8000 0000000000000001 0001 00000002 0001";
    is(refused(FrameError::Outdated { op_id: 1 }), expected);
    let (op_id, rule) = (0x0102_0304_0506_0708, Kind);
    let expected = "00000008 0001 8000 0102030405060708 0001 00000002 0002";
    is(refused(FrameError::Invalid { op_id, rule }), expected);
    // A stream that ended or failed gets no frame, only a close.
    is(refused(FrameError::Stream(io::ErrorKind::TimedOut)), "");
    for (state, numbers) in states() {
        let expected = HelloReply.frame(&HelloReply.reply(0, numbers, BUILD));
        assert_eq!(written(|to| write_hello_reply(to, state)), expected);
        let check = |reader: Reader, code, beside: &[u32], outcome: io::Result<()>, bytes| {
            if beside.contains(&numbers[0]) {
                let expected = reader.frame(&reader.reply(code, numbers, BUILD));
                assert_eq!((outcome.unwrap(), bytes), ((), expected));
            } else {
                // The writer refuses what the reader would refuse, and writes nothing.
                assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::InvalidInput);
                assert_eq!(bytes, []);
            }
        };
        for (result, code, beside) in RESULTS {
            let mut bytes = Vec::new();
            let outcome = write_setup_reply(&mut bytes, 2, state, result);
            check(SetupReply, code, beside, outcome, bytes);
        }
        for (answer, code, beside) in ANSWERS {
            let mut bytes = Vec::new();
            let outcome = write_create_secret_reply(&mut bytes, 2, state, answer);
            check(CreateReply, code, beside, outcome, bytes);
        }
        for (result, code, beside) in LISTS {
            let (part, mut bytes) = (part(1, false), Vec::new());
            let outcome = write_list_reply(&mut bytes, 2, state, result.map(|()| &part));
            check(ListReply, code, beside, outcome, bytes);
        }
        for (answer, code, beside) in FOUND {
            let mut bytes = Vec::new();
            let outcome = write_found(&mut bytes, state, answer().as_ref().map_err(|error| *error));
            check(RevealReply, code, beside, outcome, bytes);
        }
        for reader in EDITS {
            for (answer, code, beside) in reader.edited() {
                let (answer, mut bytes) = (answer(), Vec::new());
                let answer = answer.as_ref().map_err(|error| *error);
                let outcome = write_edit_reply(&mut bytes, 2, reader.edit(), state, answer);
                check(reader, code, beside, outcome, bytes);
            }
        }
    }
}

#[test]
fn the_example_of_the_record_is_refused_for_its_label_then_for_its_build() {
    let example = hex("0000001c 0001 0001 0000000000000001
        0010 00000004 0000002a 0011 00000002 0001 0012 00000004 64656d6f");
    Hello.refuses(&example, TrailingBytes, example.len());
    for build in [0, BUILD + 1, 42, u32::MAX] {
        let error = FrameError::Outdated { op_id: 1 };
        Hello.fails(&Hello.frame(&hello(build, 1)), error, HEADER + 18);
        // The fields are checked before the build.
        Hello.refuses(&Hello.frame(&hello(build, 2)), Value, HEADER + 18);
        let reply = |state| HelloReply.frame(&HelloReply.reply(0, state, build));
        let (outcome, _) = HelloReply.read(&reply([3, 0, 0]));
        assert_eq!(outcome, Err(ReplyError::Outdated));
        HelloReply.refuses(&reply([3, 4, 0]), Value, HEADER + 80);
    }
    for kind in [0, 2, 3, 4, 5, 6, 0x0100, 0xFFFF] {
        Hello.refuses(&Hello.frame(&hello(BUILD, kind)), Value, HEADER + 18);
    }
}

#[test]
fn the_header_is_checked_in_the_order_of_the_record() {
    for reader in READERS {
        let (own, op_id, cap) = reader.numbers();
        let at_cap = u32::try_from(cap).unwrap();
        // A header also breaks each later rule, so the error shows the order.
        for proto in [0, 2, 0x0100, u16::MAX] {
            let error = FrameError::Outdated { op_id: 9 };
            reader.fails(&header(at_cap + 1, proto, 0x7777, 9), error, HEADER);
        }
        // The side that serves requests accepts each request after the hello.
        let accepted: &[u16] = match reader {
            Setup | Create | List | Reveal | SetValue | DeleteItem => {
                &[0x0013, 0x0014, 0x0016, 0x0018, 0x0060, 0x0061]
            }
            _ => &[own, 0x8000],
        };
        let refused = |kind: &u16| !accepted.contains(kind);
        for kind in (0..=u16::MAX).filter(refused) {
            reader.refuses(&header(at_cap + 1, 1, kind, 9), Kind, HEADER);
        }
        for length in [at_cap + 1, 0x0100_0000, u32::MAX] {
            reader.refuses(&header(length, 1, own, 9), Length, HEADER);
        }
        for wrong in [0, op_id - 1, op_id + 1, op_id << 32, u64::MAX] {
            reader.refuses(&header(at_cap, 1, own, wrong), OperationId, HEADER);
        }
        // At the cap the length is accepted, and what follows the last field is the error.
        let mut payload = reader.fields().concat();
        payload.resize(cap, 0);
        let bytes = frame(1, own, op_id, &payload);
        reader.refuses(&bytes, TrailingBytes, bytes.len());
    }
    // The side that serves requests accepts no refusal frame, and no other version of one.
    for reader in [Hello, Setup] {
        reader.refuses(&refusal(1, 1, 1), Kind, HEADER);
        reader.fails(&refusal(2, 1, 1), FrameError::Outdated { op_id: 1 }, HEADER);
    }
}

#[test]
fn a_refusal_frame_is_read_with_any_version_and_only_with_its_one_length() {
    for reader in REPLIES {
        let op_id = reader.numbers().1;
        for proto in [0, 1, 2, u16::MAX] {
            for (error, code) in REFUSALS {
                let read = reader.read(&refusal(proto, op_id, code));
                assert_eq!(read, (Err(error), HEADER + 8));
            }
            for number in [0, 3, 22, 0x0100, 0xFFFF] {
                reader.refuses(&refusal(proto, op_id, number), Value, HEADER + 8);
            }
            for length in [0, 1, 7, 9, 2048, u32::MAX] {
                reader.refuses(&header(length, proto, 0x8000, 9), Length, HEADER);
            }
            reader.refuses(&refusal(proto, op_id + 1, 1), OperationId, HEADER);
        }
        let field_length = [0, 1, 3, 0xFF].map(|length| (1, length, FieldLength));
        for (tag, length, rule) in field_length.into_iter().chain([(2, 2, Tag)]) {
            let bytes = frame(1, 0x8000, op_id, &[0, tag, 0, 0, 0, length, 0, 1]);
            reader.refuses(&bytes, rule, HEADER + HEAD);
        }
    }
}

#[test]
fn each_field_is_checked_before_its_value_is_read() {
    for reader in [
        Hello,
        HelloReply,
        Setup,
        SetupReply,
        Create,
        CreateReply,
        Reveal,
        RevealReply,
    ] {
        let fields = reader.fields();
        for (place, own) in fields.iter().enumerate() {
            let (before, after) = (&fields[..place], &fields[place + 1..]);
            let start = HEADER + before.concat().len();
            let with = |new: &[Vec<u8>]| reader.frame(&[before, new, after].concat());
            let size = own.len() - HEAD;
            // The username of the request to show a login is the one field here that can be left out.
            if (reader, place) != (Reveal, 1) {
                reader.refuses(&with(&[]), Tag, start + HEAD);
            }
            // A tag that no table has, and those of other replies: a detail, a wait, peer fields.
            for other in [0u16, 2, 3, 0x12, 0x13, 0x14, 0x7FFF] {
                let new = [&other.to_be_bytes()[..], &own[2..]].concat();
                reader.refuses(&with(&[new]), Tag, start + HEAD);
            }
            let end = start + 2 * own.len();
            let twice = if after.is_empty() { TrailingBytes } else { Tag };
            reader.refuses(&with(&[own.clone(), own.clone()]), twice, end);
            for length in reader.wrong_lengths(place, size) {
                let claimed = u32::try_from(length).unwrap().to_be_bytes();
                let new = [&own[..2], &claimed, &vec![0; length.min(8)]].concat();
                reader.refuses(&with(&[new]), FieldLength, start + HEAD);
            }
            // The header says that the payload ends before the field, in its head or in its value.
            for kept in 0..own.len() {
                let bytes = reader.frame(&[before, &[own[..kept].to_vec()]].concat());
                let rule = if kept < HEAD { Tag } else { FieldLength };
                reader.refuses(&bytes, rule, start + kept.min(HEAD));
            }
        }
        for extra in [vec![0], field(0x12, &[0; 4]), field(0x13, b"/made/up")] {
            let bytes = reader.frame(&[&fields[..], &[extra]].concat());
            reader.refuses(&bytes, TrailingBytes, bytes.len());
        }
    }
}

#[test]
fn only_the_codes_states_reasons_and_details_of_this_release_are_read() {
    let known: Vec<_> = states().iter().map(|(_, own)| *own).collect();
    for (reason, detail) in (0..=14).flat_map(|reason| (0..=13).map(move |at| (reason, at))) {
        let fault = Fault::new(reason, detail);
        let numbers = [2, reason.into(), detail];
        assert_eq!(fault.is_some(), known.contains(&numbers), "{numbers:?}");
    }
    for reader in REPLIES {
        let valid = valid(reader);
        let whole = |fields: &[Vec<u8>]| fields.concat().len();
        let check = |fields: &[Vec<u8>], most: usize| {
            let bytes = reader.frame(fields);
            if !valid.iter().any(|(frame, _)| *frame == bytes) {
                reader.refuses(&bytes, Value, HEADER + most);
            }
        };
        for code in (0..=40).chain([0x0100, 0x0300, 0xFFFF]) {
            // A code of the call that cannot be beside this state is refused after the last field.
            let known = reader.codes().iter().any(|(own, _)| *own == code);
            let fields = reader.reply(code, [3, 0, 0], BUILD);
            check(&fields, if known { whole(&fields) } else { 8 });
        }
        for state in (0..=7).chain([0x0100, 0xFFFF]) {
            for reason in (0..=14).chain([0x0400, 0xFFFF]) {
                for detail in (0..=13).chain([0x0100, 0x0001_0000, u32::MAX]) {
                    let fields = reader.reply(0, [state, reason, detail], BUILD);
                    check(&fields, whole(&fields));
                }
            }
        }
        // The five lines beside the state, its reason and its detail are 0 in this release.
        for (place, value) in [(1, 1), (2, 1), (6, 1), (6, 5), (7, 1), (8, 1), (8, 2)] {
            let mut fields = reader.reply(0, [3, 0, 0], BUILD);
            *fields[place].last_mut().unwrap() = value;
            check(&fields, fields[..=place].concat().len());
        }
        // A rule between two fields is checked after the last field and before the bytes left over.
        let mut fields = reader.reply(0, [1, 5, 0], BUILD);
        check(&[&fields[..], &[vec![0]]].concat(), whole(&fields));
        let end = whole(&fields[..fields.len() - 1]) + HEAD;
        fields.last_mut().unwrap()[2] = 0xFF;
        reader.refuses(&reader.frame(&fields), FieldLength, HEADER + end);
    }
}

#[test]
fn a_reply_is_refused_when_its_code_and_its_state_contradict_each_other() {
    for reader in &REPLIES[1..] {
        for (code, beside) in reader.codes() {
            for (_, numbers) in states() {
                let mut fields = reader.reply(code, numbers, BUILD);
                if beside.contains(&numbers[0]) {
                    assert!(reader.read(&reader.frame(&fields)).0.is_ok());
                    continue;
                }
                let end = HEADER + fields.concat().len();
                reader.refuses(&reader.frame(&fields), Value, end);
                // Like every rule between two fields: before the bytes left over, after the last field.
                let longer = [&fields[..], &[vec![0]]].concat();
                reader.refuses(&reader.frame(&longer), Value, end);
                fields[8][1] = 0xFF;
                reader.refuses(&reader.frame(&fields), Tag, HEADER + 69);
            }
        }
    }
}

#[test]
fn an_item_id_comes_with_a_saved_login_and_with_no_other_answer() {
    for (_, code, beside) in ANSWERS {
        let numbers = [beside[0], if beside[0] == 2 { 12 } else { 0 }, 0];
        let mut fields = CreateReply.reply(code, numbers, BUILD);
        let rule = if code == 0 {
            fields.pop();
            Tag
        } else {
            fields.push(field(0x10, &ID));
            TrailingBytes
        };
        CreateReply.refuses(&CreateReply.frame(&fields), rule, HEADER + 76);
    }
}

#[test]
fn each_field_of_a_login_is_read_at_its_bounds_and_as_it_was_sent() {
    let long = [b'x'; LONGEST_PASSWORD];
    // The text is for the daemon to check, which answers with a reply (ADR 0060, amendment of
    // 2026-12-31, point 2). So bytes that are no UTF-8 and control characters arrive unchanged.
    for (name, username, password) in [
        (&long[..1], &long[..0], &long[..1]),
        (&long[..256], &long[..256], &long[..]),
        (&b"\xFF\xC0\x80"[..], &b"\0\n\x1B"[..], &b"\xFF\0\r\n"[..]),
    ] {
        let bytes = Create.frame(&login(name, username, password));
        let got = Got::Login([name, username, password, MASTER].map(<[u8]>::to_vec));
        assert_eq!(Create.read(&bytes), (Ok(got), bytes.len()));
    }
}

#[test]
fn a_request_needs_all_its_fields_in_their_order() {
    let login = [
        (&[][..], 0),
        (&[0], 1),
        (&[1], 0),
        (&[2], 0),
        (&[0, 1], 2),
        (&[0, 2], 1),
        (&[1, 2], 0),
        (&[0, 2, 1], 1),
        (&[1, 0, 2], 0),
        (&[1, 2, 0], 0),
        (&[2, 0, 1], 0),
        (&[2, 1, 0], 0),
        // Without the master password, and with it in front of another field.
        (&[0, 1, 2], 3),
        (&[3], 0),
        (&[0, 1, 3], 2),
        (&[0, 1, 3, 2], 2),
        (&[0, 3, 1, 2], 1),
        (&[3, 0, 1, 2], 0),
    ];
    let setup = [
        (&[][..], 0),
        (&[0], 1),
        (&[1], 0),
        (&[1, 0], 0),
        (&[0, 0], 1),
    ];
    let list = [(&[][..], 0), (&[0], 1), (&[0, 0], 1), (&[0, 0, 1], 1)];
    // The fields of these three have no username or one.
    let set_value = [
        (&[][..], 0),
        (&[0], 1),
        (&[1], 0),
        (&[0, 1], 2),
        (&[0, 2], 2),
        (&[0, 3], 1),
        (&[0, 4], 1),
        (&[0, 2, 1], 2),
        (&[0, 2, 3], 3),
        (&[0, 2, 4], 2),
        (&[0, 1, 1], 2),
        (&[0, 1, 2], 3),
        (&[0, 1, 2, 2], 3),
        (&[0, 1, 2, 4], 3),
        (&[0, 1, 2, 3], 4),
        (&[0, 1, 3, 2], 2),
        (&[2, 0, 1, 3, 4], 0),
        (&[3, 0, 1, 2, 4], 0),
        (&[4, 0, 1, 2, 3], 0),
    ];
    let named = [
        (&[][..], 0),
        (&[0], 1),
        (&[1], 0),
        (&[2], 0),
        (&[0, 1], 2),
        (&[0, 1, 1], 2),
        (&[1, 0, 2], 0),
        (&[2, 0, 1], 0),
    ];
    for (reader, orders) in [
        (Create, &login[..]),
        (Setup, &setup),
        (List, &list),
        (SetValue, &set_value),
        (DeleteItem, &named),
        (Reveal, &named),
    ] {
        let fields = reader.fields();
        for (order, wrong) in orders {
            let sent: Vec<_> = order.iter().map(|at: &usize| fields[*at].clone()).collect();
            // Nothing of the value behind the wrong tag is read, so no password is.
            let most = HEADER + sent[..*wrong].concat().len() + HEAD;
            reader.refuses(&reader.frame(&sent), Tag, most);
        }
    }
}

/// The places of the master password, and of the second entry of setup, in the fields of a request.
const MASTER_PLACES: [(Reader, usize); 7] = [
    (Setup, 0),
    (Setup, 1),
    (Create, 3),
    (List, 1),
    (Reveal, 2),
    (SetValue, 4),
    (DeleteItem, 2),
];

/// The fields of `reader` with `value` in the field at `place`.
fn with_value(reader: Reader, place: usize, value: &[u8]) -> Vec<Vec<u8>> {
    let mut fields = reader.fields();
    fields[place] = [&fields[place][..2], &field(0, value)[2..]].concat();
    fields
}

#[test]
fn a_master_password_is_read_at_its_bounds_and_as_it_was_sent() {
    let all: Vec<u8> = (0x20..=0x7E).collect();
    // The shortest, the longest, one with every character, and one that is spaces at both ends.
    for value in [
        &[b'x'; 15][..],
        &[b'x'; 128],
        &all,
        b"  made up, with spaces  ",
    ] {
        for (reader, place) in MASTER_PLACES {
            let bytes = reader.frame(&with_value(reader, place, value));
            let (outcome, taken) = reader.read(&bytes);
            let read = match outcome.unwrap() {
                Got::Entries(first, second) => [first, second][place].clone(),
                Got::Login([.., master]) | Got::After(_, master) | Got::Wanted(.., master) => {
                    master
                }
                other => panic!("{other:?}"),
            };
            assert_eq!((&read[..], taken), (value, bytes.len()));
        }
    }
}

#[test]
fn a_master_password_that_breaks_a_rule_is_refused_with_code_2() {
    // These are the two errors that `refuses` expects below.
    for rule in [FieldLength, Value] {
        let error = FrameError::Invalid { op_id: 2, rule };
        assert_eq!(written(|to| write_refusal(to, &error)), refusal(1, 2, 2));
    }
    for (reader, place) in MASTER_PLACES {
        let before = HEADER + reader.fields()[..place].concat().len() + HEAD;
        // The length is checked before a byte of the value is read.
        for length in [0, 1, 14, 129, 200] {
            let bytes = reader.frame(&with_value(reader, place, &vec![b'x'; length]));
            reader.refuses(&bytes, FieldLength, before);
        }
        for byte in (0..=u8::MAX).filter(|byte| !(0x20..=0x7E).contains(byte)) {
            for at in [0, 7, 14] {
                let mut value = [b'x'; 15];
                value[at] = byte;
                let bytes = reader.frame(&with_value(reader, place, &value));
                reader.refuses(&bytes, Value, before + 15);
            }
        }
    }
}

/// So the caller has to wipe both buffers after an error too (ADR 0060, amendment of 2027-01-01 on the
/// master password, point 3).
#[test]
fn a_broken_master_password_leaves_the_secret_before_it_in_its_buffer() {
    let broken = b"made-up \x7F password";
    let invalid = FrameError::Invalid {
        op_id: 2,
        rule: Value,
    };
    for (reader, place, first) in [
        (Create, 3, PASSWORD),
        (Setup, 1, MASTER),
        (SetValue, 4, PASSWORD),
    ] {
        let bytes = reader.frame(&with_value(reader, place, broken));
        let (outcome, [secret, again], master) = request(&mut &bytes[..]);
        assert_eq!(outcome, Err(invalid));
        let second = if reader == SetValue { AGAIN } else { &[] };
        assert_eq!(start(&again, second.len()), second);
        let (good, bad) = if reader != Setup {
            (&secret[..], &master[..])
        } else {
            (&master[..], &secret[..])
        };
        assert_eq!(start(good, first.len()), first);
        assert_eq!(start(bad, broken.len()), broken);
    }
}

#[test]
fn a_login_with_a_field_out_of_bounds_is_not_written() {
    let [at_cap, over, long] = [256, 257, LONGEST_PASSWORD + 1].map(|length| "x".repeat(length));
    // The bounds count bytes: these are 86 characters with 258 bytes.
    let wide = "\u{3042}".repeat(86);
    for (name, username, password) in [
        ("", "", "made up"),
        (&over, "", "made up"),
        (&wide, "", "made up"),
        ("x", &over, "made up"),
        ("x", &wide, "made up"),
        ("x", "", ""),
        ("x", "", &long),
    ] {
        let mut bytes = Vec::new();
        let outcome = create(&mut bytes, name, username, password.as_bytes());
        assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(bytes, []);
    }
    let password = &long.as_bytes()[..LONGEST_PASSWORD];
    let bytes = written(|to| create(to, &at_cap, &at_cap, password));
    let fields = login(at_cap.as_bytes(), at_cap.as_bytes(), password);
    assert_eq!(bytes, Create.frame(&fields));
    let bytes = written(|to| create(to, "x", "", b"x"));
    assert_eq!(bytes, Create.frame(&login(b"x", b"", b"x")));
}

/// Notes where the bytes of each call lie and passes them on.
struct Places<T>(T, Vec<(*const u8, usize)>);

impl Read for Places<&[u8]> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.1.push((buffer.as_ptr(), buffer.len()));
        self.0.read(buffer)
    }
}

impl Write for Places<Vec<u8>> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.1.push((buffer.as_ptr(), buffer.len()));
        self.0.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_secret_goes_between_the_stream_and_the_memory_of_the_caller_only() {
    let mut streams = [(); 6].map(|()| Places(Vec::new(), Vec::new()));
    let [setup, login, list, reveal, set_value, delete] = &mut streams;
    write_setup(setup, 2, &master(MASTER), &master(AGAIN)).unwrap();
    create(login, "Made-up mail", "somebody", PASSWORD).unwrap();
    write_list(list, 2, Some(ID), &master(MASTER)).unwrap();
    write_reveal(reveal, 2, "Made-up mail", None, &master(MASTER)).unwrap();
    write_set_value(
        set_value,
        2,
        "Made-up mail",
        None,
        [PASSWORD, AGAIN],
        &master(MASTER),
    )
    .unwrap();
    write_delete_item(delete, 2, "Made-up mail", None, &master(MASTER)).unwrap();
    let secrets = [
        &[MASTER, AGAIN][..],
        &[PASSWORD, MASTER],
        &[MASTER],
        &[MASTER],
        &[PASSWORD, AGAIN, MASTER],
        &[MASTER],
    ];
    for (Places(bytes, calls), secrets) in streams.into_iter().zip(secrets) {
        // One call with every field that is not secret, then for each secret one with its tag and length
        // and one with its value from where it was.
        let sizes = secrets.iter().map(|secret| HEAD + secret.len());
        let start = bytes.len() - sizes.sum::<usize>();
        assert_eq!(calls[0].1, start);
        assert_eq!(calls.len(), 1 + 2 * secrets.len());
        for (pair, secret) in calls[1..].chunks(2).zip(secrets) {
            assert_eq!(pair[0].1, HEAD);
            assert_eq!(pair[1], (secret.as_ptr(), secret.len()));
        }

        let mut password = [UNTOUCHED; LONGEST_PASSWORD];
        let mut again = [UNTOUCHED; LONGEST_PASSWORD];
        let mut typed = [UNTOUCHED; LONGEST_MASTER_PASSWORD];
        let mut stream = Places(&bytes[..], Vec::new());
        read_request(&mut stream, 2, &mut password, &mut again, &mut typed).unwrap();
        let (password, again, typed) = (password.as_ptr(), again.as_ptr(), typed.as_ptr());
        let buffers = match secrets.len() {
            3 => vec![password, again, typed],
            _ if secrets[0] == PASSWORD => vec![password, typed],
            _ => vec![typed, password],
        };
        let lengths = secrets.iter().map(|secret| secret.len());
        let expected: Vec<_> = buffers.into_iter().zip(lengths).collect();
        let (straight, others): (Vec<_>, Vec<_>) = stream
            .1
            .into_iter()
            .partition(|call| expected.contains(call));
        assert_eq!(straight, expected);
        // Every other call was for a byte that is not secret.
        let read: usize = others.iter().map(|(_, length)| *length).sum();
        assert_eq!(read, start + HEAD * secrets.len());
    }
}

#[test]
fn a_part_of_the_list_is_read_at_its_bounds_and_as_it_was_sent() {
    let locked = VaultState::Locked;
    let mut longest = part(100, true);
    for login in &mut longest.logins {
        login.name = "\u{e9}".repeat(128);
        login.username = "\u{202e}x".repeat(64);
    }
    let mut shortest = part(1, false);
    shortest.logins[0].name = "x".to_owned();
    shortest.logins[0].username = String::new();
    for part in [longest, shortest, part(0, false), part(100, false)] {
        let bytes = written(|to| write_list_reply(to, 2, locked, Ok(&part)));
        let common = &ListReply.reply(3, [3, 0, 0], BUILD)[1..];
        let expected = [&[number(0x01, 2, 0)], common, &listed(&part)].concat();
        assert!(bytes == ListReply.frame(&expected));
        // The largest one still fits into the cap of the table.
        assert!(bytes.len() <= HEADER + ListReply.numbers().2);
        let length = bytes.len();
        assert!(ListReply.read(&bytes) == (Ok(Got::Listed(Ok(part), locked)), length));
    }
    let bytes = written(|to| write_list(to, 2, None, &master(MASTER)));
    let got = Got::After(None, MASTER.to_vec());
    assert_eq!(List.read(&bytes), (Ok(got), bytes.len()));
}

#[test]
fn a_request_for_the_list_has_one_id_or_none_and_one_master_password() {
    let (id, master) = (|| field(0x10, &ID), || field(0x20, MASTER));
    for (fields, rule) in [
        (vec![field(0x11, &ID), master()], Tag),
        (vec![master(), id()], TrailingBytes),
        (vec![master(), master()], TrailingBytes),
        (vec![id(), master(), master()], TrailingBytes),
        (vec![id(), master(), vec![0]], TrailingBytes),
        (vec![id(), field(0x21, MASTER)], Tag),
        (vec![vec![0]], Tag),
        (vec![vec![0, 0x10, 0, 0, 0]], Tag),
        (vec![field(0x10, &ID[1..])], FieldLength),
        (vec![field(0x10, &[])], FieldLength),
        (vec![id()[..21].to_vec()], FieldLength),
    ] {
        let bytes = List.frame(&fields);
        List.refuses(&bytes, rule, bytes.len());
    }
}

/// Each change breaks one rule of a part with three logins, the first of which has the id of these tests.
#[test]
fn a_part_of_the_list_that_breaks_a_rule_is_refused() {
    let common = ListReply.reply(3, [3, 0, 0], BUILD)[1..].to_vec();
    let refused = |own: &[Vec<u8>], rule| {
        let fields = [&[number(0x01, 2, 0)], &common[..], own].concat();
        let bytes = ListReply.frame(&fields);
        ListReply.refuses(&bytes, rule, bytes.len());
    };
    let whole = listed(&part(3, true));
    // The places of the first id, name and username, and of the last field.
    for (place, missing) in [(0, Tag), (3, Tag), (6, Tag), (9, Tag)] {
        let mut own = whole.clone();
        own.remove(place);
        refused(&own, missing);
        let mut own = whole.clone();
        own.insert(place, whole[place].clone());
        refused(&own, if place == 9 { TrailingBytes } else { Tag });
    }
    for (place, value, rule) in [
        (0, field(0x10, &ID[1..]), FieldLength),
        (3, field(0x11, b""), FieldLength),
        (3, field(0x11, &[b'x'; 257]), FieldLength),
        (3, field(0x11, b"\xff"), Value),
        (6, field(0x12, &[b'x'; 257]), FieldLength),
        (6, field(0x12, b"\xc3"), Value),
        (9, field(0x13, &[2]), Value),
        (9, field(0x13, &[0, 1]), FieldLength),
        // An id twice, and one that is lower than the one before.
        (1, whole[0].clone(), Value),
        (2, whole[0].clone(), Value),
        (0, whole[2].clone(), Value),
    ] {
        let mut own = whole.clone();
        own[place] = value;
        refused(&own, rule);
    }
    // A list cannot go on from nothing, and a part has at most 100 logins.
    refused(&listed(&part(0, true)), Value);
    refused(&listed(&part(101, false)), Tag);
}

#[test]
fn a_part_of_the_list_comes_after_the_login_that_was_named() {
    let (bytes, first) = (
        ListReply.frame(&ListReply.fields()),
        u128::from_be_bytes(ID),
    );
    let read = |after: u128| read_list_reply(&mut &bytes[..], 2, Some(after.to_be_bytes()));
    assert!(read(first - 1).is_ok());
    let refused = Frame(FrameError::Invalid {
        op_id: 2,
        rule: Value,
    });
    for after in [first, first + 1, u128::MAX] {
        assert_eq!(read(after), Err(refused));
    }
}

#[test]
fn a_part_of_the_list_that_would_be_refused_is_not_written() {
    let with = |change: fn(&mut ListPart)| {
        let mut part = part(2, false);
        change(&mut part);
        part
    };
    for part in [
        part(0, true),
        part(101, false),
        with(|part| part.logins.swap(0, 1)),
        with(|part| part.logins[1].id = ID),
        with(|part| part.logins[1].name.clear()),
        with(|part| part.logins[1].name = "x".repeat(257)),
        with(|part| part.logins[1].username = "x".repeat(257)),
    ] {
        let mut bytes = Vec::new();
        let outcome = write_list_reply(&mut bytes, 2, VaultState::Locked, Ok(&part));
        assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(bytes, []);
    }
}

#[test]
fn what_was_found_is_read_at_its_bounds_and_as_it_was_sent() {
    let locked = VaultState::Locked;
    let long = [b'x'; LONGEST_PASSWORD];
    let several = |count: usize| Revealed::Several(vec!["\u{202e}x".repeat(64); count]);
    let one = |username: String, password_length| Revealed::One {
        username,
        password_length,
    };
    for (found, password) in [
        (one(String::new(), 1), &b"\xFF"[..]),
        (one("\u{e9}".repeat(128), 1024), &long),
        (one("name".to_owned(), 4), b"\0\x1B\r\n"),
        (several(0), b""),
        (several(2), b""),
        (several(100), b""),
        (
            Revealed::Several(vec![String::new(), "name".to_owned()]),
            b"",
        ),
    ] {
        // Only the bytes that belong to the password leave the buffer.
        let buffer = [password, b"made up, not sent"].concat();
        let bytes = written(|to| write_reveal_reply(to, 2, locked, Ok(&found), &buffer));
        assert!(bytes.len() <= HEADER + RevealReply.numbers().2);
        let (got, length) = (
            Got::Found(Ok(found), password.to_vec(), locked),
            bytes.len(),
        );
        assert_eq!(RevealReply.read(&bytes), (Ok(got), length));
    }
    // A name and a username are bytes, and no username is another request than an empty one.
    for (name, username) in [
        (&b"x"[..], None),
        (&long[..256], Some(&b""[..])),
        (b"\xFF\0", Some(&long[..256])),
        (b"x", Some(b"\xC3\n")),
    ] {
        for (reader, passwords) in [
            (Reveal, &[][..]),
            (DeleteItem, &[]),
            (SetValue, &[&b"\xFF"[..], &long]),
            (SetValue, &[&long, b"\0"]),
        ] {
            let target = target(name, username);
            let bytes = reader.frame(&wanted(&target, passwords, MASTER));
            let passwords = passwords.iter().map(|entry| entry.to_vec()).collect();
            let got = Got::Wanted(reader, target, passwords, MASTER.to_vec());
            assert_eq!(reader.read(&bytes), (Ok(got), bytes.len()));
        }
    }
}

#[test]
fn an_answer_with_other_fields_than_its_code_has_is_refused() {
    let username = || field(0x11, USERNAME);
    let password = || field(0x15, PASSWORD);
    for (code, own, rule) in [
        (0, vec![], Tag),
        (0, vec![username()], Tag),
        (0, vec![password()], Tag),
        (0, vec![username(), username()], Tag),
        (0, vec![username(), password(), password()], TrailingBytes),
        (0, vec![field(0x11, b"\xFF"), password()], Value),
        (4, vec![username()], TrailingBytes),
        (6, vec![username()], Value),
        (6, vec![username(), username(), password()], TrailingBytes),
        (6, vec![username(), field(0x11, b"\xC3")], Value),
        (6, vec![username(), field(0x11, &[b'x'; 257])], FieldLength),
        (6, vec![username(); 101], TrailingBytes),
        (17, vec![username()], TrailingBytes),
        (30, vec![username(), password()], TrailingBytes),
    ] {
        let common = RevealReply.reply(99, [3, 0, 0], BUILD)[1..].to_vec();
        let fields = [vec![number(0x01, 2, code)], common, own].concat();
        let bytes = RevealReply.frame(&fields);
        RevealReply.refuses(&bytes, rule, bytes.len());
    }
}

#[test]
fn the_usernames_of_a_login_not_named_in_full_are_read_at_their_bounds() {
    let (locked, wide) = (VaultState::Locked, "\u{202e}x".repeat(64));
    for reader in EDITS {
        for usernames in [
            vec![],
            vec!["one".to_owned()],
            vec![String::new(); 2],
            vec![wide.clone(); 100],
        ] {
            let answer = Edited::NotInFull(usernames);
            let bytes = written(|to| write_edit_reply(to, 2, reader.edit(), locked, Ok(&answer)));
            assert!(bytes.len() <= HEADER + reader.numbers().2);
            let got = Got::Edited(Ok(answer), locked);
            assert_eq!(reader.read(&bytes), (Ok(got), bytes.len()));
        }
        let username = || field(0x11, USERNAME);
        for (code, own, rule) in [
            (0, vec![username()], TrailingBytes),
            (4, vec![username()], TrailingBytes),
            (6, vec![field(0x15, PASSWORD)], TrailingBytes),
            (6, vec![field(0x11, b"\xC3")], Value),
            (6, vec![field(0x11, &[b'x'; 257])], FieldLength),
            (6, vec![username(); 101], TrailingBytes),
            (17, vec![username()], TrailingBytes),
            (
                31,
                vec![username()],
                if reader == SetValueReply {
                    TrailingBytes
                } else {
                    Value
                },
            ),
        ] {
            let common = reader.reply(99, [3, 0, 0], BUILD)[1..].to_vec();
            let fields = [vec![number(0x01, 2, code)], common, own].concat();
            let bytes = reader.frame(&fields);
            reader.refuses(&bytes, rule, bytes.len());
        }
    }
}

#[test]
fn a_message_on_a_login_to_show_change_or_delete_that_would_be_refused_is_not_written() {
    let long = "x".repeat(257);
    let refused = |write: &dyn Fn(&mut Vec<u8>) -> io::Result<()>| {
        let mut bytes = Vec::new();
        let outcome = write(&mut bytes);
        assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(bytes, []);
    };
    for (name, username) in [("", None), (&*long, None), ("name", Some(&*long))] {
        refused(&|to| write_reveal(to, 2, name, username, &master(MASTER)));
        refused(&|to| write_set_value(to, 2, name, username, [PASSWORD; 2], &master(MASTER)));
        refused(&|to| write_delete_item(to, 2, name, username, &master(MASTER)));
    }
    for password in [&b""[..], &[b'x'; LONGEST_PASSWORD + 1]] {
        for entries in [[password, PASSWORD], [PASSWORD, password]] {
            refused(&|to| write_set_value(to, 2, "name", None, entries, &master(MASTER)));
        }
    }
    for usernames in [vec![String::new(); 101], vec![long.clone()]] {
        let answer = Edited::NotInFull(usernames);
        for edit in [Edit::SetValue, Edit::DeleteItem] {
            refused(&|to| write_edit_reply(to, 2, edit, VaultState::Locked, Ok(&answer)));
        }
    }
    let one = |username: &str, password_length| Revealed::One {
        username: username.to_owned(),
        password_length,
    };
    for found in [
        several(1),
        several(101),
        Revealed::Several(vec![String::new(), long.clone()]),
        one(&long, 1),
        one("", 0),
        one("", 1025),
        one("", 2001),
    ] {
        refused(&|to| write_reveal_reply(to, 2, VaultState::Locked, Ok(&found), &[b'x'; 2000]));
    }
}

/// As in the test of the requests.
#[test]
fn a_shown_password_goes_between_the_stream_and_the_memory_of_the_caller_only() {
    let mut sent = Places(Vec::new(), Vec::new());
    write_found(&mut sent, VaultState::Locked, Ok(&one())).unwrap();
    let Places(bytes, calls) = sent;
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[1].1, HEAD);
    assert_eq!(calls[2], (PASSWORD.as_ptr(), PASSWORD.len()));
    let mut password = [UNTOUCHED; LONGEST_PASSWORD];
    let mut stream = Places(&bytes[..], Vec::new());
    let (answer, _) = read_reveal_reply(&mut stream, 2, &mut password).unwrap();
    assert_eq!(answer, Ok(one()));
    let straight = (password.as_ptr(), PASSWORD.len());
    assert_eq!(stream.1.last(), Some(&straight));
    let read: usize = stream.1.iter().map(|(_, length)| *length).sum();
    assert_eq!(read, bytes.len());
}

#[test]
fn a_valid_message_is_read_whole_and_a_cut_one_is_an_error_of_the_stream() {
    for reader in READERS {
        for (bytes, outcome) in valid(reader) {
            assert_eq!(reader.read(&bytes), (outcome.clone(), bytes.len()));
            for failure in [None, Some(io::ErrorKind::TimedOut)] {
                let error = FrameError::Stream(failure.unwrap_or(io::ErrorKind::UnexpectedEof));
                // A peer that gives one byte for each call changes nothing.
                for step in [1, usize::MAX] {
                    let read = |end| reader.read_from(&mut Peer(&bytes[..end], step, failure));
                    assert_eq!(read(bytes.len()), outcome);
                    for end in 0..bytes.len() {
                        assert_eq!(read(end), Err(ReplyError::Frame(error)), "cut at {end}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_changed_byte_gives_another_valid_message_or_an_error() {
    for reader in READERS {
        let valid = valid(reader);
        for (bytes, _) in &valid {
            let changes = |place| (1..=u8::MAX).map(move |change| (place, change));
            for (place, change) in (0..bytes.len()).flat_map(changes) {
                let mut input = bytes.clone();
                input[place] ^= change;
                let (outcome, taken) = reader.read(&input);
                let length = u32::from_be_bytes(input[..4].try_into().unwrap());
                let end = HEADER + usize::try_from(length).unwrap();
                assert!(taken <= end, "{taken} of {end}: {input:02x?}");
                let expected = match &outcome {
                    // A login, an item id, a list and a username can have other bytes: then these are what was read.
                    // So can a master password.
                    Ok(Got::Entries(first, second)) => {
                        written(|to| write_setup(to, 2, &master(first), &master(second)))
                    }
                    Ok(Got::Login([name, username, password, typed])) => {
                        let mut fields = login(name, username, password);
                        fields[3] = field(0x20, typed);
                        Create.frame(&fields)
                    }
                    Ok(Got::Created(Ok(id), _)) => {
                        let mut fields = reader.reply(0, [3, 0, 0], BUILD);
                        fields[9] = field(0x10, id);
                        reader.frame(&fields)
                    }
                    Ok(Got::After(after, password)) => {
                        written(|to| write_list(to, 2, *after, &master(password)))
                    }
                    // One request can turn into another one with the same fields.
                    Ok(Got::Wanted(request, target, passwords, typed)) => {
                        let passwords: Vec<_> = passwords.iter().map(Vec::as_slice).collect();
                        request.frame(&wanted(target, &passwords, typed))
                    }
                    Ok(Got::Edited(Ok(answer), state)) => {
                        written(|to| write_edit_reply(to, 2, reader.edit(), *state, Ok(answer)))
                    }
                    Ok(Got::Found(Ok(found), password, state)) => {
                        written(|to| write_reveal_reply(to, 2, *state, Ok(found), password))
                    }
                    Ok(Got::Listed(Ok(part), state)) => {
                        written(|to| write_list_reply(to, 2, *state, Ok(part)))
                    }
                    Ok(_) => {
                        assert!(valid.contains(&(input, outcome)));
                        continue;
                    }
                    Err(_) => continue,
                };
                assert_eq!(input[..taken], expected);
            }
        }
    }
}
