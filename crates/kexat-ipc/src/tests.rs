//! The tests of the frame and the messages, from ADR 0060 sections 1 to 3 and its amendment of
//! 2026-12-31. The frames are made by hand, so a mistake that a writer and a reader share shows too.

use std::io::{self, Read};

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

/// The four readers of the crate. A setup has the operation id 2, since it follows the hello.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reader {
    Hello,
    HelloReply,
    Setup,
    SetupReply,
}
use Reader::{Hello, HelloReply, Setup, SetupReply};

const READERS: [Reader; 4] = [Hello, HelloReply, Setup, SetupReply];
const REPLIES: [Reader; 2] = [HelloReply, SetupReply];

/// What a message says: the state in a reply, and the result in the reply to a setup.
type Got = (Option<VaultState>, Option<Result<(), SetupError>>);
type Outcome = Result<Got, ReplyError>;

impl Reader {
    /// The kind, the operation id and the cap, from the tables of section 2 and of the amendment.
    fn numbers(self) -> (u16, u64, usize) {
        match self {
            Hello => (0x0001, 1, 256),
            HelloReply => (0x8001, 1, 2048),
            Setup => (0x0060, 2, 0),
            SetupReply => (0x8060, 2, 4096),
        }
    }

    fn read_from(self, peer: &mut Peer<'_>) -> Outcome {
        match self {
            Hello => read_hello(peer).map_or_else(|error| Err(Frame(error)), |()| Ok((None, None))),
            HelloReply => read_hello_reply(peer).map(|state| (Some(state), None)),
            Setup => {
                read_setup(peer, 2).map_or_else(|error| Err(Frame(error)), |()| Ok((None, None)))
            }
            SetupReply => {
                read_setup_reply(peer, 2).map(|(result, state)| (Some(state), Some(result)))
            }
        }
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

    /// The fields of a reply: the code, the eight of the fixed lines, and the build in a hello.
    fn reply(self, code: u32, [state, reason, detail]: [u32; 3], build: u32) -> Vec<Vec<u8>> {
        let tags = [1, 4, 5, 6, 7, 8, 9, 10, 11, 16];
        let sizes = [2, 1, 1, 2, 2, 4, 2, 1, 1, 4];
        let values = [code, 0, 0, state, reason, detail, 0, 0, 0, build];
        let field = |at: usize| number(tags[at], sizes[at], values[at]);
        let count = if self == HelloReply { 10 } else { 9 };
        (0..count).map(field).collect()
    }

    /// The fields of one valid message.
    fn fields(self) -> Vec<Vec<u8>> {
        match self {
            Hello => hello(BUILD, 1),
            Setup => Vec::new(),
            HelloReply => self.reply(0, [2, 4, 12], BUILD),
            SetupReply => self.reply(3, [2, 4, 12], BUILD),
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
    states.push((VaultState::Unlocked, [6, 0, 0]));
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
    (Ok(()), 0, &[6]),
    (Err(SetupError::VaultExists), 2, &[6]),
    (Err(SetupError::VaultLocked), 3, &[2]),
    (Err(SetupError::StorageError), 17, &[1, 2, 6]),
    (Err(SetupError::RandomError), 28, &[1]),
];

const REFUSALS: [(ReplyError, u32); 2] = [(ReplyError::Outdated, 1), (ReplyError::Refused, 2)];

/// Every frame of protocol version 1 that a reader accepts, with what it means.
fn valid(reader: Reader) -> Vec<(Vec<u8>, Outcome)> {
    if !REPLIES.contains(&reader) {
        return vec![(reader.frame(&reader.fields()), Ok((None, None)))];
    }
    let refused = |(error, code)| (refusal(1, reader.numbers().1, code), Err(error));
    let mut frames = REFUSALS.map(refused).to_vec();
    for (state, numbers) in states() {
        let frame = |code| reader.frame(&reader.reply(code, numbers, BUILD));
        if reader == HelloReply {
            frames.push((frame(0), Ok((Some(state), None))));
        } else {
            let possible = RESULTS
                .iter()
                .filter(|(.., beside)| beside.contains(&numbers[0]));
            frames.extend(
                possible.map(|(result, code, _)| (frame(*code), Ok((Some(state), Some(*result))))),
            );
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
    let expected = "00000000 0001 0060 0000000000000002";
    is(written(|to| write_setup(to, 2)), expected);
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
        for (result, code, beside) in RESULTS {
            let mut bytes = Vec::new();
            let outcome = write_setup_reply(&mut bytes, 2, state, result);
            if beside.contains(&numbers[0]) {
                let expected = SetupReply.frame(&SetupReply.reply(code, numbers, BUILD));
                assert_eq!((outcome.unwrap(), bytes), ((), expected));
            } else {
                // The writer refuses what the reader would refuse, and writes nothing.
                assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::InvalidInput);
                assert_eq!(bytes, []);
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
        let (outcome, _) = HelloReply.read(&reply([6, 0, 0]));
        assert_eq!(outcome, Err(ReplyError::Outdated));
        HelloReply.refuses(&reply([6, 4, 0]), Value, HEADER + 80);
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
        for kind in (0..=u16::MAX).filter(|kind| ![own, 0x8000].contains(kind)) {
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
        if reader != Setup {
            let bytes = frame(1, own, op_id, &payload);
            reader.refuses(&bytes, TrailingBytes, bytes.len());
        }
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
    for reader in [Hello, HelloReply, SetupReply] {
        let fields = reader.fields();
        for (place, own) in fields.iter().enumerate() {
            let (before, after) = (&fields[..place], &fields[place + 1..]);
            let start = HEADER + before.concat().len();
            let with = |new: &[Vec<u8>]| reader.frame(&[before, new, after].concat());
            let size = own.len() - HEAD;
            reader.refuses(&with(&[]), Tag, start + HEAD);
            // A tag that no table has, and those of other replies: a detail, a wait, peer fields.
            for other in [0u16, 2, 3, 0x12, 0x13, 0x7FFF] {
                let new = [&other.to_be_bytes()[..], &own[2..]].concat();
                reader.refuses(&with(&[new]), Tag, start + HEAD);
            }
            let end = start + 2 * own.len();
            let twice = if after.is_empty() { TrailingBytes } else { Tag };
            reader.refuses(&with(&[own.clone(), own.clone()]), twice, end);
            for length in [0, size - 1, size + 1, 8, 0xFFFF_FFFF] {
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
        let check = |fields: &[Vec<u8>], most: usize| {
            let bytes = reader.frame(fields);
            if !valid.iter().any(|(frame, _)| *frame == bytes) {
                reader.refuses(&bytes, Value, HEADER + most);
            }
        };
        for code in (0..=40).chain([0x0100, 0x0300, 0xFFFF]) {
            // A code of setup that cannot be beside this state is refused after the last field.
            let known = reader == SetupReply && RESULTS.iter().any(|(_, own, _)| *own == code);
            let most = if known { 70 } else { 8 };
            check(&reader.reply(code, [6, 0, 0], BUILD), most);
        }
        for state in (0..=7).chain([0x0100, 0xFFFF]) {
            for reason in (0..=14).chain([0x0400, 0xFFFF]) {
                for detail in (0..=13).chain([0x0100, 0x0001_0000, u32::MAX]) {
                    check(&reader.reply(0, [state, reason, detail], BUILD), 80);
                }
            }
        }
        // The five lines beside the state, its reason and its detail are 0 in this release.
        for (place, value) in [(1, 1), (2, 1), (6, 1), (6, 5), (7, 1), (8, 1), (8, 2)] {
            let mut fields = reader.reply(0, [6, 0, 0], BUILD);
            *fields[place].last_mut().unwrap() = value;
            check(&fields, fields[..=place].concat().len());
        }
        // A rule between two fields is checked after the last field and before the bytes left over.
        let mut fields = reader.reply(0, [1, 5, 0], BUILD);
        check(&[&fields[..], &[vec![0]]].concat(), 81);
        fields.last_mut().unwrap()[2] = 0xFF;
        reader.refuses(&reader.frame(&fields), FieldLength, HEADER + 80);
    }
}

#[test]
fn a_setup_reply_is_refused_when_its_code_and_its_state_contradict_each_other() {
    for (_, code, beside) in RESULTS {
        for (_, numbers) in states() {
            let mut fields = SetupReply.reply(code, numbers, BUILD);
            if beside.contains(&numbers[0]) {
                assert!(SetupReply.read(&SetupReply.frame(&fields)).0.is_ok());
                continue;
            }
            SetupReply.refuses(&SetupReply.frame(&fields), Value, HEADER + 70);
            // Like every rule between two fields: before the bytes left over, after the last field.
            let longer = [&fields[..], &[vec![0]]].concat();
            SetupReply.refuses(&SetupReply.frame(&longer), Value, HEADER + 70);
            fields[8][1] = 0xFF;
            SetupReply.refuses(&SetupReply.frame(&fields), Tag, HEADER + 69);
        }
    }
}

#[test]
fn a_valid_message_is_read_whole_and_a_cut_one_is_an_error_of_the_stream() {
    for reader in READERS {
        for (bytes, outcome) in valid(reader) {
            assert_eq!(reader.read(&bytes), (outcome, bytes.len()));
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
                if outcome.is_ok() {
                    assert!(valid.contains(&(input, outcome)), "{outcome:?}");
                }
            }
        }
    }
}
