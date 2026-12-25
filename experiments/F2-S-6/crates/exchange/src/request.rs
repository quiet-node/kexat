//! The request writer: checks every part of a job, then writes the request head.
//!
//! The rules are those of ADR 0057 (the request writer, the send-time checks of its amendment of
//! 2026-12-21 and the path refusals of its proposed amendment of 2026-12-25) and of SA 4.9.1. A part
//! that breaks a rule refuses the job. Nothing is repaired,
//! and the error does not say which part or byte broke the rule.

use std::io::{self, Write};

use jobframe::Failure;

/// Longest line of the injected header: name, colon, space, prefix, value and CRLF (ADR 0057).
pub const INJECTED_LINE_CAP: usize = 8192;

const PREFIX_CAP: usize = 32;
const CUSTOM_NAME_CAP: usize = 48;
const DEFAULT_PORT: u16 = 443;

/// The hop-by-hop names of SA 4.9.1.
const HOP_BY_HOP: [&str; 10] = [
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
];

/// Further names that an agent header must not have.
const AGENT_REFUSED: [&str; 9] = [
    "Authorization",
    "Cookie",
    "Forwarded",
    "Host",
    "Content-Length",
    "Expect",
    "Accept-Encoding",
    "Range",
    "If-Range",
];
const AGENT_REFUSED_PREFIXES: [&str; 2] = ["Vault-", "X-Forwarded-"];

/// Names without `X-` that the injected header may have.
const INJECTED_NAMES: [&str; 5] = [
    "Authorization",
    "api-key",
    "apikey",
    "xi-api-key",
    "Ocp-Apim-Subscription-Key",
];
const INJECTED_REFUSED_PREFIXES: [&str; 2] = ["X-Forwarded-", "X-Original-"];
const INJECTED_REFUSED_NAME: &str = "X-Real-IP";

/// The one header that carries the secret value.
#[derive(Clone, Copy)]
pub struct Injected<'a> {
    /// The recorded header name.
    pub name: &'a [u8],
    /// The recorded text before the value.
    pub prefix: &'a [u8],
    /// The secret value, still in its secret buffer.
    pub value: &'a [u8],
}

impl Injected<'_> {
    /// Length of the header line without its CRLF. `None` when it does not fit a `usize`.
    pub(crate) fn line_len(&self) -> Option<usize> {
        self.name
            .len()
            .checked_add(2)?
            .checked_add(self.prefix.len())?
            .checked_add(self.value.len())
    }

    /// The parts of the header line in order, without the CRLF.
    pub(crate) fn line_parts(&self) -> [&[u8]; 4] {
        [self.name, b": ", self.prefix, self.value]
    }

    fn check(&self) -> Result<(), Failure> {
        let fits = self
            .line_len()
            .is_some_and(|len| len <= INJECTED_LINE_CAP - 2);
        let prefix_allowed = self.prefix.len() <= PREFIX_CAP
            && self.prefix.iter().all(|byte| matches!(byte, 0x20..=0x7e));
        let value_allowed = !self.value.is_empty() && is_field_value(&[self.prefix, self.value]);
        require(fits && is_injectable_name(self.name) && prefix_allowed && value_allowed)
    }
}

/// The parts of one request, as they came in the job.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    /// The method.
    pub method: &'a [u8],
    /// The recorded host: a name, or an IPv6 address in brackets.
    pub host: &'a [u8],
    /// The recorded port.
    pub port: u16,
    /// Path and query.
    pub target: &'a [u8],
    /// Header lines of the agent, each with its CRLF.
    pub headers: &'a [u8],
    /// The injected header. An update check has none.
    pub injected: Option<Injected<'a>>,
    /// The body. `None` sends no `Content-Length`, an empty body sends 0.
    pub body: Option<&'a [u8]>,
}

/// A request whose every part passed the checks.
pub struct CheckedRequest<'a>(Request<'a>);

impl<'a> Request<'a> {
    /// Checks every part, before any name is resolved.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::ForbiddenRequest`] when a part breaks a rule.
    pub fn check(self) -> Result<CheckedRequest<'a>, Failure> {
        require(is_token(self.method) && is_host(self.host) && is_target(self.target))?;
        if let Some(injected) = &self.injected {
            injected.check()?;
        }
        let injected_name = self.injected.map(|injected| injected.name);
        let mut rest = self.headers;
        while !rest.is_empty() {
            let (line, after) = split_line(rest).ok_or(Failure::ForbiddenRequest)?;
            check_agent_line(line, injected_name)?;
            rest = after;
        }
        Ok(CheckedRequest(self))
    }
}

impl CheckedRequest<'_> {
    /// Length of the head in bytes.
    ///
    /// The caps of the job fields and of the injected line keep it below 64 KiB.
    pub fn head_len(&self) -> usize {
        let mut len: usize = 0;
        self.for_each_part(|part| len = len.saturating_add(part.len()));
        len
    }

    /// Writes the head into `out`, which has the length that [`Self::head_len`] gives.
    ///
    /// # Errors
    ///
    /// Returns an error of kind `WriteZero` when `out` is too short.
    pub fn write_head(&self, mut out: &mut [u8]) -> io::Result<()> {
        let mut outcome = Ok(());
        self.for_each_part(|part| {
            if outcome.is_ok() {
                outcome = out.write_all(part);
            }
        });
        outcome
    }

    fn for_each_part(&self, mut take: impl FnMut(&[u8])) {
        let Self(request) = self;
        for part in [request.method, b" ", request.target, b" HTTP/1.1\r\nHost: "] {
            take(part);
        }
        take(request.host);
        if request.port != DEFAULT_PORT {
            take(format!(":{}", request.port).as_bytes());
        }
        take(b"\r\n");
        take(request.headers);
        if let Some(injected) = &request.injected {
            injected.line_parts().into_iter().for_each(&mut take);
            take(b"\r\n");
        }
        if let Some(body) = request.body {
            take(format!("Content-Length: {}\r\n", body.len()).as_bytes());
        }
        take(b"Accept-Encoding: identity\r\nConnection: close\r\n\r\n");
    }
}

fn require(holds: bool) -> Result<(), Failure> {
    if holds {
        Ok(())
    } else {
        Err(Failure::ForbiddenRequest)
    }
}

fn check_agent_line(line: &[u8], injected_name: Option<&[u8]>) -> Result<(), Failure> {
    let colon = line.iter().position(|&byte| byte == b':');
    let (name, rest) = colon
        .and_then(|at| line.split_at_checked(at))
        .ok_or(Failure::ForbiddenRequest)?;
    let value = rest.strip_prefix(b": ").ok_or(Failure::ForbiddenRequest)?;
    let is_injected = injected_name.is_some_and(|injected| name.eq_ignore_ascii_case(injected));
    require(
        is_token(name)
            && is_field_value(&[value])
            && !is_injected
            && !is_one_of(name, &HOP_BY_HOP)
            && !is_one_of(name, &AGENT_REFUSED)
            && !has_prefix_of(name, &AGENT_REFUSED_PREFIXES),
    )
}

/// Splits after the first CRLF and drops the CRLF. `None` when there is no CRLF.
fn split_line(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = text.windows(2).position(|pair| pair == b"\r\n")?;
    Some((text.get(..end)?, text.get(end.checked_add(2)?..)?))
}

fn is_one_of(name: &[u8], list: &[&str]) -> bool {
    list.iter()
        .any(|entry| name.eq_ignore_ascii_case(entry.as_bytes()))
}

fn has_prefix_of(name: &[u8], list: &[&str]) -> bool {
    list.iter().any(|entry| {
        name.get(..entry.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(entry.as_bytes()))
    })
}

fn is_injectable_name(name: &[u8]) -> bool {
    let custom = has_prefix_of(name, &["X-"])
        && name.get(2..).is_some_and(|rest| {
            (1..=CUSTOM_NAME_CAP).contains(&rest.len())
                && rest
                    .iter()
                    .all(|&byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
        && !has_prefix_of(name, &INJECTED_REFUSED_PREFIXES)
        && !is_one_of(name, &[INJECTED_REFUSED_NAME]);
    custom || is_one_of(name, &INJECTED_NAMES)
}

/// A token of RFC 9110.
pub(crate) fn is_token(text: &[u8]) -> bool {
    !text.is_empty()
        && text
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(byte))
}

/// Visible ASCII, with a space or tab only between visible characters. `parts` are read as one text.
fn is_field_value(parts: &[&[u8]]) -> bool {
    let bytes = || parts.iter().flat_map(|part| part.iter());
    let is_visible = |byte: Option<&u8>| byte.is_none_or(|byte| matches!(byte, 0x21..=0x7e));
    is_visible(bytes().next())
        && is_visible(bytes().next_back())
        && bytes().all(|byte| matches!(byte, 0x20..=0x7e | b'\t'))
}

/// A registered name of RFC 3986, or an IPv6 address in brackets.
fn is_host(host: &[u8]) -> bool {
    match host.strip_prefix(b"[") {
        Some(rest) => rest
            .strip_suffix(b"]")
            .and_then(|address| std::str::from_utf8(address).ok())
            .is_some_and(|address| address.parse::<std::net::Ipv6Addr>().is_ok()),
        None => !host.is_empty() && is_escaped_text(host, b""),
    }
}

/// The origin form of a request target, with the path grammar that ADR 0057 names.
fn is_target(target: &[u8]) -> bool {
    let question = target.iter().position(|&byte| byte == b'?');
    let (path, query) = target.split_at(question.unwrap_or(target.len()));
    path.starts_with(b"/")
        && !path.starts_with(b"//")
        && is_escaped_text(path, b"/:@")
        && is_escaped_text(query, b"/:@?")
        && !query.windows(4).any(|part| part == b"/../")
        && is_unambiguous_path(path)
}

/// Whether a server that decodes `path`, once or twice, still finds the resource that it names
/// (ADR 0057, amendment of 2026-12-25). The decoded copy serves this check only: the path is
/// sent as it came.
fn is_unambiguous_path(path: &[u8]) -> bool {
    let mut decoded = Vec::with_capacity(path.len());
    let mut in_first_segment = true;
    let mut rest = path;
    while let Some((&byte, after)) = rest.split_first() {
        let Some((octet, after)) = split_octet(rest) else {
            in_first_segment &= byte != b'/' || decoded.is_empty();
            decoded.push(byte);
            rest = after;
            continue;
        };
        // A slash may be encoded twice, in the one spelling `%252f`. No other octet may, and
        // neither may a slash whose own hex digits are encoded.
        let (octet, after) = match split_hex(after) {
            Some((b'/', after)) if octet == b'%' => (b'/', after),
            _ if octet == b'%' && starts_with_hex_once_decoded(after) => return false,
            _ => (octet, after),
        };
        if octet == b'\\' || octet.is_ascii_control() || (octet == b'/' && in_first_segment) {
            return false;
        }
        decoded.push(octet);
        rest = after;
    }
    std::str::from_utf8(&decoded).is_ok_and(|path| !path.split('/').any(is_dot_segment))
}

/// Whether the first two octets of `text`, each plain or percent-encoded, are hex digits.
fn starts_with_hex_once_decoded(text: &[u8]) -> bool {
    let mut rest = text;
    for _ in 0..2 {
        let next =
            split_octet(rest).or_else(|| rest.split_first().map(|(&byte, after)| (byte, after)));
        match next {
            Some((octet, after)) if octet.is_ascii_hexdigit() => rest = after,
            _ => return false,
        }
    }
    true
}

/// `.` or `..`, alone or before parameters, or before a `?` or a `#` that was sent encoded.
fn is_dot_segment(segment: &str) -> bool {
    let name = segment.split([';', '?', '#']).next();
    matches!(name, Some("." | ".."))
}

/// The percent-encoded octet at the start of `text`, and the text after it.
fn split_octet(text: &[u8]) -> Option<(u8, &[u8])> {
    split_hex(text.strip_prefix(b"%")?)
}

/// Unreserved characters, sub-delimiters and percent-encoded octets of RFC 3986, and `extra`.
fn is_escaped_text(text: &[u8], extra: &[u8]) -> bool {
    let mut rest = text;
    while let Some((&byte, after)) = rest.split_first() {
        rest = if let Some((_, after)) = split_octet(rest) {
            after
        } else if byte.is_ascii_alphanumeric()
            || b"-._~!$&'()*+,;=".contains(&byte)
            || extra.contains(&byte)
        {
            after
        } else {
            return false;
        };
    }
    true
}

/// The octet that the two hex digits at the start of `text` stand for, and the text after them.
fn split_hex(text: &[u8]) -> Option<(u8, &[u8])> {
    let [high, low, after @ ..] = text else {
        return None;
    };
    let digit = |&byte| char::from(byte).to_digit(16);
    let octet = digit(high)? * 16 + digit(low)?;
    Some((u8::try_from(octet).ok()?, after))
}
