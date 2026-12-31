//! The tests of the message format. Every password here is made up.

use std::io::{self, Read};

use kexat_types::{BorrowedSecret, ItemId, RecordKind, VersionNumber};

use super::*;

mod damaged;

/// A reader that gives one byte for each call, as a slow peer does.
struct Slow<'a>(&'a [u8]);

impl Read for Slow<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let take = buffer.len().min(1);
        self.0.read(&mut buffer[..take])
    }
}

const CUT: FrameError = FrameError::Stream(io::ErrorKind::UnexpectedEof);

fn id(byte: u8) -> ItemId {
    ItemId::from_bytes([byte; 16]).unwrap()
}

fn version(number: u64) -> VersionNumber {
    VersionNumber::new(number).unwrap()
}

fn text(value: &str) -> Text {
    Text::new(value.as_bytes().to_vec()).unwrap()
}

/// A frame by hand: the header, then the fields as they are.
fn frame(proto: u16, kind: u16, op_id: u64, payload: &[u8]) -> Vec<u8> {
    let mut bytes = u32::try_from(payload.len()).unwrap().to_be_bytes().to_vec();
    bytes.extend(proto.to_be_bytes());
    bytes.extend(kind.to_be_bytes());
    bytes.extend(op_id.to_be_bytes());
    bytes.extend(payload);
    bytes
}

/// A field by hand.
fn field(tag: u16, value: &[u8]) -> Vec<u8> {
    let mut bytes = tag.to_be_bytes().to_vec();
    bytes.extend(u32::try_from(value.len()).unwrap().to_be_bytes());
    bytes.extend(value);
    bytes
}

/// The field with the id of the login in most calls.
fn item() -> Vec<u8> {
    field(0x10, &[7; 16])
}

/// A field of 8 bytes that ends with these two.
fn number(tag: u16, [high, low]: [u8; 2]) -> Vec<u8> {
    field(tag, &[0, 0, 0, 0, 0, 0, high, low])
}

/// The fields that each reply starts with.
fn common(code: u16, state: u16) -> Vec<u8> {
    common_with_reason(code, state, 0, 0)
}

fn common_with_reason(code: u16, state: u16, reason: u16, detail: u32) -> Vec<u8> {
    [
        field(1, &code.to_be_bytes()),
        field(4, &[0]),
        field(5, &[0]),
        field(6, &state.to_be_bytes()),
        field(7, &reason.to_be_bytes()),
        field(8, &detail.to_be_bytes()),
        field(9, &[0; 2]),
        field(10, &[0]),
        field(11, &[0]),
    ]
    .concat()
}

fn sent(op_id: u64, call: &Call<'_>) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_call(&mut bytes, op_id, call).unwrap();
    bytes
}

fn answered(op_id: u64, kind: Kind, state: VaultState, answer: &Answer<'_>) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_answer(&mut bytes, op_id, kind, state, answer).unwrap();
    bytes
}

/// Writes a request that was read again, with the value that follows it.
fn sent_again(op_id: u64, request: &Request, value: &[u8]) -> Vec<u8> {
    let read = |bytes: &[u8]| Text::new(bytes.to_vec());
    let read_new = |bytes: &Option<Vec<u8>>| bytes.as_deref().map(read).transpose();
    let given = |length: Option<u32>| {
        length.map(|length| {
            assert_eq!(usize::try_from(length), Ok(value.len()));
            BorrowedSecret::new(value)
        })
    };
    match request {
        Request::Hello { build } => sent(op_id, &Call::Hello { build: *build }),
        Request::Setup => sent(op_id, &Call::Setup),
        Request::Create {
            kind,
            name,
            username,
            website,
            value_length,
        } => {
            // A text that breaks a rule is refused after the decoder, so it cannot be written again.
            let (Ok(name), Ok(username), Ok(website)) = (read(name), read(username), read(website))
            else {
                return Vec::new();
            };
            sent(
                op_id,
                &Call::Create {
                    kind: *kind,
                    name: &name,
                    username: &username,
                    website: &website,
                    value: given(*value_length),
                },
            )
        }
        &Request::SetValue {
            id,
            expected,
            value_length,
        } => sent(
            op_id,
            &Call::SetValue {
                id,
                expected,
                value: given(value_length),
            },
        ),
        Request::Edit {
            id,
            expected,
            name,
            username,
        } => {
            let (Ok(name), Ok(username)) = (read_new(name), read_new(username)) else {
                return Vec::new();
            };
            sent(
                op_id,
                &Call::Edit {
                    id: *id,
                    expected: *expected,
                    name: name.as_ref(),
                    username: username.as_ref(),
                },
            )
        }
        &Request::Delete { id, expected } => sent(op_id, &Call::Delete { id, expected }),
        &Request::Restore {
            id,
            expected,
            number,
        } => sent(
            op_id,
            &Call::Restore {
                id,
                expected,
                number,
            },
        ),
        &Request::Reveal { id, version } => sent(op_id, &Call::Reveal { id, version }),
        &Request::List { after, deleted } => sent(op_id, &Call::List { after, deleted }),
        Request::Stop => sent(op_id, &Call::Stop),
        &Request::Versions { id, after } => sent(op_id, &Call::Versions { id, after }),
    }
}

/// One frame of each call, with its operation id.
fn every_call() -> Vec<(u64, Vec<u8>)> {
    let (name, username, none) = (text("mail"), text("ana"), text(""));
    let website = text("example.com");
    let value = || Some(BorrowedSecret::new(b"made-up"));
    [
        (1, Call::Hello { build: 42 }),
        (2, Call::Setup),
        (
            3,
            Call::Create {
                kind: RecordKind::Login,
                name: &name,
                username: &username,
                website: &website,
                value: value(),
            },
        ),
        (
            4,
            Call::Reveal {
                id: id(7),
                version: None,
            },
        ),
        (
            5,
            Call::List {
                after: None,
                deleted: false,
            },
        ),
        (
            6,
            Call::List {
                after: Some(id(8)),
                deleted: true,
            },
        ),
        (7, Call::Stop),
        (
            8,
            Call::Reveal {
                id: id(7),
                version: Some(version(2)),
            },
        ),
        (
            9,
            Call::SetValue {
                id: id(7),
                expected: version(258),
                value: value(),
            },
        ),
        (
            10,
            Call::Edit {
                id: id(7),
                expected: version(3),
                name: Some(&name),
                username: None,
            },
        ),
        (
            11,
            Call::Edit {
                id: id(7),
                expected: version(3),
                name: None,
                username: Some(&username),
            },
        ),
        (
            12,
            Call::Delete {
                id: id(7),
                expected: version(3),
            },
        ),
        (
            13,
            Call::Restore {
                id: id(7),
                expected: version(3),
                number: version(1),
            },
        ),
        (
            14,
            Call::Versions {
                id: id(7),
                after: None,
            },
        ),
        (
            15,
            Call::Versions {
                id: id(7),
                after: Some(version(100)),
            },
        ),
        (
            16,
            Call::Create {
                kind: RecordKind::ApiKey,
                name: &name,
                username: &none,
                website: &none,
                value: value(),
            },
        ),
        (
            17,
            Call::Create {
                kind: RecordKind::Login,
                name: &name,
                username: &none,
                website: &none,
                value: None,
            },
        ),
        (
            18,
            Call::SetValue {
                id: id(7),
                expected: version(258),
                value: None,
            },
        ),
    ]
    .iter()
    .map(|(op_id, call)| (*op_id, sent(*op_id, call)))
    .collect()
}

#[test]
fn the_calls_have_the_bytes_of_the_format() {
    let expected = [
        frame(
            1,
            0x0001,
            1,
            &[field(0x10, &[0, 0, 0, 42]), field(0x11, &[0, 1])].concat(),
        ),
        frame(1, 0x0060, 2, &[]),
        frame(
            1,
            0x0013,
            3,
            &[
                field(0x10, b"mail"),
                field(0x11, b"ana"),
                field(0x12, &[3]),
                field(0x13, b"example.com"),
                field(0x15, b"made-up"),
            ]
            .concat(),
        ),
        frame(1, 0x0018, 4, &field(0x10, &[7; 16])),
        frame(1, 0x0061, 5, &[]),
        frame(
            1,
            0x0061,
            6,
            &[field(0x10, &[8; 16]), field(0x11, &[1])].concat(),
        ),
        frame(1, 0x0062, 7, &[]),
        frame(1, 0x0018, 8, &[item(), number(0x11, [0, 2])].concat()),
        frame(
            1,
            0x0014,
            9,
            &[item(), number(0x11, [1, 2]), field(0x13, b"made-up")].concat(),
        ),
        frame(
            1,
            0x0015,
            10,
            &[item(), number(0x11, [0, 3]), field(0x12, b"mail")].concat(),
        ),
        frame(
            1,
            0x0015,
            11,
            &[item(), number(0x11, [0, 3]), field(0x13, b"ana")].concat(),
        ),
        frame(1, 0x0016, 12, &[item(), number(0x11, [0, 3])].concat()),
        frame(
            1,
            0x0017,
            13,
            &[item(), number(0x11, [0, 3]), number(0x12, [0, 1])].concat(),
        ),
        frame(1, 0x0063, 14, &item()),
        frame(1, 0x0063, 15, &[item(), number(0x11, [0, 100])].concat()),
        frame(
            1,
            0x0013,
            16,
            &[
                field(0x10, b"mail"),
                field(0x11, b""),
                field(0x12, &[1]),
                field(0x13, b""),
                field(0x15, b"made-up"),
            ]
            .concat(),
        ),
        frame(
            1,
            0x0013,
            17,
            &[
                field(0x10, b"mail"),
                field(0x11, b""),
                field(0x12, &[3]),
                field(0x13, b""),
                field(0x14, &[1]),
            ]
            .concat(),
        ),
        frame(
            1,
            0x0014,
            18,
            &[item(), number(0x11, [1, 2]), field(0x12, &[1])].concat(),
        ),
    ];
    let calls: Vec<_> = every_call().into_iter().map(|(_, bytes)| bytes).collect();
    assert_eq!(calls, expected);
}

#[test]
fn a_slow_peer_changes_nothing_and_the_value_stays_on_the_stream() {
    for (op_id, bytes) in every_call() {
        let mut slow = Slow(&bytes);
        let request = read_request(&mut slow, op_id).unwrap();
        assert_eq!(sent_again(op_id, &request, slow.0), bytes);
    }
}

#[test]
fn every_cut_of_a_call_is_the_end_of_the_stream() {
    for (op_id, bytes) in every_call() {
        let has_value = bytes.ends_with(b"made-up");
        let value = if has_value { b"made-up".len() } else { 0 };
        for end in 0..bytes.len() - value {
            assert_eq!(
                read_request(&mut &bytes[..end], op_id),
                Err(CUT),
                "{op_id} {end}"
            );
        }
    }
}

#[test]
fn a_changed_byte_is_refused_or_is_another_valid_call() {
    // A shorter length can end a valid call early. The bytes after it are then no part of it.
    for (op_id, bytes) in every_call() {
        for place in 0..bytes.len() {
            for flip in 1..=u8::MAX {
                let mut changed = bytes.clone();
                changed[place] ^= flip;
                let mut rest = changed.as_slice();
                if let Ok(request) = read_request(&mut rest, op_id) {
                    let again = sent_again(op_id, &request, rest);
                    assert!(changed.starts_with(&again), "{op_id} {place} {flip}");
                }
            }
        }
    }
}

#[test]
fn the_header_is_checked_in_order_and_before_the_payload_is_read() {
    let hello = [field(0x10, &[0, 0, 0, 1]), field(0x11, &[0, 1])].concat();
    let too_long = |kind, cap: u32| {
        let mut bytes = frame(1, kind, 2, &[]);
        bytes[..4].copy_from_slice(&(cap + 1).to_be_bytes());
        bytes
    };
    let invalid = |op_id| Err(FrameError::Invalid { op_id });
    let cases = [
        (
            "another version comes first",
            1,
            frame(2, 0x7777, 9, &hello),
            Err(FrameError::Outdated { op_id: 9 }),
        ),
        (
            "a kind that does not exist",
            2,
            frame(1, 0x0012, 2, &[]),
            invalid(2),
        ),
        ("a reply", 2, frame(1, 0x8061, 2, &[]), invalid(2)),
        (
            "a call before the hello",
            1,
            frame(1, 0x0061, 1, &[]),
            invalid(1),
        ),
        ("a second hello", 2, frame(1, 0x0001, 2, &hello), invalid(2)),
        (
            "the hello with another id",
            1,
            frame(1, 0x0001, 2, &hello),
            invalid(2),
        ),
        ("an id left out", 2, frame(1, 0x0061, 3, &[]), invalid(3)),
        ("a setup with a payload", 2, too_long(0x0060, 0), invalid(2)),
        (
            "a list over its cap",
            2,
            too_long(0x0061, 4 * 1024),
            invalid(2),
        ),
        (
            "a create over its cap",
            2,
            too_long(0x0013, 256 * 1024),
            invalid(2),
        ),
    ];
    for (name, op_id, bytes, expected) in cases {
        let mut stream = bytes.as_slice();
        assert_eq!(read_request(&mut stream, op_id), expected, "{name}");
        assert_eq!(
            stream.len(),
            bytes.len() - 16,
            "{name}: only the header is read"
        );
    }
}

#[test]
fn a_payload_that_breaks_a_rule_is_refused() {
    let (name, value) = (field(0x10, b"mail"), field(0x15, b"made-up"));
    let (login, api_key) = (field(0x12, &[3]), field(0x12, &[1]));
    let (no_username, no_website) = (field(0x11, b""), field(0x13, b""));
    let rest = [login.clone(), no_website.clone()].concat();
    let username = [field(0x11, b"ana"), rest.clone()].concat();
    let generate = field(0x14, &[1]);
    let build = field(0x10, &[0, 0, 0, 1]);
    let create = |fields: &[&[u8]]| (0x0013, 2, fields.concat());
    let cases = [
        ("no name", create(&[&username, &value])),
        ("no username", create(&[&name, &rest, &value])),
        (
            "no kind",
            create(&[&name, &no_username, &no_website, &value]),
        ),
        ("no website", create(&[&name, &no_username, &login, &value])),
        (
            "a kind that 0.0.1 does not have",
            create(&[&name, &no_username, &field(0x12, &[2]), &no_website, &value]),
        ),
        (
            "a long website",
            create(&[
                &name,
                &no_username,
                &login,
                &field(0x13, &[b'a'; 254]),
                &value,
            ]),
        ),
        (
            "a wish for a password that is no wish",
            create(&[&name, &username, &field(0x14, &[0])]),
        ),
        (
            "a password beside the wish for one",
            create(&[&name, &username, &generate, &value]),
        ),
        (
            "an API key with a username",
            create(&[&name, &field(0x11, b"ana"), &api_key, &no_website, &value]),
        ),
        (
            "an API key with a website",
            create(&[&name, &no_username, &api_key, &field(0x13, b"a.b"), &value]),
        ),
        (
            "an API key that the vault shall make",
            create(&[&name, &no_username, &api_key, &no_website, &generate]),
        ),
        (
            "a new password beside the wish for one",
            (
                0x0014,
                2,
                [
                    item(),
                    number(0x11, [0, 1]),
                    field(0x12, &[1]),
                    field(0x13, b"made-up"),
                ]
                .concat(),
            ),
        ),
        ("no value", create(&[&name, &username])),
        ("two names", create(&[&name, &name, &username, &value])),
        ("two values", create(&[&name, &username, &value, &value])),
        ("the wrong order", create(&[&username, &name, &value])),
        (
            "a field nobody knows",
            create(&[&field(0x0F, b"x"), &name, &username, &value]),
        ),
        (
            "a field after the last",
            create(&[&name, &username, &value, &field(0x16, b"x")]),
        ),
        (
            "a byte after the last",
            create(&[&name, &username, &value, b"x"]),
        ),
        (
            "an empty name",
            create(&[&field(0x10, b""), &username, &value]),
        ),
        (
            "a long name",
            create(&[&field(0x10, &[b'a'; 257]), &username, &value]),
        ),
        (
            "a long username",
            create(&[&name, &field(0x11, &[b'a'; 257]), &rest, &value]),
        ),
        (
            "an empty value",
            create(&[&name, &username, &field(0x15, b"")]),
        ),
        (
            "a long value",
            create(&[&name, &username, &field(0x15, &[b'a'; 1025])]),
        ),
        (
            "a field longer than the payload",
            create(&[&name, &username, &[0, 0x15, 0, 0, 0, 9, 1]]),
        ),
        (
            "the start of a field",
            create(&[&name, &username, &[0, 0x15, 0]]),
        ),
        ("an id of 15 bytes", (0x0018, 2, field(0x10, &[7; 15]))),
        ("an id of zeros", (0x0018, 2, field(0x10, &[0; 16]))),
        (
            "two ids",
            (
                0x0061,
                2,
                [field(0x10, &[7; 16]), field(0x10, &[8; 16])].concat(),
            ),
        ),
        (
            "a build of 3 bytes",
            (
                0x0001,
                1,
                [field(0x10, &[0, 0, 1]), field(0x11, &[0, 1])].concat(),
            ),
        ),
        (
            "a version of zero",
            (0x0018, 2, [item(), number(0x11, [0, 0])].concat()),
        ),
        (
            "a version of 4 bytes",
            (0x0018, 2, [item(), field(0x11, &[0, 0, 0, 1])].concat()),
        ),
        ("deleted is 2", (0x0061, 2, field(0x11, &[2]))),
        ("deleted is 0", (0x0061, 2, field(0x11, &[0]))),
        (
            "a new password without the expected version",
            (0x0014, 2, [item(), field(0x13, b"made-up")].concat()),
        ),
        (
            "a changed password without a password",
            (0x0014, 2, [item(), number(0x11, [0, 1])].concat()),
        ),
        (
            "a change of nothing",
            (0x0015, 2, [item(), number(0x11, [0, 1])].concat()),
        ),
        (
            "a change to an empty name",
            (
                0x0015,
                2,
                [item(), number(0x11, [0, 1]), field(0x12, b"")].concat(),
            ),
        ),
        (
            "a deletion without the expected version",
            (0x0016, 2, item()),
        ),
        (
            "a restore without a number",
            (0x0017, 2, [item(), number(0x11, [0, 1])].concat()),
        ),
        ("versions of no login", (0x0063, 2, number(0x11, [0, 1]))),
        ("no client kind", (0x0001, 1, build.clone())),
        (
            "another client kind",
            (0x0001, 1, [build, field(0x11, &[0, 2])].concat()),
        ),
    ];
    for (name, (kind, op_id, payload)) in cases {
        let bytes = frame(1, kind, op_id, &payload);
        let error = Err(FrameError::Invalid { op_id });
        assert_eq!(read_request(&mut bytes.as_slice(), op_id), error, "{name}");
    }
}

/// One frame of each answer, with its kind and what the client reads from it.
fn every_answer() -> Vec<(Kind, Vec<u8>, Reply)> {
    let rows = [
        Row {
            id: id(7),
            kind: RecordKind::ApiKey,
            name: text("mail"),
            username: text(""),
            website: text(""),
            version: version(1),
        },
        Row {
            id: id(8),
            kind: RecordKind::Login,
            name: text("bank"),
            username: text("ana"),
            website: text("example.com"),
            version: version(258),
        },
    ];
    let versions = [(1, 0), (3, 1_798_761_600)].map(|(number, saved_at)| Version {
        number: version(number),
        saved_at,
    });
    let (new, open) = (VaultState::Uninitialized, VaultState::Unlocked);
    let damaged = VaultState::Degraded {
        reason: 4,
        detail: 7,
    };
    vec![
        (
            Kind::Hello,
            answered(9, Kind::Hello, new, &Answer::Hello { build: 42 }),
            Reply::Hello {
                build: 42,
                state: new,
            },
        ),
        (
            Kind::Hello,
            answered(9, Kind::Hello, damaged, &Answer::Hello { build: 42 }),
            Reply::Hello {
                build: 42,
                state: damaged,
            },
        ),
        (
            Kind::Setup,
            answered(9, Kind::Setup, open, &Answer::Done),
            Reply::Done,
        ),
        (
            Kind::Create,
            answered(
                9,
                Kind::Create,
                open,
                &Answer::Created {
                    id: id(7),
                    version: version(1),
                },
            ),
            Reply::Created {
                id: id(7),
                version: version(1),
            },
        ),
        (
            Kind::Reveal,
            answered(
                9,
                Kind::Reveal,
                open,
                &Answer::Value(BorrowedSecret::new(b"made-up")),
            ),
            Reply::Value { length: 7 },
        ),
        (
            Kind::List,
            answered(
                9,
                Kind::List,
                open,
                &Answer::Rows {
                    rows: &rows,
                    more: true,
                },
            ),
            Reply::Rows {
                rows: rows.to_vec(),
                more: true,
            },
        ),
        (
            Kind::List,
            answered(
                9,
                Kind::List,
                open,
                &Answer::Rows {
                    rows: &[],
                    more: false,
                },
            ),
            Reply::Rows {
                rows: vec![],
                more: false,
            },
        ),
        (
            Kind::Stop,
            answered(9, Kind::Stop, open, &Answer::Done),
            Reply::Done,
        ),
        (
            Kind::Edit,
            answered(
                9,
                Kind::Edit,
                open,
                &Answer::Changed {
                    version: version(258),
                },
            ),
            Reply::Changed {
                version: version(258),
            },
        ),
        (
            Kind::Versions,
            answered(
                9,
                Kind::Versions,
                open,
                &Answer::Versions {
                    versions: &versions,
                    more: true,
                },
            ),
            Reply::Versions {
                versions: versions.to_vec(),
                more: true,
            },
        ),
        (
            Kind::Delete,
            answered(
                9,
                Kind::Delete,
                open,
                &Answer::Refused(Refusal::VersionConflict),
            ),
            Reply::Refused(Refusal::VersionConflict),
        ),
        (
            Kind::SetValue,
            answered(
                9,
                Kind::SetValue,
                open,
                &Answer::Refused(Refusal::RandomError),
            ),
            Reply::Refused(Refusal::RandomError),
        ),
        (
            Kind::Reveal,
            answered(
                9,
                Kind::Reveal,
                open,
                &Answer::Refused(Refusal::NothingAvailable),
            ),
            Reply::Refused(Refusal::NothingAvailable),
        ),
    ]
}

#[test]
fn the_answers_have_the_bytes_of_the_format() {
    let rows = [
        common(0, 6),
        field(0x10, &[7; 16]),
        field(0x10, &[8; 16]),
        field(0x11, b"mail"),
        field(0x11, b"bank"),
        field(0x12, b""),
        field(0x12, b"ana"),
        field(0x13, &[1]),
        field(0x14, &[1]),
        field(0x14, &[3]),
        field(0x15, b""),
        field(0x15, b"example.com"),
        number(0x16, [0, 1]),
        number(0x16, [1, 2]),
    ];
    let versions = [
        common(0, 6),
        number(0x10, [0, 1]),
        number(0x10, [0, 3]),
        number(0x11, [0, 0]),
        field(0x11, &1_798_761_600_u64.to_be_bytes()),
        field(0x12, &[1]),
    ];
    let expected = [
        frame(
            1,
            0x8001,
            9,
            &[common(0, 1), field(0x10, &[0, 0, 0, 42])].concat(),
        ),
        frame(
            1,
            0x8001,
            9,
            &[common_with_reason(0, 2, 4, 7), field(0x10, &[0, 0, 0, 42])].concat(),
        ),
        frame(1, 0x8060, 9, &common(0, 6)),
        frame(
            1,
            0x8013,
            9,
            &[common(0, 6), field(0x10, &[7; 16]), number(0x11, [0, 1])].concat(),
        ),
        frame(
            1,
            0x8018,
            9,
            &[common(0, 6), field(0x10, b"made-up")].concat(),
        ),
        frame(1, 0x8061, 9, &rows.concat()),
        frame(1, 0x8061, 9, &[common(0, 6), field(0x13, &[0])].concat()),
        frame(1, 0x8062, 9, &common(0, 6)),
        frame(1, 0x8015, 9, &[common(0, 6), number(0x10, [1, 2])].concat()),
        frame(1, 0x8063, 9, &versions.concat()),
        frame(1, 0x8016, 9, &common(18, 6)),
        frame(1, 0x8014, 9, &common(28, 6)),
        frame(1, 0x8018, 9, &common(4, 6)),
    ];
    for ((kind, bytes, reply), expected) in every_answer().into_iter().zip(expected) {
        assert_eq!(bytes, expected, "{kind:?}");
        assert_eq!(
            read_reply(&mut Slow(&bytes), 9, kind),
            Ok(reply),
            "{kind:?}"
        );
    }
}

#[test]
fn every_cut_of_an_answer_is_the_end_of_the_stream() {
    for (kind, bytes, reply) in every_answer() {
        let value = if let Reply::Value { length } = reply {
            usize::try_from(length).unwrap()
        } else {
            0
        };
        for end in 0..bytes.len() - value {
            assert_eq!(
                read_reply(&mut &bytes[..end], 9, kind),
                Err(CUT),
                "{kind:?} {end}"
            );
        }
    }
}

#[test]
fn a_changed_byte_of_an_answer_never_gives_the_same_answer() {
    for (kind, bytes, reply) in every_answer() {
        // The bytes of a value are not read by the decoder.
        let value = if let Reply::Value { length } = reply {
            usize::try_from(length).unwrap()
        } else {
            0
        };
        for place in 0..bytes.len() - value {
            for flip in 1..=u8::MAX {
                let mut changed = bytes.clone();
                changed[place] ^= flip;
                let read = read_reply(&mut changed.as_slice(), 9, kind);
                // Only the hello hands the state on.
                let state = place == 16 + 8 + 7 + 7 + 7 && kind != Kind::Hello;
                assert!(
                    state || read.as_ref() != Ok(&reply),
                    "{kind:?} {place} {flip}"
                );
            }
        }
    }
}

#[test]
fn only_a_damaged_vault_has_a_reason() {
    for reason in 0..=20 {
        for (state, detail) in [(1, 0), (1, 1), (2, 0), (2, 1), (6, 0), (6, 1)] {
            let answer = frame(1, 0x8062, 9, &common_with_reason(0, state, reason, detail));
            let allowed = match state {
                2 => (4..=13).contains(&reason),
                _ => reason == 0 && detail == 0,
            };
            let read = read_reply(&mut answer.as_slice(), 9, Kind::Stop);
            assert_eq!(read.is_ok(), allowed, "{state} {reason} {detail}");
        }
    }
}

#[test]
fn an_answer_that_breaks_a_rule_is_refused() {
    let done = common(0, 6);
    let rows = |count: usize, names: usize| {
        [
            common(0, 6),
            field(0x10, &[7; 16]).repeat(count),
            field(0x11, b"a").repeat(names),
            field(0x12, b"").repeat(count),
            field(0x13, &[0]),
            field(0x14, &[3]).repeat(count),
            field(0x15, b"").repeat(count),
            number(0x16, [0, 1]).repeat(count),
        ]
        .concat()
    };
    let row = |kind: u8| {
        [
            common(0, 6),
            field(0x10, &[7; 16]),
            field(0x11, b"a"),
            field(0x12, b""),
            field(0x13, &[0]),
            field(0x14, &[kind]),
        ]
        .concat()
    };
    let versions = |numbers: &[u8], times: usize| {
        let numbers: Vec<_> = numbers.iter().map(|low| number(0x10, [0, *low])).collect();
        let times = number(0x11, [0, 1]).repeat(times);
        [common(0, 6), numbers.concat(), times, field(0x12, &[0])].concat()
    };
    let hundred: Vec<_> = (1..=100).collect();
    let hundred_and_one: Vec<_> = (1..=101).collect();
    let value = field(0x10, b"made-up");
    let cases = [
        ("another kind", Kind::Stop, 0x8060, done.clone()),
        ("a request", Kind::Stop, 0x0062, done.clone()),
        ("a code nobody knows", Kind::Stop, 0x8062, common(99, 6)),
        (
            "a state that 0.0.1 does not have",
            Kind::Stop,
            0x8062,
            common(0, 3),
        ),
        ("no state", Kind::Stop, 0x8062, field(1, &[0, 0])),
        (
            "a refusal with a value",
            Kind::Reveal,
            0x8018,
            [common(4, 6), value.clone()].concat(),
        ),
        (
            "a value nobody asked for",
            Kind::Stop,
            0x8062,
            [done.clone(), value].concat(),
        ),
        ("no value", Kind::Reveal, 0x8018, done),
        ("fewer names than ids", Kind::List, 0x8061, rows(2, 1)),
        ("more names than ids", Kind::List, 0x8061, rows(2, 3)),
        ("101 rows", Kind::List, 0x8061, rows(101, 101)),
        (
            "a row without its version",
            Kind::List,
            0x8061,
            [row(3), field(0x15, b"")].concat(),
        ),
        (
            "a row without its website",
            Kind::List,
            0x8061,
            [row(3), number(0x16, [0, 1])].concat(),
        ),
        (
            "a row of a kind that 0.0.1 does not have",
            Kind::List,
            0x8061,
            [row(2), field(0x15, b""), number(0x16, [0, 1])].concat(),
        ),
        (
            "a change without a version",
            Kind::Delete,
            0x8016,
            common(0, 6),
        ),
        (
            "fewer times than versions",
            Kind::Versions,
            0x8063,
            versions(&[1, 2], 1),
        ),
        (
            "more times than versions",
            Kind::Versions,
            0x8063,
            versions(&[1], 2),
        ),
        (
            "versions that do not rise",
            Kind::Versions,
            0x8063,
            versions(&[2, 2], 2),
        ),
        (
            "101 versions",
            Kind::Versions,
            0x8063,
            versions(&hundred_and_one, 101),
        ),
        (
            "a name that would steer the terminal",
            Kind::List,
            0x8061,
            [
                common(0, 6),
                field(0x10, &[7; 16]),
                field(0x11, b"\x1b[2J"),
                field(0x12, b""),
                field(0x13, &[0]),
            ]
            .concat(),
        ),
        (
            "\"more\" is 2",
            Kind::List,
            0x8061,
            [common(0, 6), field(0x13, &[2])].concat(),
        ),
    ];
    for (name, kind, number, payload) in cases {
        let bytes = frame(1, number, 9, &payload);
        assert_eq!(
            read_reply(&mut bytes.as_slice(), 9, kind),
            Err(FrameError::Invalid { op_id: 9 }),
            "{name}"
        );
    }
    let most_versions = frame(1, 0x8063, 9, &versions(&hundred, 100));
    assert!(
        matches!(read_reply(&mut most_versions.as_slice(), 9, Kind::Versions), Ok(Reply::Versions { versions, more: false }) if versions.len() == 100)
    );
    let most_rows = frame(1, 0x8061, 9, &rows(100, 100));
    assert!(
        matches!(read_reply(&mut most_rows.as_slice(), 9, Kind::List), Ok(Reply::Rows { rows, more: false }) if rows.len() == 100)
    );
}

#[test]
fn a_refusal_frame_answers_a_frame_that_the_decoder_refused() {
    let cases = [
        (
            FrameError::Outdated { op_id: 9 },
            Refusal::ClientOutdated,
            1,
        ),
        (FrameError::Invalid { op_id: 9 }, Refusal::InvalidRequest, 2),
    ];
    for (error, refusal, number) in cases {
        let mut bytes = Vec::new();
        write_refusal(&mut bytes, &error).unwrap();
        assert_eq!(bytes, frame(1, 0x8000, 9, &field(1, &[0, number])));
        for proto in [0, 1, 2, u16::MAX] {
            let any = frame(proto, 0x8000, 9, &field(1, &[0, number]));
            assert_eq!(
                read_reply(&mut any.as_slice(), 9, Kind::List),
                Ok(Reply::Refused(refusal))
            );
        }
    }
    let mut nothing = Vec::new();
    write_refusal(&mut nothing, &CUT).unwrap();
    assert!(nothing.is_empty(), "a stream that ended gets no frame");
}

#[test]
fn a_refusal_frame_that_breaks_a_rule_is_refused() {
    let cases = [
        ("success", 9, field(1, &[0, 0])),
        ("another code", 9, field(1, &[0, 3])),
        ("another tag", 9, field(2, &[0, 1])),
        ("a longer payload", 9, [field(1, &[0, 1]), vec![0]].concat()),
        ("a shorter payload", 9, field(1, &[1])),
    ];
    for (name, op_id, payload) in cases {
        let bytes = frame(1, 0x8000, op_id, &payload);
        assert_eq!(
            read_reply(&mut bytes.as_slice(), 9, Kind::List),
            Err(FrameError::Invalid { op_id }),
            "{name}"
        );
    }
    let other = frame(1, 0x8000, 8, &field(1, &[0, 1]));
    assert_eq!(
        read_reply(&mut other.as_slice(), 9, Kind::List),
        Err(FrameError::Invalid { op_id: 8 })
    );
}

#[test]
fn a_value_out_of_its_bounds_is_not_written() {
    let (name, username) = (text("mail"), text(""));
    for value in [vec![], vec![b'a'; 1025]] {
        let mut bytes = Vec::new();
        let call = Call::Create {
            kind: RecordKind::Login,
            name: &name,
            username: &username,
            website: &username,
            value: Some(BorrowedSecret::new(&value)),
        };
        assert_eq!(
            write_call(&mut bytes, 2, &call).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        let answer = Answer::Value(BorrowedSecret::new(&value));
        let error =
            write_answer(&mut bytes, 2, Kind::Reveal, VaultState::Unlocked, &answer).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(bytes.is_empty());
    }
}

#[test]
fn a_text_has_no_control_character() {
    for good in ["", "mail", "Bank von \u{c4}rzten", &"a".repeat(256)] {
        assert_eq!(text(good).as_str(), good);
    }
    for steering in
        "\u{61c}\u{200e}\u{200f}\u{2028}\u{2029}\u{202a}\u{202e}\u{2066}\u{2069}".chars()
    {
        let bytes = format!("a{steering}b").into_bytes();
        assert_eq!(Text::new(bytes), Err(InvalidText), "{steering:?}");
    }
    for near in "\u{5d3}\u{61b}\u{61d}\u{200d}\u{2010}\u{2027}\u{202f}\u{2065}\u{206a}".chars() {
        assert!(Text::new(near.to_string().into_bytes()).is_ok(), "{near:?}");
    }
    let bad: [&[u8]; 8] = [
        b"a\nb",
        b"a\tb",
        b"\0",
        b"\x1b[2J",
        b"\x7f",
        "\u{9b}2J".as_bytes(),
        b"\xff",
        &[b'a'; 257],
    ];
    for bytes in bad {
        assert_eq!(Text::new(bytes.to_vec()), Err(InvalidText), "{bytes:?}");
        assert!(
            bytes.len() > 256 || !is_password(&BorrowedSecret::new(bytes)),
            "{bytes:?}"
        );
    }
    assert!(!is_password(&BorrowedSecret::new(b"")));
    assert!(!is_password(&BorrowedSecret::new(&[b'a'; 1025])));
    assert!(is_password(&BorrowedSecret::new(&[b'a'; 1024])));
    assert!(is_password(&BorrowedSecret::new(
        "made up \u{e4}".as_bytes()
    )));
}
