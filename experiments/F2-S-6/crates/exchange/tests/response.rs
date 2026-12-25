//! The response decoder: good responses, hostile ones, and each cap at its value and one over it.
//!
//! Every response is decoded twice, whole and byte by byte, and both runs must agree.

use exchange::response::{
    CHUNK_LINE_CAP, Decoded, Decoder, FIELD_COUNT_CAP, HEAD_CAP, INTERIM_CAP, Kind, Progress,
    SEND_BODY_CAP, STATUS_LINE_CAP, TRAILER_CAP, UPDATE_BODY_CAP,
};
use jobframe::{Failure, UpstreamReason};

const SEND: Kind = Kind::Send {
    head_request: false,
};
const HEAD: Kind = Kind::Send { head_request: true };

const MALFORMED: Failure = Failure::Upstream(UpstreamReason::Malformed);
const HEAD_TOO_LARGE: Failure = Failure::Upstream(UpstreamReason::HeadTooLarge);
const CLOSED_EARLY: Failure = Failure::Upstream(UpstreamReason::ClosedEarly);
const UNEXPECTED_STATUS: Failure = Failure::Upstream(UpstreamReason::UnexpectedStatus);
const BODY_TOO_LARGE: Failure = Failure::Upstream(UpstreamReason::BodyTooLarge);

fn decode_in_parts(
    kind: Kind,
    response: &[u8],
    part_len: usize,
    clean: bool,
) -> Result<Decoded, Failure> {
    let mut decoder = Decoder::new(kind);
    for part in response.chunks(part_len) {
        if decoder.feed(part)? == Progress::Done {
            break;
        }
    }
    decoder.finish(clean)
}

fn decode(kind: Kind, response: &[u8], clean: bool) -> Result<Decoded, Failure> {
    let whole = decode_in_parts(kind, response, response.len().max(1), clean);
    let bytes = decode_in_parts(kind, response, 1, clean);
    assert!(whole == bytes, "the split changes the result");
    whole
}

/// Decodes a response that ends with a clean close.
fn send(response: impl AsRef<[u8]>) -> Result<Decoded, Failure> {
    decode(SEND, response.as_ref(), true)
}

fn failure(result: Result<Decoded, Failure>) -> Option<Failure> {
    result.err()
}

fn body_of(response: impl AsRef<[u8]>) -> Vec<u8> {
    send(response).expect("the response is well formed").body
}

#[test]
fn a_sized_body_ends_at_its_length() {
    let decoded =
        send("HTTP/1.1 201 Created\r\nContent-Length: 4\r\nX-A:b\r\nX-B: \t c \r\n\r\nbodymore")
            .expect("the response is well formed");
    assert_eq!(decoded.status, 201);
    assert_eq!(decoded.body, b"body");
    assert!(!decoded.cut);
    let headers = [("Content-Length", "4"), ("X-A", "b"), ("X-B", "c")];
    let headers = headers.map(|(name, value)| (name.into(), value.into()));
    assert_eq!(decoded.headers, headers);
}

#[test]
fn a_chunked_body_is_joined_and_its_trailers_are_dropped() {
    let decoded = send(
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
         3\r\nabc\r\n0A;name=value\r\n0123456789\r\n0\r\nX-Trailer: t\r\n\r\n",
    )
    .expect("the response is well formed");
    assert_eq!(decoded.body, b"abc0123456789");
    assert_eq!(decoded.headers.len(), 1);
}

#[test]
fn a_body_without_length_needs_a_clean_end() {
    let response = b"HTTP/1.1 200 OK\r\n\r\nto the end";
    let clean = decode(SEND, response, true).expect("the response is well formed");
    assert_eq!(clean.body, b"to the end");
    assert_eq!(failure(decode(SEND, response, false)), Some(CLOSED_EARLY));
}

#[test]
fn a_response_without_body_ends_with_its_head() {
    for status in ["204 No Content", "304 Not Modified"] {
        let response = format!("HTTP/1.1 {status}\r\nContent-Length: 5\r\n\r\nabcde");
        assert!(body_of(response).is_empty());
    }
    let response = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n";
    let decoded = decode(HEAD, response, false).expect("a HEAD response has no body");
    assert!(decoded.body.is_empty());
    assert!(body_of("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").is_empty());
}

#[test]
fn interim_responses_are_skipped_up_to_their_cap() {
    let interim = "HTTP/1.1 103 Early Hints\r\nLink: x\r\n\r\n";
    let last = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
    let at_cap = send(interim.repeat(INTERIM_CAP) + last).expect("the response is well formed");
    assert_eq!((at_cap.status, at_cap.headers.len()), (200, 1));
    let over = interim.repeat(INTERIM_CAP + 1) + last;
    assert_eq!(failure(send(over)), Some(HEAD_TOO_LARGE));
}

#[test]
fn an_upgrade_is_refused() {
    assert_eq!(
        failure(send(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: h2c\r\n\r\n"
        )),
        Some(MALFORMED)
    );
    assert_eq!(
        failure(send(b"\0\0\x12\x04\0\0\0\0\0\r\n")),
        Some(MALFORMED)
    );
    let response =
        |value: &str| format!("HTTP/1.1 200 OK\r\nUpgrade: {value}\r\nContent-Length: 0\r\n\r\n");
    for value in ["h2c", "H2C", "h2, h2c", "websocket ,\th2c"] {
        assert_eq!(failure(send(response(value))), Some(MALFORMED), "{value:?}");
    }
    for value in ["h2", "h2cx", "websocket"] {
        assert_eq!(failure(send(response(value))), None, "{value:?}");
    }
}

#[test]
fn a_faulty_status_line_is_refused() {
    for line in [
        "",
        " HTTP/1.1 200 OK",
        "HTTP/1.1  200 OK",
        "HTTP/1.1 200",
        "HTTP/1.1 20 OK",
        "HTTP/1.1 2000 OK",
        "HTTP/1.1 099 OK",
        "HTTP/1.1 +20 OK",
        "HTTP/1.1 2x0 OK",
        "HTTP/2 200 OK",
        "HTTP/1.2 200 OK",
        "http/1.1 200 OK",
        "ICY 200 OK",
        "HTTP/1.1 200 O\x01K",
        "HTTP/1.1 200 O\rK",
        "HTTP/1.1 200 O\0K",
    ] {
        let response = format!("{line}\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(failure(send(response)), Some(MALFORMED), "{line:?}");
    }
    assert_eq!(
        failure(send("HTTP/1.1 200 OK\nContent-Length: 0\r\n\r\n")),
        Some(MALFORMED)
    );
}

#[test]
fn a_faulty_header_field_is_refused() {
    for field in [
        "X-A",
        ": b",
        "X A: b",
        "X-A : b",
        " X-A: b",
        "\tfolded",
        "X-A: b\rc",
        "X-A: b\0c",
        "X-A: b\x01c",
        "X-A: b\x7fc",
    ] {
        let response = format!("HTTP/1.1 200 OK\r\n{field}\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(failure(send(response)), Some(MALFORMED), "{field:?}");
    }
    assert_eq!(
        failure(send("HTTP/1.1 200 OK\r\nX-A: b\nContent-Length: 0\r\n\r\n")),
        Some(MALFORMED)
    );
}

#[test]
fn an_unclear_body_length_is_refused() {
    for fields in [
        "Content-Length: 4\r\nContent-Length: 4\r\n",
        "Content-Length: 4\r\nContent-Length: 5\r\n",
        "Content-Length: 4, 4\r\n",
        "Content-Length: +4\r\n",
        "Content-Length: -4\r\n",
        "Content-Length: 0x4\r\n",
        "Content-Length: 4 4\r\n",
        "Content-Length:\r\n",
        "Content-Length: 18446744073709551616\r\n",
        "Content-Length: 4\r\nTransfer-Encoding: chunked\r\n",
        "Transfer-Encoding: chunked\r\nContent-Length: 4\r\n",
        "Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n",
        "Transfer-Encoding: gzip, chunked\r\n",
        "Transfer-Encoding: identity\r\n",
        "Transfer-Encoding: xchunked\r\n",
    ] {
        let response = format!("HTTP/1.1 200 OK\r\n{fields}\r\nabcd");
        assert_eq!(failure(send(response)), Some(MALFORMED), "{fields:?}");
    }
    let old = "HTTP/1.0 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n";
    assert_eq!(failure(send(old)), Some(MALFORMED));
}

#[test]
fn a_faulty_chunk_is_refused() {
    for chunks in [
        "\r\n",
        "g\r\n",
        "-1\r\n",
        "+1\r\na\r\n",
        "0x1\r\na\r\n",
        " 1\r\na\r\n",
        "1\na\r\n",
        "1\r\nab\r\n",
        "1\r\na\n0\r\n\r\n",
        "1\r\na0\r\n\r\n",
        "00000000000000001\r\na\r\n",
        "0\r\nX-A\r\n\r\n",
        "0\r\n folded\r\n\r\n",
    ] {
        let response = format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{chunks}");
        assert_eq!(failure(send(response)), Some(MALFORMED), "{chunks:?}");
    }
}

#[test]
fn a_response_that_stops_early_is_an_error_at_every_byte() {
    for response in [
        &b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nbody"[..],
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nbody\r\n0\r\nX-A: b\r\n\r\n",
    ] {
        for len in 0..response.len() {
            assert_eq!(
                failure(send(&response[..len])),
                Some(CLOSED_EARLY),
                "{len} bytes"
            );
        }
        assert!(send(response).is_ok());
    }
}

#[test]
fn a_coded_or_partial_body_is_refused() {
    for (status, field) in [
        (200, "Content-Encoding: gzip"),
        (200, "content-encoding: identity, br"),
        (200, "Content-Encoding: identity\r\nContent-Encoding: gzip"),
        (200, "Content-Range: bytes 0-3/9"),
        (206, "Content-Range: bytes 0-3/9"),
        (206, "X-A: b"),
    ] {
        let response = format!("HTTP/1.1 {status} OK\r\n{field}\r\nContent-Length: 4\r\n\r\nbody");
        assert_eq!(
            failure(send(response)),
            Some(Failure::Unscannable),
            "{field:?}"
        );
    }
    let identity = "HTTP/1.1 200 OK\r\nContent-Encoding: Identity\r\nContent-Length: 4\r\n\r\nbody";
    assert_eq!(body_of(identity), b"body");
}

#[test]
fn the_status_line_cap_holds() {
    let response = |len: usize| {
        let reason = "a".repeat(len - "HTTP/1.1 200 \r\n".len());
        format!("HTTP/1.1 200 {reason}\r\nContent-Length: 0\r\n\r\n")
    };
    assert!(send(response(STATUS_LINE_CAP)).is_ok());
    assert_eq!(
        failure(send(response(STATUS_LINE_CAP + 1))),
        Some(HEAD_TOO_LARGE)
    );
}

#[test]
fn the_head_cap_counts_interim_responses_too() {
    let interim = "HTTP/1.1 103 Early Hints\r\nLink: x\r\n\r\n";
    let response = |len: usize| {
        let fixed = format!("{interim}HTTP/1.1 200 OK\r\nX-A: \r\nContent-Length: 0\r\n\r\n").len();
        let value = "a".repeat(len - fixed);
        format!("{interim}HTTP/1.1 200 OK\r\nX-A: {value}\r\nContent-Length: 0\r\n\r\n")
    };
    assert!(send(response(HEAD_CAP)).is_ok());
    assert_eq!(failure(send(response(HEAD_CAP + 1))), Some(HEAD_TOO_LARGE));
}

#[test]
fn the_field_count_cap_holds() {
    let response = |count| format!("HTTP/1.1 204 No\r\n{}\r\n", "X-A: b\r\n".repeat(count));
    assert!(send(response(FIELD_COUNT_CAP)).is_ok());
    assert_eq!(
        failure(send(response(FIELD_COUNT_CAP + 1))),
        Some(HEAD_TOO_LARGE)
    );
}

#[test]
fn the_chunk_line_and_trailer_caps_hold() {
    let head = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
    let chunk = |len: usize| {
        let extension = "a".repeat(len - "1;\r\n".len());
        format!("{head}1;{extension}\r\na\r\n0\r\n\r\n")
    };
    assert_eq!(body_of(chunk(CHUNK_LINE_CAP)), b"a");
    assert_eq!(failure(send(chunk(CHUNK_LINE_CAP + 1))), Some(MALFORMED));

    let trailers = |len: usize| {
        let value = "a".repeat(len - "X-A: \r\n\r\n".len());
        format!("{head}0\r\nX-A: {value}\r\n\r\n")
    };
    assert!(send(trailers(TRAILER_CAP)).is_ok());
    assert_eq!(
        failure(send(trailers(TRAILER_CAP + 1))),
        Some(HEAD_TOO_LARGE)
    );
}

#[test]
fn a_send_body_is_cut_at_the_cap_whatever_its_length_form() {
    let body = "a".repeat(SEND_BODY_CAP + 1);
    let framing = "100000\r\n".len();
    for (head, received, cut) in [
        (
            "Content-Length: 1048575\r\n".to_owned(),
            SEND_BODY_CAP - 1,
            false,
        ),
        (
            format!("Content-Length: {SEND_BODY_CAP}\r\n"),
            SEND_BODY_CAP,
            true,
        ),
        (
            format!("Content-Length: {}\r\n", u64::MAX),
            SEND_BODY_CAP,
            true,
        ),
        (String::new(), SEND_BODY_CAP, true),
        (
            "Transfer-Encoding: chunked\r\n\r\n100000".to_owned(),
            SEND_BODY_CAP - framing,
            true,
        ),
    ] {
        let response = format!("HTTP/1.1 200 OK\r\n{head}\r\n{body}");
        let decoded = send(response).expect("the response is well formed");
        assert_eq!(
            (decoded.body.len(), decoded.cut),
            (received, cut),
            "{head:?}"
        );
    }
}

#[test]
fn a_close_delimited_body_one_byte_under_the_cap_is_whole() {
    let body = "a".repeat(SEND_BODY_CAP - 1);
    let decoded = send(format!("HTTP/1.1 200 OK\r\n\r\n{body}")).expect("the response is whole");
    assert_eq!(decoded.body.len(), SEND_BODY_CAP - 1);
    assert!(!decoded.cut);
}

fn update(response: impl AsRef<[u8]>) -> Result<Decoded, Failure> {
    decode(Kind::UpdateCheck, response.as_ref(), true)
}

#[test]
fn an_update_check_accepts_status_200_only() {
    let response = |status| format!("HTTP/1.1 {status} X\r\nContent-Length: 4\r\n\r\nbody");
    assert_eq!(
        update(response(200)).map(|decoded| decoded.body),
        Ok(b"body".to_vec())
    );
    for status in [201, 204, 206, 301, 304, 404, 500] {
        assert_eq!(
            failure(update(response(status))),
            Some(UNEXPECTED_STATUS),
            "{status}"
        );
    }
    let partial = "HTTP/1.1 200 OK\r\nContent-Range: bytes 0-3/9\r\nContent-Length: 4\r\n\r\nbody";
    assert_eq!(failure(update(partial)), Some(Failure::Unscannable));
}

#[test]
fn an_update_body_over_its_cap_is_an_error_and_is_never_cut() {
    let sized = |len: usize| format!("Content-Length: {len}\r\n\r\n{}", "a".repeat(len));
    let to_the_end = |len: usize| format!("\r\n{}", "a".repeat(len));
    let chunked = |len: usize| {
        // The cap counts the chunk framing up to the last chunk line.
        let data = "a".repeat(len - "1ff5\r\n\r\n0\r\n".len());
        format!(
            "Transfer-Encoding: chunked\r\n\r\n{:x}\r\n{data}\r\n0\r\n\r\n",
            data.len()
        )
    };
    let responses: [&dyn Fn(usize) -> String; 3] = [&sized, &to_the_end, &chunked];
    for (form, response) in responses.into_iter().enumerate() {
        let decode = |len| update(format!("HTTP/1.1 200 OK\r\n{}", response(len)));
        let whole = decode(UPDATE_BODY_CAP).expect("the body is at its cap");
        assert!(!whole.cut, "form {form}");
        assert_eq!(
            failure(decode(UPDATE_BODY_CAP + 1)),
            Some(BODY_TOO_LARGE),
            "form {form}"
        );
    }
}
