//! Vectors for the jobs of ADR 0060 section 4 and for each decoder rule of its section 1.
//! Every secret value here is a throwaway value made for these tests.

mod common;

use common::{Fields, field, frame};
use jobframe::{
    DecodeError, FrameRule, Job, Limits, RefusalCode, SendJob, UpdateJob, WriteError, read_job,
    read_ready, write_job, write_ready, write_refusal,
};
use spike_sys::SecretBuffer;

const SEND: u16 = 0x0100;
const UPDATE: u16 = 0x0101;
const MIB: usize = 1024 * 1024;

/// A whole `send` frame, byte for byte.
const SEND_VECTOR: &[u8] = b"\x00\x00\x00\x8e\x00\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x01\
\x00\x10\x00\x00\x00\x06a.test\
\x00\x11\x00\x00\x00\x06a.test\
\x00\x12\x00\x00\x00\x02\x01\xbb\
\x00\x13\x00\x00\x00\x01\x00\
\x00\x14\x00\x00\x00\x04POST\
\x00\x15\x00\x00\x00\x04/v?q\
\x00\x16\x00\x00\x00\x06a: b\r\n\
\x00\x17\x00\x00\x00\x05X-Key\
\x00\x18\x00\x00\x00\x02T \
\x00\x19\x00\x00\x00\x08THROWAWA\
\x00\x1a\x00\x00\x00\x02hi\
\x00\x1b\x00\x00\x00\x04\x00\x00\x75\x30\
\x00\x1c\x00\x00\x00\x04\x00\x00\x27\x10\
\x00\x1d\x00\x00\x00\x04\x00\x10\x00\x00";

/// A whole `update_check` frame, byte for byte.
const UPDATE_VECTOR: &[u8] = b"\x00\x00\x00\x3a\x00\x01\x01\x01\x00\x00\x00\x00\x00\x00\x00\x01\
\x00\x11\x00\x00\x00\x06u.test\
\x00\x12\x00\x00\x00\x02\x01\xbb\
\x00\x15\x00\x00\x00\x02/u\
\x00\x1b\x00\x00\x00\x04\x00\x00\x75\x30\
\x00\x1c\x00\x00\x00\x04\x00\x00\x27\x10\
\x00\x1d\x00\x00\x00\x04\x00\x00\x20\x00";

fn send_fields() -> Fields {
    Fields(vec![
        (0x0010, b"a.test".to_vec()),
        (0x0011, b"a.test".to_vec()),
        (0x0012, vec![0x01, 0xbb]),
        (0x0013, vec![0]),
        (0x0014, b"POST".to_vec()),
        (0x0015, b"/v?q".to_vec()),
        (0x0016, b"a: b\r\n".to_vec()),
        (0x0017, b"X-Key".to_vec()),
        (0x0018, b"T ".to_vec()),
        (0x0019, b"THROWAWA".to_vec()),
        (0x001a, b"hi".to_vec()),
        (0x001b, 30_000_u32.to_be_bytes().to_vec()),
        (0x001c, 10_000_u32.to_be_bytes().to_vec()),
        (0x001d, 1_048_576_u32.to_be_bytes().to_vec()),
    ])
}

fn update_fields() -> Fields {
    Fields(vec![
        (0x0011, b"u.test".to_vec()),
        (0x0012, vec![0x01, 0xbb]),
        (0x0015, b"/u".to_vec()),
        (0x001b, 30_000_u32.to_be_bytes().to_vec()),
        (0x001c, 10_000_u32.to_be_bytes().to_vec()),
        (0x001d, 8_192_u32.to_be_bytes().to_vec()),
    ])
}

fn secret(bytes: &[u8]) -> SecretBuffer {
    let mut buffer = SecretBuffer::new(bytes.len()).unwrap();
    buffer.bytes_mut().copy_from_slice(bytes);
    buffer
}

fn send_job() -> SendJob {
    SendJob {
        recorded_host: b"a.test".to_vec(),
        request_host: b"a.test".to_vec(),
        port: 443,
        recorded_private: false,
        method: b"POST".to_vec(),
        path: b"/v?q".to_vec(),
        headers: b"a: b\r\n".to_vec(),
        injected_name: b"X-Key".to_vec(),
        injected_prefix: b"T ".to_vec(),
        secret: secret(b"THROWAWA"),
        body: Some(b"hi".to_vec()),
        limits: Limits {
            total_ms: 30_000,
            idle_ms: 10_000,
        },
    }
}

fn error(bytes: &[u8]) -> DecodeError {
    read_job(&mut &bytes[..])
        .err()
        .expect("the frame must be refused")
}

fn rule(kind: u16, payload: &[u8]) -> FrameRule {
    match error(&frame(1, kind, 1, payload)) {
        DecodeError::Broken { rule, op_id: 1 } => rule,
        other => panic!("not a broken rule: {other:?}"),
    }
}

fn accepted(kind: u16, fields: &Fields) -> bool {
    read_job(&mut &frame(1, kind, 1, &fields.payload())[..]).is_ok()
}

#[test]
fn send_vector_decodes_to_its_values() {
    let mut stream = SEND_VECTOR;
    let Ok(Job::Send(job)) = read_job(&mut stream) else {
        panic!("not a send job")
    };
    assert!(stream.is_empty());
    assert_eq!(job.recorded_host, b"a.test");
    assert_eq!(job.request_host, b"a.test");
    assert_eq!(job.port, 443);
    assert!(!job.recorded_private);
    assert_eq!(job.method, b"POST");
    assert_eq!(job.path, b"/v?q");
    assert_eq!(job.headers, b"a: b\r\n");
    assert_eq!(job.injected_name, b"X-Key");
    assert_eq!(job.injected_prefix, b"T ");
    assert!(job.secret.bytes() == b"THROWAWA");
    assert_eq!(job.body.as_deref(), Some(&b"hi"[..]));
    assert_eq!(
        job.limits,
        Limits {
            total_ms: 30_000,
            idle_ms: 10_000
        }
    );
}

#[test]
fn update_vector_decodes_to_its_values() {
    let mut stream = UPDATE_VECTOR;
    let Ok(Job::UpdateCheck(job)) = read_job(&mut stream) else {
        panic!("not an update check")
    };
    assert!(stream.is_empty());
    assert_eq!(job.host, b"u.test");
    assert_eq!(job.port, 443);
    assert_eq!(job.path, b"/u");
    assert_eq!(
        job.limits,
        Limits {
            total_ms: 30_000,
            idle_ms: 10_000
        }
    );
}

#[test]
fn encoder_writes_the_vectors() {
    let mut bytes = Vec::new();
    write_job(&mut bytes, &Job::Send(send_job())).unwrap();
    assert!(bytes == SEND_VECTOR);

    let job = UpdateJob {
        host: b"u.test".to_vec(),
        port: 443,
        path: b"/u".to_vec(),
        limits: Limits {
            total_ms: 30_000,
            idle_ms: 10_000,
        },
    };
    let mut bytes = Vec::new();
    write_job(&mut bytes, &Job::UpdateCheck(job)).unwrap();
    assert_eq!(bytes, UPDATE_VECTOR);
}

#[test]
fn hand_built_frames_equal_the_vectors() {
    assert!(frame(1, SEND, 1, &send_fields().payload()) == SEND_VECTOR);
    assert_eq!(
        frame(1, UPDATE, 1, &update_fields().payload()),
        UPDATE_VECTOR
    );
}

#[test]
fn missing_body_differs_from_empty_body() {
    for (fields, body) in [
        (send_fields().without(0x001a), None),
        (send_fields().set(0x001a, b""), Some(Vec::new())),
    ] {
        let bytes = frame(1, SEND, 1, &fields.payload());
        let Ok(Job::Send(job)) = read_job(&mut &bytes[..]) else {
            panic!("not a send job")
        };
        assert_eq!(job.body, body);
        let mut again = Vec::new();
        write_job(&mut again, &Job::Send(job)).unwrap();
        assert!(again == bytes);
    }
}

#[test]
fn header_checks_run_in_order() {
    let broken = |rule, op_id| DecodeError::Broken { rule, op_id };
    let over = |kind: u16, length: u32| {
        let mut bytes = frame(1, kind, 1, b"");
        bytes[..4].copy_from_slice(&length.to_be_bytes());
        bytes
    };
    for proto in [0, 2, u16::MAX] {
        // Every later header field is wrong too, and the first error wins.
        let mut bytes = frame(proto, 0x7777, 9, b"");
        bytes[..4].fill(0xff);
        assert_eq!(error(&bytes), broken(FrameRule::Proto, 9));
    }
    for kind in [0x0000, 0x0001, 0x0102, 0x8000, 0x8100, 0x8101] {
        let mut bytes = frame(1, kind, 9, b"");
        bytes[..4].fill(0xff);
        assert_eq!(error(&bytes), broken(FrameRule::Kind, 9));
    }
    assert_eq!(error(&over(SEND, 1_179_649)), broken(FrameRule::Length, 1));
    assert_eq!(error(&over(UPDATE, 16_385)), broken(FrameRule::Length, 1));
    // At the cap the length passes, and the missing payload ends the stream.
    let ended = DecodeError::Stream(std::io::ErrorKind::UnexpectedEof);
    assert_eq!(error(&over(SEND, 1_179_648)), ended);
    assert_eq!(error(&over(UPDATE, 16_384)), ended);
    for op_id in [0, 2, u64::MAX] {
        assert_eq!(
            error(&frame(1, SEND, op_id, b"")),
            broken(FrameRule::OpId, op_id)
        );
    }
}

#[test]
fn stream_that_ends_early_is_no_broken_rule() {
    for vector in [SEND_VECTOR, UPDATE_VECTOR] {
        for end in 0..vector.len() {
            let ended = DecodeError::Stream(std::io::ErrorKind::UnexpectedEof);
            assert_eq!(error(&vector[..end]), ended);
        }
    }
}

#[test]
fn field_order_and_count_are_checked() {
    let payload = send_fields().payload();
    let unknown = [payload.clone(), field(0x001e, b"")].concat();
    assert_eq!(rule(SEND, &unknown), FrameRule::UnknownTag);
    assert_eq!(rule(SEND, &field(0x0001, b"")), FrameRule::UnknownTag);

    let twice = [field(0x0010, b"a"), field(0x0010, b"a")].concat();
    assert_eq!(rule(SEND, &twice), FrameRule::Repeated);
    let backwards = [field(0x0011, b"a"), field(0x0010, b"a")].concat();
    assert_eq!(rule(SEND, &backwards), FrameRule::TagOrder);
}

#[test]
fn payload_must_end_with_a_field() {
    for extra in 1..6 {
        let bytes = [send_fields().payload(), vec![0; extra]].concat();
        assert_eq!(rule(SEND, &bytes), FrameRule::TrailingBytes);
    }
    let mut long = field(0x0010, b"abc");
    long.pop();
    assert_eq!(rule(SEND, &long), FrameRule::PastPayload);
}

#[test]
fn required_fields_must_arrive() {
    for tag in 0x0010..=0x001d {
        let outcome = send_fields().without(tag);
        if tag == 0x001a {
            assert!(accepted(SEND, &outcome));
        } else {
            assert_eq!(rule(SEND, &outcome.payload()), FrameRule::MissingField);
        }
    }
    for tag in [0x0011, 0x0012, 0x0015, 0x001b, 0x001c, 0x001d] {
        assert_eq!(
            rule(UPDATE, &update_fields().without(tag).payload()),
            FrameRule::MissingField
        );
    }
    assert_eq!(rule(SEND, b""), FrameRule::MissingField);
}

#[test]
fn update_check_takes_no_field_of_send() {
    for tag in [
        0x0010, 0x0013, 0x0014, 0x0016, 0x0017, 0x0018, 0x0019, 0x001a,
    ] {
        let fields = update_fields().set(tag, b"a");
        assert_eq!(rule(UPDATE, &fields.payload()), FrameRule::UnknownTag);
    }
}

#[test]
fn length_limits_of_each_field() {
    // Tag, least length, cap.
    let limits = [
        (0x0010, 1, 253),
        (0x0011, 1, 253),
        (0x0014, 1, 32),
        (0x0015, 1, 8192),
        (0x0016, 0, 32 * 1024),
        (0x0017, 1, 64),
        (0x0018, 0, 64),
        (0x0019, 1, 64 * 1024),
        (0x001a, 0, MIB),
    ];
    for (tag, least, cap) in limits {
        let with = |len: usize| send_fields().set(tag, &vec![b'a'; len]);
        assert!(
            accepted(SEND, &with(least)),
            "{tag:#06x} at its least length"
        );
        assert!(accepted(SEND, &with(cap)), "{tag:#06x} at its cap");
        assert_eq!(rule(SEND, &with(cap + 1).payload()), FrameRule::FieldLength);
        if least > 0 {
            assert_eq!(
                rule(SEND, &with(least - 1).payload()),
                FrameRule::FieldLength
            );
        }
    }
    for (tag, cap) in [(0x0011, 253), (0x0015, 8192)] {
        let with = |len: usize| update_fields().set(tag, &vec![b'a'; len]);
        assert!(accepted(UPDATE, &with(1)));
        assert!(accepted(UPDATE, &with(cap)));
        assert_eq!(rule(UPDATE, &with(0).payload()), FrameRule::FieldLength);
        assert_eq!(
            rule(UPDATE, &with(cap + 1).payload()),
            FrameRule::FieldLength
        );
    }
}

#[test]
fn length_is_refused_before_the_value_is_read() {
    // The value never arrives. A decoder that read first would report the end of the stream.
    let mut bytes = frame(1, SEND, 1, &[0; 1000]);
    bytes.truncate(16);
    bytes.extend([0x00, 0x10, 0x00, 0x00, 0x00, 0xfe]);
    let refused = DecodeError::Broken {
        rule: FrameRule::FieldLength,
        op_id: 1,
    };
    assert_eq!(error(&bytes), refused);
}

#[test]
fn integers_have_one_size_and_a_range() {
    for (tag, size) in [
        (0x0012, 2),
        (0x0013, 1),
        (0x001b, 4),
        (0x001c, 4),
        (0x001d, 4),
    ] {
        for len in [0, size - 1, size + 1] {
            let fields = send_fields().set(tag, &vec![0; len]);
            assert_eq!(
                rule(SEND, &fields.payload()),
                FrameRule::FieldLength,
                "{tag:#06x}"
            );
        }
    }
    let number = |tag, value: u32| send_fields().set(tag, &value.to_be_bytes());
    let good = [
        send_fields().set(0x0012, &[0, 1]),
        send_fields().set(0x0012, &[0xff, 0xff]),
        send_fields().set(0x0013, &[1]),
        number(0x001b, 1),
        number(0x001b, 55_000),
        number(0x001c, 1),
        number(0x001c, 20_000),
    ];
    assert!(good.iter().all(|fields| accepted(SEND, fields)));
    let bad = [
        send_fields().set(0x0012, &[0, 0]),
        send_fields().set(0x0013, &[2]),
        number(0x001b, 0),
        number(0x001b, 55_001),
        number(0x001c, 0),
        number(0x001c, 20_001),
        number(0x001d, 1_048_575),
        number(0x001d, 1_048_577),
        number(0x001d, 8_192),
    ];
    for fields in bad {
        assert_eq!(rule(SEND, &fields.payload()), FrameRule::Value);
    }
    let cap_of_send = update_fields().set(0x001d, &1_048_576_u32.to_be_bytes());
    assert_eq!(rule(UPDATE, &cap_of_send.payload()), FrameRule::Value);
}

#[test]
fn ascii_fields_have_a_byte_range() {
    for tag in [0x0010, 0x0011, 0x0014] {
        assert!(accepted(SEND, &send_fields().set(tag, b"\x21\x7e")));
        for byte in [0x00, 0x20, 0x7f, 0x80, 0xff] {
            let fields = send_fields().set(tag, &[b'a', byte]);
            assert_eq!(rule(SEND, &fields.payload()), FrameRule::Value);
        }
    }
    // The decoder does not judge these: the writer of the exchange module does.
    for tag in [0x0015, 0x0016, 0x0017, 0x0018] {
        assert!(accepted(SEND, &send_fields().set(tag, &[0x00, 0xff])));
    }
    assert!(accepted(SEND, &send_fields().set(0x0011, b"other.test")));
}

#[test]
fn injected_header_outside_its_caps_writes_nothing() {
    for (name, prefix) in [(0, 2), (65, 2), (5, 65)] {
        let mut job = send_job();
        job.injected_name = vec![b'a'; name];
        job.injected_prefix = vec![b'a'; prefix];
        let mut bytes = Vec::new();
        let outcome = write_job(&mut bytes, &Job::Send(job));
        assert_eq!(outcome, Err(WriteError::InjectedHeader));
        assert!(bytes.is_empty());
    }
}

#[test]
fn encoder_refuses_what_the_decoder_would_refuse() {
    type Change = fn(&mut SendJob);
    let changes: [(Change, FrameRule); 5] = [
        (|job| job.recorded_host.clear(), FrameRule::FieldLength),
        (|job| job.method = b"a b".to_vec(), FrameRule::Value),
        (|job| job.port = 0, FrameRule::Value),
        (|job| job.limits.total_ms = 55_001, FrameRule::Value),
        (|job| job.secret.wipe(), FrameRule::FieldLength),
    ];
    for (change, rule) in changes {
        let mut job = send_job();
        change(&mut job);
        let mut bytes = Vec::new();
        assert_eq!(
            write_job(&mut bytes, &Job::Send(job)),
            Err(WriteError::Rule(rule))
        );
        assert!(bytes.is_empty());
    }
}

#[test]
fn ready_frame_is_one_exact_header() {
    const READY: &[u8] = b"\x00\x00\x00\x00\x00\x01\x01\x02\x00\x00\x00\x00\x00\x00\x00\x01";
    let mut bytes = Vec::new();
    write_ready(&mut bytes).unwrap();
    assert_eq!(bytes, READY);
    assert_eq!(read_ready(&mut &bytes[..]), Ok(()));
    for place in 0..READY.len() {
        let mut changed = READY.to_vec();
        changed[place] ^= 0x04;
        assert!(matches!(
            read_ready(&mut &changed[..]),
            Err(DecodeError::Broken { .. })
        ));
        assert!(matches!(
            read_ready(&mut &READY[..place]),
            Err(DecodeError::Stream(_))
        ));
    }
    // The core takes no refusal frame in place of the ready frame.
    let refusal = frame(1, 0x8000, 1, &field(0x0001, &[0, 2]));
    let broken = DecodeError::Broken {
        rule: FrameRule::Kind,
        op_id: 1,
    };
    assert_eq!(read_ready(&mut &refusal[..]), Err(broken));
}

#[test]
fn refusal_answers_each_broken_rule_and_no_stream_error() {
    let old = error(&frame(2, SEND, 7, b""));
    let bad = error(&frame(1, SEND, 7, b""));
    assert_eq!(old.refusal(), Some((RefusalCode::ClientOutdated, 7)));
    assert_eq!(bad.refusal(), Some((RefusalCode::InvalidRequest, 7)));
    assert_eq!(error(b"").refusal(), None);

    let mut bytes = Vec::new();
    write_refusal(&mut bytes, RefusalCode::ClientOutdated, 7).unwrap();
    write_refusal(&mut bytes, RefusalCode::InvalidRequest, 1).unwrap();
    let first = b"\x00\x00\x00\x08\x00\x01\x80\x00\x00\x00\x00\x00\x00\x00\x00\x07\
\x00\x01\x00\x00\x00\x02\x00\x01";
    let second = b"\x00\x00\x00\x08\x00\x01\x80\x00\x00\x00\x00\x00\x00\x00\x00\x01\
\x00\x01\x00\x00\x00\x02\x00\x02";
    assert_eq!(bytes, [&first[..], &second[..]].concat());
}
