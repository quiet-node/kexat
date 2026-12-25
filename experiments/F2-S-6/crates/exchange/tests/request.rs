//! The request writer: the bytes of a good request, and one case for each way to break a rule.

use echo_forms::throwaway;
use exchange::request::{INJECTED_LINE_CAP, Injected, Request};
use jobframe::Failure;

const GOOD: Request<'static> = Request {
    method: b"GET",
    host: b"api.example.com",
    port: 443,
    target: b"/v1/items?limit=2",
    headers: b"",
    injected: None,
    body: None,
};

fn head_of(request: Request<'_>) -> Vec<u8> {
    let checked = request.check().expect("the request keeps every rule");
    let mut head = vec![0; checked.head_len()];
    checked
        .write_head(&mut head)
        .expect("the buffer has the right length");
    head
}

fn is_refused(request: Request<'_>) -> bool {
    matches!(request.check(), Err(Failure::ForbiddenRequest))
}

fn with_injected<'a>(name: &'a [u8], prefix: &'a [u8], value: &'a [u8]) -> Request<'a> {
    Request {
        injected: Some(Injected {
            name,
            prefix,
            value,
        }),
        ..GOOD
    }
}

#[test]
fn the_head_has_exactly_the_recorded_parts_in_order() {
    let value = throwaway(40);
    let head = head_of(Request {
        method: b"POST",
        headers: b"X-Second: b\r\nx-First: a \tb\r\nX-Empty: \r\n",
        body: Some(b"12345"),
        ..with_injected(b"authorization", b"Bearer ", &value)
    });
    let expected = [
        b"POST /v1/items?limit=2 HTTP/1.1\r\nHost: api.example.com\r\nX-Second: b\r\nx-First: a \tb\r\nX-Empty: \r\nauthorization: Bearer ".as_slice(),
        &value,
        b"\r\nContent-Length: 5\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
    ]
    .concat();
    assert!(head == expected);
}

#[test]
fn a_request_without_body_has_no_length_and_an_empty_body_has_length_zero() {
    let tail = b"Accept-Encoding: identity\r\nConnection: close\r\n\r\n";
    let start = b"GET /v1/items?limit=2 HTTP/1.1\r\nHost: api.example.com\r\n";
    assert_eq!(head_of(GOOD), [&start[..], tail].concat());
    let empty = Request {
        body: Some(b""),
        ..GOOD
    };
    assert_eq!(
        head_of(empty),
        [&start[..], b"Content-Length: 0\r\n", tail].concat()
    );
}

#[test]
fn host_carries_a_port_other_than_443() {
    let head = head_of(Request {
        host: b"[2606:4700::1]",
        port: 8443,
        ..GOOD
    });
    let line = b"\r\nHost: [2606:4700::1]:8443\r\n";
    assert!(head.windows(line.len()).any(|part| part == line));
}

#[test]
fn a_short_buffer_is_an_error() {
    let checked = GOOD.check().expect("the request keeps every rule");
    let mut head = vec![0; checked.head_len() - 1];
    assert!(checked.write_head(&mut head).is_err());
}

#[test]
fn a_method_that_is_no_token_is_refused() {
    for method in [
        "",
        "GET ",
        "GE T",
        "GET\r\nX: y",
        "GET\0",
        "G\u{c9}T",
        "(GET)",
    ] {
        let method = method.as_bytes();
        assert!(is_refused(Request { method, ..GOOD }), "{method:?}");
    }
}

#[test]
fn a_host_that_is_no_name_or_address_is_refused() {
    for host in [
        "",
        "a b",
        "a.example\r\nX: y",
        "a.example:443",
        "user@a.example",
        "a.example/x",
        "a%2",
        "[",
        "[]",
        "[::1",
        "::1",
        "[127.0.0.1]",
        "[fe80::1%25en0]",
    ] {
        let host = host.as_bytes();
        assert!(is_refused(Request { host, ..GOOD }), "{host:?}");
    }
}

#[test]
fn a_target_that_breaks_the_path_grammar_is_refused() {
    for target in [
        "",
        "v1",
        "*",
        "?a=b",
        "//evil.example/",
        "https://evil.example/",
        "/a b",
        "/a\tb",
        "/a\r\nX: y",
        "/a\nb",
        "/a\0",
        "/a\\b",
        "/a#b",
        "/a?b#c",
        "/a/../b",
        "/../b",
        "/a?b=/../c",
        "/a%2fb",
        "/a%2Fb/c",
        "/a%",
        "/a%2",
        "/a%zz",
        "/caf\u{e9}",
        "/a\"b",
        "/a<b>",
        "/a?b={}",
        "/a[0]",
    ] {
        let target = target.as_bytes();
        assert!(is_refused(Request { target, ..GOOD }), "{target:?}");
    }
}

/// A server may decode the path once or twice before it resolves dot segments, so each of these can
/// reach another resource than the one the path seems to name.
#[test]
fn a_path_that_a_server_may_read_as_another_one_is_refused() {
    for target in [
        "/.",
        "/..",
        "/a/.",
        "/a/..",
        "/a/..?b=c",
        "/a/./b",
        "/./a",
        "/a/%2e%2e/b",
        "/a/%2E%2E/b",
        "/a/%2e%2E",
        "/a/.%2e/b",
        "/a/%2e./b",
        "/a/%2e/b",
        "/a/..;/b",
        "/a/.;b=c/d",
        "/a/%2e%2e;b/c",
        "/a/..%3b/c",
        "/a/..%3B",
        "/a/..%3fb",
        "/a/%2e%2e%3Fb/c",
        "/a/.%3f",
        "/a/..%23b",
        "/a/.%2e%23/c",
        "/a/b%2f..%2fc",
        "/a/b%2F..",
        "/a/..%2fb",
        "/a/b%2f%2e%2e/c",
        "/a/b%252f..%252fc",
        "/a/b%252F..",
        "/a/b%252f%2e%2e/c",
        "/a/b%252f%2e.%2Fc",
        "/a/b%2f.%2E%252Fc",
        "/a/b/%2e%252fc",
        "/a/..%252fc",
        "/a%252fb",
        "/a%252Fb/c",
        "/a/b%5cc",
        "/a/..%5Cb",
        "/a/%252e%252e/b",
        "/a/b%255cc",
        "/a/b%2500",
        "/a/b%2541",
        "/a/b%25252fc",
        "/a/%25%32%65%25%32%65/b",
        "/a/%252%65%252%65/b",
        "/a/%25%32e/b",
        "/a/b%25%32%66c",
        "/a/b%252%66c",
        "/a/b%25%32fc",
        "/a/b%25%35%63c",
        "/a/b%25%300",
        "/a/b%00",
        "/a/b%00.txt",
        "/a/b%0d%0aX-A:%201",
        "/a/b%09",
        "/a/b%1F",
        "/a/b%7f",
        "/a/%c0%ae%c0%ae/b",
        "/a/b%c0%afc",
        "/a/b%e0%80%af",
        "/a/b%ff",
        "/a/caf%e9",
    ] {
        let target = target.as_bytes();
        assert!(is_refused(Request { target, ..GOOD }), "{target:?}");
    }
}

#[test]
fn a_target_inside_the_path_grammar_is_accepted() {
    for target in [
        "/",
        "/a/b%2Fc",
        "/a?b=c&d=%00",
        "/@me/a:b",
        "/a?u=https://b.example/?x",
        "/a..b/...",
        "/.well-known/a",
        "/a/..b/b../c;d=..",
        "/a//b/",
        "/a/%2F/b",
        "/a/b%252Fc",
        "/a/100%25",
        "/a/100%25/b%25zz",
        "/a/b%25%32",
        "/a/b%252%7a",
        "/a/b%3f../c%23d",
        "/a/caf%C3%A9",
        "/a?b=%2e%2e&c=%5c%0A%252e%ff",
    ] {
        let target = target.as_bytes();
        assert!(Request { target, ..GOOD }.check().is_ok(), "{target:?}");
    }
}

#[test]
fn a_header_line_that_could_split_or_steer_the_request_is_refused() {
    for headers in [
        "X-A: b",
        "X-A: b\n",
        "X-A: b\r",
        "\r\n",
        "X-A: b\r\n\r\n",
        "X-A: b\r\n\r\nGET / HTTP/1.1\r\n",
        "X-A: b\nX-B: c\r\n",
        "X-A: b\rX-B: c\r\n",
        "X-A: b\0c\r\n",
        "X-A: b\x7f\r\n",
        "X-A: caf\u{e9}\r\n",
        "X-A:b\r\n",
        "X-A : b\r\n",
        " X-A: b\r\n",
        "X-A:  b\r\n",
        "X-A: b \r\n",
        "X-A: b\r\n folded\r\n",
        "X A: b\r\n",
        ": b\r\n",
        "X-A\r\n",
    ] {
        let headers = headers.as_bytes();
        assert!(is_refused(Request { headers, ..GOOD }), "{headers:?}");
    }
}

#[test]
fn a_reserved_header_name_is_refused_in_any_case() {
    for name in [
        "Connection",
        "Keep-Alive",
        "Proxy-Connection",
        "Proxy-Authenticate",
        "Proxy-Authorization",
        "TE",
        "Trailer",
        "Trailers",
        "Transfer-Encoding",
        "Upgrade",
        "Authorization",
        "Cookie",
        "Forwarded",
        "Host",
        "Content-Length",
        "Expect",
        "Accept-Encoding",
        "Range",
        "If-Range",
        "Vault-Session",
        "X-Forwarded-For",
        "X-Forwarded-",
    ] {
        for name in [name.to_owned(), name.to_lowercase(), name.to_uppercase()] {
            let line = format!("X-Good: 1\r\n{name}: x\r\n");
            let headers = line.as_bytes();
            assert!(is_refused(Request { headers, ..GOOD }), "{name}");
        }
    }
}

#[test]
fn an_agent_header_with_the_injected_name_is_refused() {
    let value = throwaway(20);
    let request = Request {
        headers: b"x-api-KEY: other\r\n",
        ..with_injected(b"X-Api-Key", b"", &value)
    };
    assert!(is_refused(request));
}

#[test]
fn only_a_listed_or_custom_name_can_be_injected() {
    let value = throwaway(20);
    let longest = format!("X-{}", "a".repeat(48));
    for name in [
        "Authorization",
        "API-Key",
        "apikey",
        "xi-api-key",
        "ocp-apim-subscription-key",
        "X-Api-Key",
        &longest,
    ] {
        let request = with_injected(name.as_bytes(), b"", &value);
        assert!(request.check().is_ok(), "{name}");
    }
    let too_long = format!("{longest}a");
    for name in [
        "",
        "X-",
        "Host",
        "Cookie",
        "Content-Length",
        "Proxy-Authorization",
        "X-Forwarded-For",
        "x-original-url",
        "X-Real-IP",
        "X-A_B",
        "X-A: b\r\nX-C",
        &too_long,
    ] {
        let request = with_injected(name.as_bytes(), b"", &value);
        assert!(is_refused(request), "{name}");
    }
}

#[test]
fn a_prefix_or_value_with_a_forbidden_byte_is_refused() {
    let value = throwaway(20);
    for prefix in ["Bearer\r\nX: ", "Bearer\t", " Bearer ", "caf\u{e9} ", "\0"] {
        let request = with_injected(b"Authorization", prefix.as_bytes(), &value);
        assert!(is_refused(request), "{prefix:?}");
    }
    let long = [b'a'; 33];
    assert!(is_refused(with_injected(b"Authorization", &long, &value)));
    assert!(is_refused(with_injected(b"Authorization", b"Bearer ", b"")));
    for byte in [b'\r', b'\n', 0, 0x1f, 0x7f, 0x80, 0xff] {
        let bad = [&value[..], &[byte], &value].concat();
        assert!(
            is_refused(with_injected(b"Authorization", b"Bearer ", &bad)),
            "byte {byte:#04x}"
        );
    }
    let ends_in_space = [&value[..], b" "].concat();
    assert!(is_refused(with_injected(
        b"Authorization",
        b"Bearer ",
        &ends_in_space
    )));
}

#[test]
fn the_injected_line_is_accepted_at_its_cap_and_refused_one_byte_over() {
    let fixed = b"Authorization: Bearer \r\n".len();
    let value = throwaway(INJECTED_LINE_CAP - fixed + 1);
    let at_cap = with_injected(b"Authorization", b"Bearer ", &value[1..]);
    assert!(at_cap.check().is_ok());
    assert!(is_refused(with_injected(
        b"Authorization",
        b"Bearer ",
        &value
    )));
}
