//! Vectors for the replies of ADR 0060 section 4 and for the client's side of its section 1.

mod common;

use common::{Fields, field, frame};
use jobframe::{
    DecodeError, Failure, FrameRule, RefusalCode, Response, SendReply, UpdateReply, UpstreamReason,
    WriteError, read_send_reply, read_update_reply, write_send_reply, write_update_reply,
};

const SEND: u16 = 0x8100;
const UPDATE: u16 = 0x8101;
const KIB64: usize = 64 * 1024;
const MIB: usize = 1024 * 1024;

/// A whole `send` reply with code 0, byte for byte.
const SEND_VECTOR: &[u8] = b"\x00\x00\x00\x49\x00\x01\x81\x00\x00\x00\x00\x00\x00\x00\x00\x01\
\x00\x01\x00\x00\x00\x02\x00\x00\
\x00\x10\x00\x00\x00\x02\x01\x2e\
\x00\x11\x00\x00\x00\x01\x00\
\x00\x12\x00\x00\x00\x01\x01\
\x00\x13\x00\x00\x00\x02/n\
\x00\x14\x00\x00\x00\x01a\
\x00\x14\x00\x00\x00\x01b\
\x00\x15\x00\x00\x00\x01c\
\x00\x15\x00\x00\x00\x00\
\x00\x16\x00\x00\x00\x02hi";

/// A whole `update_check` reply with code 0, byte for byte.
const UPDATE_VECTOR: &[u8] = b"\x00\x00\x00\x10\x00\x01\x81\x01\x00\x00\x00\x00\x00\x00\x00\x01\
\x00\x01\x00\x00\x00\x02\x00\x00\
\x00\x16\x00\x00\x00\x02hi";

fn response() -> Response {
    Response {
        status: 302,
        truncated: false,
        scrubbed: true,
        location: Some(b"/n".to_vec()),
        headers: vec![(b"a".to_vec(), b"c".to_vec()), (b"b".to_vec(), Vec::new())],
        body: b"hi".to_vec(),
    }
}

/// The least reply with code 0.
fn fields() -> Fields {
    Fields(vec![
        (0x0001, vec![0, 0]),
        (0x0010, vec![0, 200]),
        (0x0011, vec![0]),
        (0x0012, vec![0]),
        (0x0016, Vec::new()),
    ])
}

fn send(payload: &[u8]) -> Result<SendReply, DecodeError> {
    read_send_reply(&mut &frame(1, SEND, 1, payload)[..])
}

fn update(payload: &[u8]) -> Result<UpdateReply, DecodeError> {
    read_update_reply(&mut &frame(1, UPDATE, 1, payload)[..])
}

fn broken<T>(rule: FrameRule) -> Result<T, DecodeError> {
    Err(DecodeError::Broken { rule, op_id: 1 })
}

fn failure(code: u16, detail: Option<u16>) -> Vec<u8> {
    let mut payload = field(0x0001, &code.to_be_bytes());
    if let Some(detail) = detail {
        payload.extend(field(0x0002, &detail.to_be_bytes()));
    }
    payload
}

#[test]
fn vectors_decode_and_encode() {
    let mut stream = SEND_VECTOR;
    assert_eq!(read_send_reply(&mut stream), Ok(Ok(response())));
    assert!(stream.is_empty());
    let mut bytes = Vec::new();
    write_send_reply(&mut bytes, &Ok(response())).unwrap();
    assert_eq!(bytes, SEND_VECTOR);

    let mut stream = UPDATE_VECTOR;
    assert_eq!(read_update_reply(&mut stream), Ok(Ok(b"hi".to_vec())));
    assert!(stream.is_empty());
    let mut bytes = Vec::new();
    write_update_reply(&mut bytes, &Ok(b"hi".to_vec())).unwrap();
    assert_eq!(bytes, UPDATE_VECTOR);
}

#[test]
fn each_failure_has_its_code() {
    use UpstreamReason as Reason;
    let common = [
        (Failure::Unscannable, 13, None),
        (Failure::ForbiddenRequest, 12, None),
        (Failure::PrivateAddress, 21, None),
        (Failure::Upstream(Reason::NameResolution), 9, Some(1)),
        (Failure::Upstream(Reason::Connect), 9, Some(2)),
        (Failure::Upstream(Reason::Tls), 9, Some(3)),
        (Failure::Upstream(Reason::Deadline), 9, Some(4)),
        (Failure::Upstream(Reason::ClosedEarly), 9, Some(5)),
        (Failure::Upstream(Reason::Malformed), 9, Some(6)),
        (Failure::Upstream(Reason::HeadTooLarge), 9, Some(7)),
    ];
    for (value, code, detail) in common {
        let payload = failure(code, detail);
        assert_eq!(send(&payload), Ok(Err(value)));
        assert_eq!(update(&payload), Ok(Err(value)));
        let mut bytes = Vec::new();
        write_send_reply(&mut bytes, &Err(value)).unwrap();
        assert_eq!(bytes, frame(1, SEND, 1, &payload));
        let mut bytes = Vec::new();
        write_update_reply(&mut bytes, &Err(value)).unwrap();
        assert_eq!(bytes, frame(1, UPDATE, 1, &payload));
    }
}

#[test]
fn failures_of_one_kind_only_are_refused_in_the_other() {
    assert_eq!(send(&failure(2, None)), Ok(Err(Failure::HostsDiffer)));
    assert_eq!(update(&failure(2, None)), broken(FrameRule::Value));
    let status = Failure::Upstream(UpstreamReason::UnexpectedStatus);
    let body = Failure::Upstream(UpstreamReason::BodyTooLarge);
    for (value, detail) in [(status, 9), (body, 10)] {
        let payload = failure(9, Some(detail));
        assert_eq!(update(&payload), Ok(Err(value)));
        assert_eq!(send(&payload), broken(FrameRule::Value));
        let mut bytes = Vec::new();
        let outcome = write_send_reply(&mut bytes, &Err(value));
        assert_eq!(outcome, Err(WriteError::Rule(FrameRule::Value)));
        assert!(bytes.is_empty());
    }
    let mut bytes = Vec::new();
    let outcome = write_update_reply(&mut bytes, &Err(Failure::HostsDiffer));
    assert_eq!(outcome, Err(WriteError::Rule(FrameRule::Value)));
    assert!(bytes.is_empty());
}

#[test]
fn unknown_codes_and_reasons_are_refused() {
    for code in [1, 3, 8, 10, 11, 14, 20, 22, u16::MAX] {
        assert_eq!(send(&failure(code, None)), broken(FrameRule::Value));
        assert_eq!(update(&failure(code, None)), broken(FrameRule::Value));
    }
    for detail in [0, 8, 11, u16::MAX] {
        assert_eq!(send(&failure(9, Some(detail))), broken(FrameRule::Value));
        assert_eq!(update(&failure(9, Some(detail))), broken(FrameRule::Value));
    }
}

#[test]
fn detail_comes_with_upstream_error_only() {
    assert_eq!(send(&failure(9, None)), broken(FrameRule::MissingField));
    assert_eq!(update(&failure(9, None)), broken(FrameRule::MissingField));
    for code in [12, 13, 21] {
        assert_eq!(
            send(&failure(code, Some(1))),
            broken(FrameRule::ForbiddenField)
        );
        assert_eq!(
            update(&failure(code, Some(1))),
            broken(FrameRule::ForbiddenField)
        );
    }
    let with_detail = fields().set(0x0002, &[0, 1]);
    assert_eq!(
        send(&with_detail.payload()),
        broken(FrameRule::ForbiddenField)
    );
}

#[test]
fn failure_carries_no_other_field() {
    let others: [(u16, &[u8]); 7] = [
        (0x0010, &[0, 200]),
        (0x0011, &[0]),
        (0x0012, &[0]),
        (0x0013, b"/"),
        (0x0014, b"a"),
        (0x0015, b"a"),
        (0x0016, b""),
    ];
    for (tag, value) in others {
        let payload = [failure(12, None), field(tag, value)].concat();
        assert_eq!(
            send(&payload),
            broken(FrameRule::ForbiddenField),
            "{tag:#06x}"
        );
    }
    let payload = [failure(12, None), field(0x0016, b"")].concat();
    assert_eq!(update(&payload), broken(FrameRule::ForbiddenField));
}

#[test]
fn success_needs_its_fields() {
    assert!(send(&fields().payload()).is_ok());
    for tag in [0x0001, 0x0010, 0x0011, 0x0012, 0x0016] {
        let payload = fields().without(tag).payload();
        assert_eq!(
            send(&payload),
            broken(FrameRule::MissingField),
            "{tag:#06x}"
        );
    }
    assert_eq!(update(&failure(0, None)), broken(FrameRule::MissingField));
    assert_eq!(update(b""), broken(FrameRule::MissingField));
    for tag in 0x0010..=0x0015 {
        let payload = [failure(0, None), field(tag, b"a")].concat();
        assert_eq!(update(&payload), broken(FrameRule::UnknownTag));
    }
}

#[test]
fn integers_have_one_size_and_a_range() {
    for (tag, size) in [
        (0x0001, 2),
        (0x0002, 2),
        (0x0010, 2),
        (0x0011, 1),
        (0x0012, 1),
    ] {
        for len in [0, size - 1, size + 1] {
            let payload = fields().set(tag, &vec![0; len]).payload();
            assert_eq!(send(&payload), broken(FrameRule::FieldLength), "{tag:#06x}");
        }
    }
    for status in [200_u16, 205, 207, 999] {
        assert!(send(&fields().set(0x0010, &status.to_be_bytes()).payload()).is_ok());
    }
    for status in [0_u16, 199, 206, 1000] {
        let payload = fields().set(0x0010, &status.to_be_bytes()).payload();
        assert_eq!(send(&payload), broken(FrameRule::Value));
    }
    for tag in [0x0011, 0x0012] {
        assert!(send(&fields().set(tag, &[1]).payload()).is_ok());
        assert_eq!(
            send(&fields().set(tag, &[2]).payload()),
            broken(FrameRule::Value)
        );
    }
}

#[test]
fn location_needs_a_redirect_status() {
    for (status, good) in [(299_u16, false), (300, true), (399, true), (400, false)] {
        let with = fields()
            .set(0x0010, &status.to_be_bytes())
            .set(0x0013, b"/");
        let outcome = send(&with.payload());
        if good {
            assert!(outcome.is_ok());
        } else {
            assert_eq!(outcome, broken(FrameRule::ForbiddenField));
        }
    }
    let redirect = fields().set(0x0010, &302_u16.to_be_bytes());
    assert!(send(&redirect.payload()).is_ok());
    assert!(send(&redirect.set(0x0013, &[b'a'; 8192]).payload()).is_ok());
    for len in [0, 8193] {
        let payload = redirect.set(0x0013, &vec![b'a'; len]).payload();
        assert_eq!(send(&payload), broken(FrameRule::FieldLength));
    }
}

fn with_headers(names: &[usize], values: &[usize]) -> Vec<u8> {
    let mut fields = fields();
    let body = fields.0.pop().unwrap();
    fields
        .0
        .extend(names.iter().map(|len| (0x0014, vec![b'n'; *len])));
    fields
        .0
        .extend(values.iter().map(|len| (0x0015, vec![b'v'; *len])));
    fields.0.push(body);
    fields.payload()
}

#[test]
fn headers_are_counted_and_capped_together() {
    assert!(send(&with_headers(&[1; 100], &[0; 100])).is_ok());
    assert_eq!(
        send(&with_headers(&[1; 101], &[0; 101])),
        broken(FrameRule::Repeated)
    );
    assert_eq!(
        send(&with_headers(&[1; 100], &[0; 101])),
        broken(FrameRule::Repeated)
    );
    assert_eq!(
        send(&with_headers(&[1, 1], &[1])),
        broken(FrameRule::PairCount)
    );
    assert_eq!(
        send(&with_headers(&[1], &[1, 1])),
        broken(FrameRule::PairCount)
    );
    assert_eq!(send(&with_headers(&[], &[1])), broken(FrameRule::PairCount));

    assert_eq!(
        send(&with_headers(&[0], &[0])),
        broken(FrameRule::FieldLength)
    );
    assert_eq!(
        send(&with_headers(&[KIB64 + 1], &[0])),
        broken(FrameRule::FieldLength)
    );
    assert_eq!(
        send(&with_headers(&[1], &[KIB64 + 1])),
        broken(FrameRule::FieldLength)
    );
    assert!(send(&with_headers(&[KIB64], &[0])).is_ok());
    assert!(send(&with_headers(&[1], &[KIB64 - 1])).is_ok());
    assert_eq!(
        send(&with_headers(&[1], &[KIB64])),
        broken(FrameRule::GroupTotal)
    );
    assert_eq!(
        send(&with_headers(&[KIB64, 1], &[0, 0])),
        broken(FrameRule::GroupTotal)
    );
}

#[test]
fn encoder_keeps_the_header_rules() {
    let with = |headers| {
        let mut bytes = Vec::new();
        let outcome = write_send_reply(
            &mut bytes,
            &Ok(Response {
                headers,
                ..response()
            }),
        );
        assert_eq!(bytes.is_empty(), outcome.is_err());
        outcome
    };
    let pair = |name: usize, value: usize| (vec![b'n'; name], vec![b'v'; value]);
    assert_eq!(with(vec![pair(1, 0); 100]), Ok(()));
    assert_eq!(
        with(vec![pair(1, 0); 101]),
        Err(WriteError::Rule(FrameRule::Repeated))
    );
    assert_eq!(
        with(vec![pair(1, KIB64)]),
        Err(WriteError::Rule(FrameRule::GroupTotal))
    );
    let mut bytes = Vec::new();
    let outcome = write_send_reply(
        &mut bytes,
        &Ok(Response {
            status: 200,
            ..response()
        }),
    );
    assert_eq!(outcome, Err(WriteError::Rule(FrameRule::ForbiddenField)));
    assert!(bytes.is_empty());
}

#[test]
fn bodies_have_a_cap() {
    assert!(send(&fields().set(0x0016, &vec![0; MIB]).payload()).is_ok());
    let over = fields().set(0x0016, &vec![0; MIB + 1]).payload();
    assert_eq!(send(&over), broken(FrameRule::FieldLength));
    let body = |len| [failure(0, None), field(0x0016, &vec![0; len])].concat();
    assert!(update(&body(8192)).is_ok());
    assert_eq!(update(&body(8193)), broken(FrameRule::FieldLength));
}

#[test]
fn reply_of_another_job_is_refused() {
    let payload = failure(12, None);
    for kind in [0x0100, 0x0101, 0x0102, UPDATE] {
        let bytes = frame(1, kind, 1, &payload);
        assert_eq!(read_send_reply(&mut &bytes[..]), broken(FrameRule::Kind));
    }
    let bytes = frame(1, SEND, 1, &payload);
    assert_eq!(read_update_reply(&mut &bytes[..]), broken(FrameRule::Kind));
    let bytes = frame(1, SEND, 2, &payload);
    let wrong_id = DecodeError::Broken {
        rule: FrameRule::OpId,
        op_id: 2,
    };
    assert_eq!(read_send_reply(&mut &bytes[..]), Err(wrong_id));
    let bytes = frame(2, SEND, 1, &payload);
    assert_eq!(read_send_reply(&mut &bytes[..]), broken(FrameRule::Proto));
}

#[test]
fn refusal_frame_is_read_with_any_proto() {
    for proto in [0, 1, 2, u16::MAX] {
        for (number, code) in [
            (1, RefusalCode::ClientOutdated),
            (2, RefusalCode::InvalidRequest),
        ] {
            let bytes = frame(proto, 0x8000, 1, &field(0x0001, &[0, number]));
            assert_eq!(
                read_send_reply(&mut &bytes[..]),
                Err(DecodeError::Refused(code))
            );
            assert_eq!(
                read_update_reply(&mut &bytes[..]),
                Err(DecodeError::Refused(code))
            );
        }
    }
    let refused = |bytes: &[u8], rule, op_id| {
        let outcome = read_send_reply(&mut &bytes[..]);
        assert_eq!(outcome, Err(DecodeError::Broken { rule, op_id }));
    };
    for number in [0, 3] {
        let bytes = frame(1, 0x8000, 1, &field(0x0001, &[0, number]));
        refused(&bytes, FrameRule::Value, 1);
    }
    refused(
        &frame(1, 0x8000, 1, &field(0x0001, &[0])),
        FrameRule::Length,
        1,
    );
    refused(
        &frame(1, 0x8000, 1, &field(0x0001, &[0, 0, 1])),
        FrameRule::Length,
        1,
    );
    refused(
        &frame(1, 0x8000, 2, &field(0x0001, &[0, 1])),
        FrameRule::OpId,
        2,
    );
    refused(
        &frame(1, 0x8000, 1, &field(0x0002, &[0, 1])),
        FrameRule::UnknownTag,
        1,
    );
}

#[test]
fn stream_that_ends_early_is_no_broken_rule() {
    for end in 0..SEND_VECTOR.len() {
        let outcome = read_send_reply(&mut &SEND_VECTOR[..end]);
        assert_eq!(
            outcome,
            Err(DecodeError::Stream(std::io::ErrorKind::UnexpectedEof))
        );
    }
}
