//! The replies of the courier.

use std::io::{Read, Write};

use crate::wire::{
    DecodeError, Field, FrameRule, FrameWriter, Kind, Shape, TAG_CODE, Values, WriteError,
    read_reply,
};

const DETAIL: u16 = 0x0002;
const STATUS: u16 = 0x0010;
const TRUNCATED: u16 = 0x0011;
const SCRUBBED: u16 = 0x0012;
const LOCATION: u16 = 0x0013;
const HEADER_NAME: u16 = 0x0014;
const HEADER_VALUE: u16 = 0x0015;
const BODY: u16 = 0x0016;

const CODE_OK: u16 = 0;
const CODE_HOSTS_DIFFER: u16 = 2;
const CODE_UPSTREAM: u16 = 9;
const CODE_FORBIDDEN: u16 = 12;
const CODE_UNSCANNABLE: u16 = 13;
const CODE_PRIVATE_ADDRESS: u16 = 21;

const HEADER_COUNT: usize = 100;
const HEADER_TOTAL: usize = 64 * 1024;

const fn header_field(tag: u16, least: usize) -> Field {
    Field {
        count: HEADER_COUNT,
        group_total: Some(HEADER_TOTAL),
        ..Field::new(tag, least, HEADER_TOTAL, Shape::Bytes)
    }
}

const SEND_REPLY: Kind = Kind {
    number: 0x8100,
    cap: (1024 + 128) * 1024,
    fields: &[
        Field::number(TAG_CODE, 2, |code| matches!(code, 0 | 2 | 9 | 12 | 13 | 21)),
        Field::number(DETAIL, 2, |reason| matches!(reason, 1..=7)),
        Field::number(STATUS, 2, |status| matches!(status, 200..=205 | 207..=999)),
        Field::number(TRUNCATED, 1, |flag| flag <= 1),
        Field::number(SCRUBBED, 1, |flag| flag <= 1),
        Field::new(LOCATION, 1, 8192, Shape::Bytes),
        header_field(HEADER_NAME, 1),
        header_field(HEADER_VALUE, 0),
        Field::new(BODY, 0, 1024 * 1024, Shape::Bytes),
    ],
};

const UPDATE_REPLY: Kind = Kind {
    number: 0x8101,
    cap: 16 * 1024,
    fields: &[
        Field::number(TAG_CODE, 2, |code| matches!(code, 0 | 9 | 12 | 13 | 21)),
        Field::number(DETAIL, 2, |reason| matches!(reason, 1..=7 | 9 | 10)),
        Field::new(BODY, 0, 8 * 1024, Shape::Bytes),
    ],
};

/// The reason of an `upstream_error`. The core makes reason 8 itself, so it is not here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpstreamReason {
    /// 1: the name did not resolve.
    NameResolution,
    /// 2: no connection.
    Connect,
    /// 3: the TLS handshake failed.
    Tls,
    /// 4: the idle deadline passed.
    Deadline,
    /// 5: the server closed too early.
    ClosedEarly,
    /// 6: the response is malformed.
    Malformed,
    /// 7: the response head is over a limit.
    HeadTooLarge,
    /// 9: the status is not 200. Only for an update check.
    UnexpectedStatus,
    /// 10: the body is over its cap. Only for an update check.
    BodyTooLarge,
}

impl UpstreamReason {
    fn number(self) -> u16 {
        match self {
            Self::NameResolution => 1,
            Self::Connect => 2,
            Self::Tls => 3,
            Self::Deadline => 4,
            Self::ClosedEarly => 5,
            Self::Malformed => 6,
            Self::HeadTooLarge => 7,
            Self::UnexpectedStatus => 9,
            Self::BodyTooLarge => 10,
        }
    }

    fn from_number(number: u16) -> Result<Self, FrameRule> {
        Ok(match number {
            1 => Self::NameResolution,
            2 => Self::Connect,
            3 => Self::Tls,
            4 => Self::Deadline,
            5 => Self::ClosedEarly,
            6 => Self::Malformed,
            7 => Self::HeadTooLarge,
            9 => Self::UnexpectedStatus,
            10 => Self::BodyTooLarge,
            _ => return Err(FrameRule::Value),
        })
    }
}

/// A reply with a code other than 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    /// `upstream_error` with its reason.
    Upstream(UpstreamReason),
    /// `unscannable_response`.
    Unscannable,
    /// `forbidden_request`.
    ForbiddenRequest,
    /// `invalid_request`: the two hosts differ. Only for a `send` job.
    HostsDiffer,
    /// The private-address refusal.
    PrivateAddress,
}

/// The server's response after the scrub.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Response {
    /// Status, 200 to 999, never 206.
    pub status: u16,
    /// The body was cut.
    pub truncated: bool,
    /// The scrub replaced something.
    pub scrubbed: bool,
    /// The redirect target. Only with a status of 300 to 399.
    pub location: Option<Vec<u8>>,
    /// Header names and values, at most 100 pairs and 64 KiB in all.
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    /// The body, at most 1 MiB.
    pub body: Vec<u8>,
}

/// The reply to a `send` job.
pub type SendReply = Result<Response, Failure>;

/// The reply to an `update_check` job: the raw body, at most 8 KiB, or a failure.
pub type UpdateReply = Result<Vec<u8>, Failure>;

/// Reads the code and the detail, and returns the failure they name, if they name one.
fn read_failure(values: &mut Values) -> Result<Option<Failure>, FrameRule> {
    let code = values.require_short(TAG_CODE)?;
    if code == CODE_UPSTREAM {
        let reason = UpstreamReason::from_number(values.require_short(DETAIL)?)?;
        return Ok(Some(Failure::Upstream(reason)));
    }
    if values.has(DETAIL) {
        return Err(FrameRule::ForbiddenField);
    }
    match code {
        CODE_OK => Ok(None),
        CODE_HOSTS_DIFFER => Ok(Some(Failure::HostsDiffer)),
        CODE_FORBIDDEN => Ok(Some(Failure::ForbiddenRequest)),
        CODE_UNSCANNABLE => Ok(Some(Failure::Unscannable)),
        CODE_PRIVATE_ADDRESS => Ok(Some(Failure::PrivateAddress)),
        _ => Err(FrameRule::Value),
    }
}

/// Refuses a location without a redirect status.
fn check_location(status: u16, present: bool) -> Result<(), FrameRule> {
    if present && !(300..=399).contains(&status) {
        return Err(FrameRule::ForbiddenField);
    }
    Ok(())
}

/// Reads the reply to a `send` job.
///
/// # Errors
///
/// Returns [`DecodeError::Refused`] for a refusal frame, and otherwise the first error in the
/// decoder order of ADR 0060 section 1.
pub fn read_send_reply(stream: &mut impl Read) -> Result<SendReply, DecodeError> {
    read_reply(stream, &SEND_REPLY, |values| {
        if let Some(failure) = read_failure(values)? {
            if SEND_REPLY
                .fields
                .iter()
                .any(|field| field.tag >= STATUS && values.has(field.tag))
            {
                return Err(FrameRule::ForbiddenField);
            }
            return Ok(Err(failure));
        }
        let status = values.require_short(STATUS)?;
        let location = values.take(LOCATION);
        check_location(status, location.is_some())?;
        let names = values.take_all(HEADER_NAME);
        let header_values = values.take_all(HEADER_VALUE);
        if names.len() != header_values.len() {
            return Err(FrameRule::PairCount);
        }
        Ok(Ok(Response {
            status,
            truncated: values.require_flag(TRUNCATED)?,
            scrubbed: values.require_flag(SCRUBBED)?,
            location,
            headers: names.into_iter().zip(header_values).collect(),
            body: values.require(BODY)?,
        }))
    })
}

/// Reads the reply to an `update_check` job.
///
/// # Errors
///
/// As for [`read_send_reply`].
pub fn read_update_reply(stream: &mut impl Read) -> Result<UpdateReply, DecodeError> {
    read_reply(stream, &UPDATE_REPLY, |values| {
        match read_failure(values)? {
            Some(_) if values.has(BODY) => Err(FrameRule::ForbiddenField),
            Some(failure) => Ok(Err(failure)),
            None => values.require(BODY).map(Ok),
        }
    })
}

fn write_failure(
    stream: &mut impl Write,
    kind: &'static Kind,
    failure: Failure,
) -> Result<(), WriteError> {
    let (code, reason) = match failure {
        Failure::Upstream(reason) => (CODE_UPSTREAM, Some(reason)),
        Failure::Unscannable => (CODE_UNSCANNABLE, None),
        Failure::ForbiddenRequest => (CODE_FORBIDDEN, None),
        Failure::HostsDiffer => (CODE_HOSTS_DIFFER, None),
        Failure::PrivateAddress => (CODE_PRIVATE_ADDRESS, None),
    };
    let mut frame = FrameWriter::new(kind);
    frame.field(TAG_CODE, &code.to_be_bytes())?;
    if let Some(reason) = reason {
        frame.field(DETAIL, &reason.number().to_be_bytes())?;
    }
    frame.write(stream)
}

/// Writes the reply to a `send` job.
///
/// # Errors
///
/// Returns [`WriteError::Rule`], with nothing written, for a reply that the core would refuse, and
/// [`WriteError::Stream`] when the stream fails.
pub fn write_send_reply(stream: &mut impl Write, reply: &SendReply) -> Result<(), WriteError> {
    let response = match reply {
        Ok(response) => response,
        Err(failure) => return write_failure(stream, &SEND_REPLY, *failure),
    };
    check_location(response.status, response.location.is_some())?;
    let mut frame = FrameWriter::new(&SEND_REPLY);
    frame.field(TAG_CODE, &CODE_OK.to_be_bytes())?;
    frame.field(STATUS, &response.status.to_be_bytes())?;
    frame.field(TRUNCATED, &[u8::from(response.truncated)])?;
    frame.field(SCRUBBED, &[u8::from(response.scrubbed)])?;
    if let Some(location) = &response.location {
        frame.field(LOCATION, location)?;
    }
    for (name, _) in &response.headers {
        frame.field(HEADER_NAME, name)?;
    }
    for (_, value) in &response.headers {
        frame.field(HEADER_VALUE, value)?;
    }
    frame.field(BODY, &response.body)?;
    frame.write(stream)
}

/// Writes the reply to an `update_check` job.
///
/// # Errors
///
/// As for [`write_send_reply`].
pub fn write_update_reply(stream: &mut impl Write, reply: &UpdateReply) -> Result<(), WriteError> {
    let body = match reply {
        Ok(body) => body,
        Err(failure) => return write_failure(stream, &UPDATE_REPLY, *failure),
    };
    let mut frame = FrameWriter::new(&UPDATE_REPLY);
    frame.field(TAG_CODE, &CODE_OK.to_be_bytes())?;
    frame.field(BODY, body)?;
    frame.write(stream)
}
