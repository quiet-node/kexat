//! What reaches the agent: removed headers, the scrub of headers and body, and the cut.

use echo_forms::{FORMS, throwaway};
use exchange::reply::{DROPPED_TAIL, assemble};
use exchange::request::{INJECTED_LINE_CAP, Injected};
use exchange::response::{Decoded, Decoder, Header, Kind, Progress, SEND_BODY_CAP};
use exchange::scrub::Scrubber;
use jobframe::{Failure, Response, UpstreamReason};

const TOO_LARGE: Failure = Failure::Upstream(UpstreamReason::HeadTooLarge);

fn scrubber(value: &[u8]) -> Scrubber {
    Scrubber::new(&Injected {
        name: b"X-Api-Key",
        prefix: b"key ",
        value,
    })
    .expect("the tables fit in locked memory")
}

fn line_of(value: &[u8]) -> Vec<u8> {
    [b"X-Api-Key: key ", value].concat()
}

fn header(name: &[u8], value: &[u8]) -> Header {
    (name.to_vec(), value.to_vec())
}

fn decoded(status: u16, headers: Vec<Header>, body: Vec<u8>) -> Decoded {
    Decoded {
        status,
        headers,
        body,
        cut: false,
    }
}

fn reply(decoded: Decoded, value: &[u8]) -> Response {
    assemble(decoded, &scrubber(value)).expect("the reply keeps every cap")
}

#[test]
fn cookies_and_vault_headers_are_removed() {
    let headers = vec![
        header(b"Date", b"today"),
        header(b"set-cookie", b"a=b"),
        header(b"VAULT-Error", b"denied"),
        header(b"Vault", b"kept"),
    ];
    let reply = reply(decoded(200, headers, b"body".to_vec()), &throwaway(20));
    let kept = [header(b"Date", b"today"), header(b"Vault", b"kept")];
    assert_eq!(reply.headers, kept);
    assert_eq!(reply.body, b"body");
    assert!(!reply.scrubbed && !reply.truncated && reply.location.is_none());
}

#[test]
fn an_echo_in_a_header_value_is_hidden_and_one_in_a_name_removes_the_header() {
    let value: Vec<u8> = throwaway(24)
        .into_iter()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() {
                byte
            } else {
                b'x'
            }
        })
        .collect();
    let headers = vec![
        header(b"X-Echo", &[b"<", &value[..], b">"].concat()),
        header(&value, b"name"),
        header(b"X-Api-Key", &[b"key ", &value[..]].concat()),
    ];
    let reply = reply(decoded(200, headers, Vec::new()), &value);
    assert!(reply.scrubbed);
    assert!(reply.headers == [header(b"X-Echo", b"<[hidden]>")]);
}

#[test]
fn a_location_is_reported_for_a_redirect_only() {
    let headers = || vec![header(b"location", b"https://b.example/")];
    let value = throwaway(20);
    for status in [300, 302, 399] {
        let reply = reply(decoded(status, headers(), Vec::new()), &value);
        assert_eq!(reply.location.as_deref(), Some(&b"https://b.example/"[..]));
    }
    for status in [201, 400] {
        assert!(
            reply(decoded(status, headers(), Vec::new()), &value)
                .location
                .is_none()
        );
    }
}

#[test]
fn an_echo_in_the_location_is_hidden() {
    let value = throwaway(20);
    let target = [b"/next?k=", &value[..]].concat();
    let reply = reply(
        decoded(302, vec![header(b"Location", &target)], Vec::new()),
        &value,
    );
    assert!(reply.location.as_deref() == Some(b"/next?k=[hidden]"));
}

#[test]
fn headers_and_location_are_refused_one_byte_over_their_caps() {
    let value = throwaway(20);
    let result = |status, len| {
        let headers = vec![header(b"Location", &vec![b'a'; len])];
        assemble(decoded(status, headers, Vec::new()), &scrubber(&value))
    };
    assert!(result(302, 8192).is_ok());
    assert!(result(302, 8193).err() == Some(TOO_LARGE));
    assert!(result(200, 64 * 1024).is_ok());
    assert!(result(200, 64 * 1024 + 1).err() == Some(TOO_LARGE));
}

#[test]
fn a_scrub_that_makes_the_body_longer_than_the_cap_cuts_it() {
    // The marker is longer than a value of one byte.
    let mut body = vec![b'.'; SEND_BODY_CAP - 1];
    body[0] = b'q';
    let reply = reply(decoded(200, Vec::new(), body), b"q");
    assert!(reply.truncated && reply.scrubbed);
    assert_eq!(reply.body.len(), SEND_BODY_CAP);
    assert!(reply.body.starts_with(b"[hidden]."));
}

#[test]
fn a_cut_body_loses_its_tail_and_a_complete_one_does_not() {
    let value = throwaway(20);
    let body = vec![b'.'; DROPPED_TAIL + 5];
    let cut = Decoded {
        cut: true,
        ..decoded(200, Vec::new(), body.clone())
    };
    let cut = reply(cut, &value);
    assert!(cut.truncated && !cut.scrubbed);
    assert_eq!(cut.body, b".....");
    let whole = reply(decoded(200, Vec::new(), body.clone()), &value);
    assert!(!whole.truncated && whole.body == body);

    let short = Decoded {
        cut: true,
        ..decoded(200, Vec::new(), b"short".to_vec())
    };
    let short = reply(short, &value);
    assert!(short.truncated && short.body.is_empty());
}

#[test]
fn the_longest_echo_that_the_cap_splits_leaves_nothing() {
    let value = throwaway(INJECTED_LINE_CAP - b"X-Api-Key: key \r\n".len());
    let line = line_of(&value);
    let scrubber = scrubber(&value);
    for form in FORMS {
        let mut echo = form.echo(b"", &line, b"").bytes;
        echo.pop();
        let len = echo.len();
        let body = [vec![b'.'; DROPPED_TAIL], echo].concat();
        let cut = Decoded {
            cut: true,
            ..decoded(200, Vec::new(), body)
        };
        let reply = assemble(cut, &scrubber).expect("the reply keeps every cap");
        assert!(reply.body == vec![b'.'; len], "{form:?}");
    }
}

#[test]
fn an_echo_across_the_start_of_the_tail_leaves_at_most_the_marker() {
    let value = throwaway(16);
    for form in FORMS {
        let echo = form.echo(b"", &value, b"").bytes;
        for before_tail in 1..echo.len() {
            let mut body = [b"..", &echo[..]].concat();
            body.resize(2 + before_tail + DROPPED_TAIL, b'.');
            let cut = Decoded {
                cut: true,
                ..decoded(200, Vec::new(), body)
            };
            let reply = reply(cut, &value);
            assert!(reply.scrubbed);
            assert!(
                reply.body == b"..[hidden]",
                "{form:?} with {before_tail} bytes before the tail"
            );
        }
    }
}

#[test]
fn an_echo_split_at_any_chunk_boundary_is_hidden() {
    let value = throwaway(17);
    for text in [value.clone(), line_of(&value)] {
        for form in FORMS {
            let echo = form.echo(b"\xff", &text, b"\xff");
            for split in 1..echo.bytes.len() {
                let (first, second) = echo.bytes.split_at(split);
                let mut decoder = Decoder::new(Kind::Send {
                    head_request: false,
                });
                let mut progress = Progress::More;
                for part in [
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".as_slice(),
                    format!("{:x}\r\n", first.len()).as_bytes(),
                    first,
                    format!("\r\n{:x}\r\n", second.len()).as_bytes(),
                    second,
                    b"\r\n0\r\n\r\n",
                ] {
                    progress = decoder.feed(part).expect("the response is well formed");
                }
                assert_eq!(progress, Progress::Done);
                let decoded = decoder.finish(true).expect("the response is complete");
                assert!(
                    reply(decoded, &value).body == echo.scrubbed(),
                    "{form:?} split after {split} bytes"
                );
            }
        }
    }
}
