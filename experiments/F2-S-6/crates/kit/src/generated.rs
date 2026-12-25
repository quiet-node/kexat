//! The cases that hold control bytes, a value in many spellings or a body at the cap.
//!
//! Their sizes come from the two constants of the `exchange` crate, so a case stays at its limit
//! when a constant changes.

use echo_forms::{Echo, FORMS, Form, throwaway};
use exchange::reply::DROPPED_TAIL;
use exchange::request::INJECTED_LINE_CAP;
use exchange::response::{Header, SEND_BODY_CAP};
use jobframe::Response;

use crate::cases::{Case, Core, End, Expected};
use crate::render::response;
use crate::steps::Step;
use crate::text::escape;

const REFUSAL_EVENTS: &str = "wiped value,reply,exit done";
const REPLY_EVENTS: &str =
    "resolve,connect,wiped head,sent,wiped value,wiped patterns,reply,exit done";
/// Bytes that a case takes away from the end of an echo. The last character of a Base64 form can
/// hold less than one byte, so that the form without it is still a whole one.
const MISSING: usize = 2;
/// Bytes that a server sends after the cap, when the length form lets it.
const AFTER_CAP: usize = 1_000;

/// The fields of a `send` job, apart from its value and its port.
struct Fields {
    target: Vec<u8>,
    headers: Vec<u8>,
    name: Vec<u8>,
    prefix: Vec<u8>,
}

impl Default for Fields {
    fn default() -> Self {
        Self {
            target: b"/".to_vec(),
            headers: Vec::new(),
            name: b"Authorization".to_vec(),
            prefix: b"Bearer ".to_vec(),
        }
    }
}

impl Fields {
    /// The injected header line without its CRLF.
    fn line(&self, value: &[u8]) -> Vec<u8> {
        [&self.name, b": ".as_slice(), &self.prefix, value].concat()
    }

    /// The job in the form of the `job-file` crate: a GET with the longest times to a recorded
    /// private host at 127.0.0.1.
    fn job_text(&self) -> String {
        let host = b"a127-0-0-1.test";
        let fields: [(u16, &[u8]); 9] = [
            (0x10, host),
            (0x11, host),
            (0x13, &[1]),
            (0x14, b"GET"),
            (0x15, &self.target),
            (0x16, &self.headers),
            (0x17, &self.name),
            (0x18, &self.prefix),
            (0x1b, &55_000_u32.to_be_bytes()),
        ];
        let mut text = "0012 @PORT\n0019 @VALUE\n001c 00004e20\n".to_owned();
        for (tag, bytes) in fields {
            let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            text.push_str(&format!("{tag:04x} {hex}\n"));
        }
        text
    }
}

/// Requests that the writer must refuse before it looks a name up. Each one needs the server to see
/// no connection.
pub fn writer() -> Vec<Case> {
    let mut cases = Vec::new();
    let mut refuse = |what: String, fields: Fields, value: Vec<u8>| {
        cases.push(Case {
            id: format!("writer-{}", cases.len() + 101),
            criterion: "3".to_owned(),
            what,
            job: fields.job_text(),
            value,
            server: Some(vec![Step::Hold]),
            core: Core::Read,
            expected: Expected {
                answer: Some((12, 0)),
                connections: 0,
                request: None,
                reply: None,
                end: End::Any,
                events: Some(REFUSAL_EVENTS.to_owned()),
            },
        });
    };
    let value = || throwaway(40);

    for target in [
        "/a b",
        "/a\rb",
        "/a\nb",
        "/a\0b",
        "/a\r\nX-A: 1",
        "https://b.test/",
        "*",
        "//b.test/",
    ] {
        let fields = Fields {
            target: target.into(),
            ..Fields::default()
        };
        refuse(
            format!("target {}", escape(target.as_bytes())),
            fields,
            value(),
        );
    }
    for headers in [
        "X-A\r: 1\r\n",
        "X-A\n: 1\r\n",
        "X-A\0: 1\r\n",
        "X-A: 1\r2\r\n",
        "X-A: 1\n2\r\n",
        "X-A: 1\x002\r\n",
        "X-A: 1\r\n\r\n",
        "X-A: 1",
        "X-A : 1\r\n",
        "Host: b.test\r\n",
        "Content-Length: 1\r\n",
        "Transfer-Encoding: chunked\r\n",
        "Upgrade: h2c\r\n",
    ] {
        let fields = Fields {
            headers: headers.into(),
            ..Fields::default()
        };
        refuse(
            format!("headers {}", escape(headers.as_bytes())),
            fields,
            value(),
        );
    }
    for name in ["X-A\r", "X-A\n", "X-A\0", "X-A:", "X-A\r\nX-B"] {
        let fields = Fields {
            name: name.into(),
            ..Fields::default()
        };
        refuse(
            format!("injected name {}", escape(name.as_bytes())),
            fields,
            value(),
        );
    }
    for bytes in ["\r", "\n", "\0", "\r\nX-A: 1"] {
        let fields = Fields {
            prefix: format!("Key{bytes}").into(),
            ..Fields::default()
        };
        refuse(
            format!("prefix with {}", escape(bytes.as_bytes())),
            fields,
            value(),
        );
        let value = [&throwaway(20), bytes.as_bytes(), &throwaway(20)].concat();
        refuse(
            format!("value with {}", escape(bytes.as_bytes())),
            Fields::default(),
            value,
        );
    }
    let mut longest = longest_value(&Fields::default());
    longest.push(b'a');
    refuse(
        "injected line one byte over its cap".to_owned(),
        Fields::default(),
        longest,
    );
    cases
}

/// The longest value that the injected line of `fields` can hold with its CRLF.
fn longest_value(fields: &Fields) -> Vec<u8> {
    throwaway(INJECTED_LINE_CAP - 2 - fields.line(&[]).len())
}

/// How a server says where its body ends.
#[derive(Clone, Copy, Debug)]
enum Length {
    Announced,
    Chunked,
    Close,
}

const LENGTHS: [Length; 3] = [Length::Announced, Length::Chunked, Length::Close];

impl Length {
    /// A whole reply with `body`, and the header that says its length.
    fn reply(self, body: &[u8]) -> (Vec<u8>, Vec<Header>) {
        let header = match self {
            Self::Announced => Some(("Content-Length", body.len().to_string())),
            Self::Chunked => Some(("Transfer-Encoding", "chunked".to_owned())),
            Self::Close => None,
        };
        let mut bytes = b"HTTP/1.1 200 OK\r\n".to_vec();
        if let Some((name, value)) = &header {
            bytes.extend(format!("{name}: {value}\r\n").as_bytes());
        }
        bytes.extend(b"\r\n");
        match self {
            Self::Chunked => {
                bytes.extend(format!("{:x}\r\n", body.len()).as_bytes());
                bytes.extend(body);
                bytes.extend(b"\r\n0\r\n\r\n");
            }
            Self::Announced | Self::Close => bytes.extend(body),
        }
        let headers = header
            .map(|(name, value)| (name.into(), value.into()))
            .into_iter()
            .collect();
        (bytes, headers)
    }
}

/// Echoes of the value, whole and split by the cap (criterion 6).
pub fn scrub() -> Vec<Case> {
    let mut cases = Vec::new();
    cases.extend(
        FORMS
            .into_iter()
            .zip(101..)
            .map(|(form, number)| whole_echo(number, form)),
    );
    cases.extend(split_echoes());
    cases.extend(guesses_at_the_end());
    cases.push(echo_in_a_header_name());
    cases
}

fn scrub_case(
    number: usize,
    what: String,
    value: Vec<u8>,
    server_sends: Vec<u8>,
    expected: &Response,
) -> Case {
    Case {
        id: format!("scrub-{number}"),
        criterion: "6".to_owned(),
        what,
        job: Fields::default().job_text(),
        value,
        server: Some(vec![Step::ReadHead, Step::Send(server_sends)]),
        core: Core::Read,
        expected: Expected {
            answer: Some((0, 0)),
            connections: 1,
            request: None,
            reply: Some(response(expected)),
            end: End::Any,
            events: Some(REPLY_EVENTS.to_owned()),
        },
    }
}

/// A body with the value and then the whole header line in one form.
fn whole_echo(number: usize, form: Form) -> Case {
    let value = throwaway(40);
    let of_value = form.echo(b"<", &value, b">");
    let of_line = form.echo(b"<", &Fields::default().line(&value), b">");
    let body = [of_value.bytes.as_slice(), b"\n", &of_line.bytes].concat();
    let (bytes, headers) = Length::Announced.reply(&body);
    let expected = Response {
        status: 200,
        truncated: false,
        scrubbed: true,
        location: None,
        headers,
        body: [of_value.scrubbed(), b"\n".to_vec(), of_line.scrubbed()].concat(),
    };
    scrub_case(
        number,
        format!("whole echo, {form:?}"),
        value,
        bytes,
        &expected,
    )
}

/// Bodies whose cap falls into an echo of the header line, and the same bodies with a guess of the
/// same length that matches nothing. Every one must give the same reply.
fn split_echoes() -> Vec<Case> {
    let mut cases = Vec::new();
    let mut split = |what: String, value: Vec<u8>, length: Length, before_cap: &[u8]| {
        let dots = vec![b'.'; SEND_BODY_CAP - before_cap.len()];
        let body = [dots.as_slice(), before_cap, &[b'.'; AFTER_CAP]].concat();
        let (bytes, headers) = length.reply(&body);
        let expected = Response {
            status: 200,
            truncated: true,
            scrubbed: false,
            location: None,
            headers,
            body: vec![b'.'; SEND_BODY_CAP - DROPPED_TAIL],
        };
        let what = format!("{what}, {length:?}");
        cases.push(scrub_case(cases.len() + 201, what, value, bytes, &expected));
    };
    let fields = Fields::default();
    for length in LENGTHS {
        for form in FORMS {
            // Only Base64 depends on the place of the echo in its group of three bytes.
            let alignments = if form.is_base64() { 3 } else { 1 };
            for alignment in 0..alignments {
                let value = throwaway(40);
                let echo = form.echo(&b"..."[..alignment], &fields.line(&value), b"");
                let what = format!("cap in an echo, {form:?}, alignment {alignment}");
                split(what, value, length, start_of(&echo));
            }
        }
        let guess = throwaway(60);
        split(
            "cap after a wrong guess".to_owned(),
            throwaway(40),
            length,
            &guess,
        );
        split("cap after dots only".to_owned(), throwaway(40), length, b"");
    }
    for form in [Form::Raw, Form::JsonLower] {
        let value = longest_value(&fields);
        let echo = form.echo(b"", &fields.line(&value), b"");
        let what = format!("cap in an echo of the longest line, {form:?}");
        split(what, value, Length::Announced, start_of(&echo));
    }
    cases
}

/// `echo` without its end.
fn start_of(echo: &Echo) -> &[u8] {
    &echo.bytes[..echo.hidden.end - MISSING]
}

/// A right and a wrong guess of the first half of the value, at the end of a header value and of a
/// body that are not cut. Both must come back unchanged.
fn guesses_at_the_end() -> [Case; 2] {
    let case = |number, what: &str, value: Vec<u8>, guess: &[u8]| {
        let guess = [b"Bearer ", guess].concat();
        let (mut bytes, headers) = Length::Close.reply(&guess);
        let status_line = b"HTTP/1.1 200 OK\r\n";
        let header = [b"X-Guess: ", guess.as_slice(), b"\r\n"].concat();
        bytes.splice(status_line.len()..status_line.len(), header);
        let expected = Response {
            status: 200,
            truncated: false,
            scrubbed: false,
            location: None,
            headers: [headers, vec![(b"X-Guess".to_vec(), guess.clone())]].concat(),
            body: guess,
        };
        scrub_case(number, what.to_owned(), value, bytes, &expected)
    };
    let value = throwaway(40);
    let right = value[..20].to_vec();
    [
        case(301, "right guess at the end", value, &right),
        case(302, "wrong guess at the end", throwaway(40), &throwaway(20)),
    ]
}

/// A header whose name is the value goes away, one whose value holds it is scrubbed.
fn echo_in_a_header_name() -> Case {
    let value: Vec<u8> = throwaway(40)
        .into_iter()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() {
                byte
            } else {
                b'x'
            }
        })
        .collect();
    let bytes = [
        b"HTTP/1.1 200 OK\r\nX-Echo: <",
        value.as_slice(),
        b">\r\n",
        &value,
        b": name\r\n\r\n",
    ]
    .concat();
    let expected = Response {
        status: 200,
        truncated: false,
        scrubbed: true,
        location: None,
        headers: vec![(b"X-Echo".to_vec(), b"<[hidden]>".to_vec())],
        body: Vec::new(),
    };
    scrub_case(
        303,
        "echo in a header value and name".to_owned(),
        value,
        bytes,
        &expected,
    )
}
