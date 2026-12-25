//! The response decoder of ADR 0057: a push decoder that takes the bytes in any split.
//!
//! It holds no socket, so the caller can feed it under the lock of the shared state. Every input
//! gives a value or a typed error, and each cap is checked before the bytes are stored.

use jobframe::{Failure, UpstreamReason};

use crate::request::is_token;

/// Cap of the status lines and header fields of the final and all interim responses together.
pub const HEAD_CAP: usize = 64 * 1024;
/// Cap of one status line, its CRLF included.
pub const STATUS_LINE_CAP: usize = 1024;
/// Cap of the number of header fields in one response.
pub const FIELD_COUNT_CAP: usize = 100;
/// Cap of the number of interim responses.
pub const INTERIM_CAP: usize = 5;
/// Cap of one chunk-size line, its extensions and CRLF included.
pub const CHUNK_LINE_CAP: usize = 1024;
/// Cap of the trailer section, its last CRLF included.
pub const TRAILER_CAP: usize = 16 * 1024;
/// Cap of the body of a `send` reply, chunk framing included.
pub const SEND_BODY_CAP: usize = 1024 * 1024;
/// Cap of the body of an update check, chunk framing included.
pub const UPDATE_BODY_CAP: usize = 8 * 1024;

const MALFORMED: Failure = Failure::Upstream(UpstreamReason::Malformed);
const HEAD_TOO_LARGE: Failure = Failure::Upstream(UpstreamReason::HeadTooLarge);

const CRLF: &[u8] = b"\r\n";
/// Hex digits that fit a `u64`.
const CHUNK_DIGITS: usize = 16;

/// Name and value of a header field.
pub type Header = (Vec<u8>, Vec<u8>);

/// Which rules apply to the reply.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A `send` job. A body that reaches its cap is cut there.
    Send {
        /// The request method is `HEAD`, so the response has no body.
        head_request: bool,
    },
    /// An update check. Only status 200 is accepted, and a body over its cap is an error.
    UpdateCheck,
}

/// What the caller does next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Progress {
    /// Feed more bytes.
    More,
    /// The response is complete or was cut. Read nothing more and close the connection.
    Done,
}

/// A decoded response, before the scrub.
#[derive(PartialEq, Eq)]
pub struct Decoded {
    /// The final status, 200 to 999.
    pub status: u16,
    /// The header fields in the order received. Trailer fields are not in it.
    pub headers: Vec<Header>,
    /// The body without chunk framing.
    pub body: Vec<u8>,
    /// The body reached the cap of a `send` job, so its end was not read.
    pub cut: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    StatusLine,
    Fields,
    Sized { left: u64 },
    ChunkSize,
    Chunk { left: u64 },
    ChunkEnd,
    Trailers,
    UntilClose,
    Done,
}

/// The state of one response.
pub struct Decoder {
    kind: Kind,
    step: Step,
    /// The current line, up to and with its CRLF.
    line: Vec<u8>,
    head_len: usize,
    trailer_len: usize,
    /// Body bytes with framing.
    body_len: usize,
    interim_count: usize,
    is_http_1_0: bool,
    status: u16,
    headers: Vec<Header>,
    body: Vec<u8>,
    cut: bool,
}

impl Decoder {
    /// Starts at the first byte of the connection.
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            step: Step::StatusLine,
            line: Vec::new(),
            head_len: 0,
            trailer_len: 0,
            body_len: 0,
            interim_count: 0,
            is_http_1_0: false,
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
            cut: false,
        }
    }

    /// Decodes `bytes`. Bytes after the end of the response are not looked at.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unscannable`] for a coded or partial body, and [`Failure::Upstream`] for
    /// a response that breaks a framing rule or a cap. The decoder must not be used after an error.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Progress, Failure> {
        let mut rest = bytes;
        while self.step != Step::Done && !rest.is_empty() {
            let used = if self.is_in_body() {
                self.feed_body(rest)?
            } else {
                self.feed_line(rest)?
            };
            rest = rest.get(used..).unwrap_or_default();
        }
        Ok(if self.step == Step::Done {
            Progress::Done
        } else {
            Progress::More
        })
    }

    /// Takes the end of the connection. `clean` says that the stream itself reported its end: a TLS
    /// `close_notify`, or the end of a plain TCP stream in the build without TLS.
    ///
    /// # Errors
    ///
    /// Returns [`UpstreamReason::ClosedEarly`] unless the response was complete.
    pub fn finish(self, clean: bool) -> Result<Decoded, Failure> {
        if self.step == Step::Done || (clean && self.step == Step::UntilClose) {
            Ok(Decoded {
                status: self.status,
                headers: self.headers,
                body: self.body,
                cut: self.cut,
            })
        } else {
            Err(Failure::Upstream(UpstreamReason::ClosedEarly))
        }
    }

    fn is_in_body(&self) -> bool {
        matches!(
            self.step,
            Step::Sized { .. }
                | Step::ChunkSize
                | Step::Chunk { .. }
                | Step::ChunkEnd
                | Step::UntilClose
        )
    }

    /// Takes at most the bytes that the body cap still allows. Returns how many it took.
    fn feed_body(&mut self, bytes: &[u8]) -> Result<usize, Failure> {
        let cap = self.body_cap();
        let room = cap.saturating_sub(self.body_len);
        if room == 0 {
            return Err(Failure::Upstream(UpstreamReason::BodyTooLarge));
        }
        let allowed = bytes.get(..room).unwrap_or(bytes);
        let used = match self.step {
            Step::Sized { left } => {
                let (used, left) = self.take_body(allowed, left);
                self.step = if left == 0 {
                    Step::Done
                } else {
                    Step::Sized { left }
                };
                used
            }
            Step::Chunk { left } => {
                let (used, left) = self.take_body(allowed, left);
                self.step = if left == 0 {
                    Step::ChunkEnd
                } else {
                    Step::Chunk { left }
                };
                used
            }
            Step::UntilClose => {
                self.body.extend_from_slice(allowed);
                allowed.len()
            }
            _ => self.feed_line(allowed)?,
        };
        self.body_len = self.body_len.saturating_add(used);
        // A `send` body is cut at the cap even when it ends exactly there (PRD OQ-112).
        if self.body_len == cap && matches!(self.kind, Kind::Send { .. }) {
            self.cut = true;
            self.step = Step::Done;
        }
        Ok(used)
    }

    fn body_cap(&self) -> usize {
        match self.kind {
            Kind::Send { .. } => SEND_BODY_CAP,
            Kind::UpdateCheck => UPDATE_BODY_CAP,
        }
    }

    /// Stores at most `left` bytes. Returns how many it took and how many are still to come.
    fn take_body(&mut self, bytes: &[u8], left: u64) -> (usize, u64) {
        let now = usize::try_from(left)
            .ok()
            .and_then(|left| bytes.get(..left))
            .unwrap_or(bytes);
        self.body.extend_from_slice(now);
        let taken = u64::try_from(now.len()).unwrap_or(u64::MAX);
        (now.len(), left.saturating_sub(taken))
    }

    /// Collects one line and handles it once its LF is there. Returns how many bytes it took.
    fn feed_line(&mut self, bytes: &[u8]) -> Result<usize, Failure> {
        let head_room = HEAD_CAP.saturating_sub(self.head_len);
        let (cap, over_cap) = match self.step {
            Step::StatusLine => (head_room.min(STATUS_LINE_CAP), HEAD_TOO_LARGE),
            Step::ChunkSize => (CHUNK_LINE_CAP, MALFORMED),
            Step::ChunkEnd => (CRLF.len(), MALFORMED),
            Step::Trailers => (TRAILER_CAP.saturating_sub(self.trailer_len), HEAD_TOO_LARGE),
            _ => (head_room, HEAD_TOO_LARGE),
        };
        let mut pieces = bytes.split_inclusive(|&byte| byte == b'\n');
        let piece = pieces.next().unwrap_or_default();
        if self.line.len().saturating_add(piece.len()) > cap {
            return Err(over_cap);
        }
        self.line.extend_from_slice(piece);
        if piece.ends_with(b"\n") {
            let line = std::mem::take(&mut self.line);
            let text = line.strip_suffix(CRLF).ok_or(MALFORMED)?;
            if text.iter().any(|byte| matches!(byte, b'\r' | 0)) {
                return Err(MALFORMED);
            }
            self.end_line(text, line.len())?;
        }
        Ok(piece.len())
    }

    /// Handles one line. `text` has no CRLF, `len` counts it.
    fn end_line(&mut self, text: &[u8], len: usize) -> Result<(), Failure> {
        match self.step {
            Step::StatusLine => {
                self.head_len = self.head_len.saturating_add(len);
                (self.is_http_1_0, self.status) = parse_status_line(text).ok_or(MALFORMED)?;
                self.step = Step::Fields;
            }
            Step::ChunkSize => {
                self.step = match parse_chunk_size(text).ok_or(MALFORMED)? {
                    0 => Step::Trailers,
                    left => Step::Chunk { left },
                };
            }
            Step::ChunkEnd => {
                if !text.is_empty() {
                    return Err(MALFORMED);
                }
                self.step = Step::ChunkSize;
            }
            Step::Trailers => {
                self.trailer_len = self.trailer_len.saturating_add(len);
                if text.is_empty() {
                    self.step = Step::Done;
                } else {
                    parse_field(text).ok_or(MALFORMED)?;
                }
            }
            _ => {
                self.head_len = self.head_len.saturating_add(len);
                if text.is_empty() {
                    self.end_head()?;
                } else if self.headers.len() == FIELD_COUNT_CAP {
                    return Err(HEAD_TOO_LARGE);
                } else {
                    self.headers.push(parse_field(text).ok_or(MALFORMED)?);
                }
            }
        }
        Ok(())
    }

    fn end_head(&mut self) -> Result<(), Failure> {
        if self.status >= 200 {
            self.step = self.body_step()?;
            // One allocation of the full size, so that growing leaves no copy of the body behind.
            if self.step != Step::Done {
                self.body.reserve_exact(self.body_cap());
            }
            return Ok(());
        }
        if self.status == 101 {
            return Err(MALFORMED);
        }
        if self.interim_count == INTERIM_CAP {
            return Err(HEAD_TOO_LARGE);
        }
        self.interim_count = self.interim_count.saturating_add(1);
        self.headers.clear();
        self.step = Step::StatusLine;
        Ok(())
    }

    /// Decides from the final head how the body is framed.
    fn body_step(&self) -> Result<Step, Failure> {
        let mut length = None;
        let mut chunked = false;
        let mut scannable = self.status != 206;
        for (name, value) in &self.headers {
            if name.eq_ignore_ascii_case(b"Content-Length") {
                let parsed = parse_length(value).ok_or(MALFORMED)?;
                if length.replace(parsed).is_some() {
                    return Err(MALFORMED);
                }
            } else if name.eq_ignore_ascii_case(b"Transfer-Encoding") {
                if chunked || self.is_http_1_0 || value != b"chunked" {
                    return Err(MALFORMED);
                }
                chunked = true;
            } else if name.eq_ignore_ascii_case(b"Content-Encoding") {
                scannable &= value.eq_ignore_ascii_case(b"identity");
            } else if name.eq_ignore_ascii_case(b"Content-Range") {
                scannable = false;
            } else if name.eq_ignore_ascii_case(b"Upgrade") && offers_h2c(value) {
                // An offer alone is refused as well (ADR 0020, F2/S-6).
                return Err(MALFORMED);
            }
        }
        if chunked && length.is_some() {
            return Err(MALFORMED);
        }
        if self.kind == Kind::UpdateCheck && self.status != 200 {
            return Err(Failure::Upstream(UpstreamReason::UnexpectedStatus));
        }
        if !scannable {
            return Err(Failure::Unscannable);
        }
        let head_request = matches!(self.kind, Kind::Send { head_request: true });
        Ok(match length {
            _ if head_request || matches!(self.status, 204 | 304) => Step::Done,
            Some(0) => Step::Done,
            Some(left) => Step::Sized { left },
            None if chunked => Step::ChunkSize,
            None => Step::UntilClose,
        })
    }
}

/// Whether a list of protocols holds cleartext HTTP/2.
fn offers_h2c(value: &[u8]) -> bool {
    value
        .split(|&byte| byte == b',')
        .any(|protocol| protocol.trim_ascii().eq_ignore_ascii_case(b"h2c"))
}

/// Reads the version and the status. The flag says that the version is HTTP/1.0.
fn parse_status_line(text: &[u8]) -> Option<(bool, u16)> {
    let (is_http_1_0, rest) = match text.strip_prefix(b"HTTP/1.1 ") {
        Some(rest) => (false, rest),
        None => (true, text.strip_prefix(b"HTTP/1.0 ")?),
    };
    let (code, reason) = rest.split_at_checked(3)?;
    let reason = reason.strip_prefix(b" ")?;
    let status = u16::try_from(parse_length(code)?).ok()?;
    (is_text(reason) && status >= 100).then_some((is_http_1_0, status))
}

/// Reads `name: value`. A folded line starts with a space or tab, which no name holds.
fn parse_field(text: &[u8]) -> Option<Header> {
    let colon = text.iter().position(|&byte| byte == b':')?;
    let (name, rest) = text.split_at_checked(colon)?;
    let mut value = rest.strip_prefix(b":")?;
    while let [b' ' | b'\t', after @ ..] = value {
        value = after;
    }
    while let [before @ .., b' ' | b'\t'] = value {
        value = before;
    }
    (is_token(name) && is_text(value)).then(|| (name.to_vec(), value.to_vec()))
}

/// Refuses every control character except the tab.
fn is_text(text: &[u8]) -> bool {
    text.iter()
        .all(|byte| matches!(byte, b'\t' | 0x20..=0x7e | 0x80..))
}

/// Reads decimal digits only: no sign, no space, no list.
fn parse_length(text: &[u8]) -> Option<u64> {
    if text.is_empty() {
        return None;
    }
    text.iter().try_fold(0_u64, |value, byte| {
        let digit = byte.is_ascii_digit().then(|| byte.wrapping_sub(b'0'))?;
        value.checked_mul(10)?.checked_add(u64::from(digit))
    })
}

/// Reads the hex size. An extension after `;` is ignored.
fn parse_chunk_size(text: &[u8]) -> Option<u64> {
    let digits = text.split(|&byte| byte == b';').next()?;
    let valid =
        (1..=CHUNK_DIGITS).contains(&digits.len()) && digits.iter().all(u8::is_ascii_hexdigit);
    if !valid {
        return None;
    }
    u64::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
}
