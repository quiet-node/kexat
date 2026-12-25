//! The jobs that the core sends, and the `ready` frame that comes before them.

use std::io::{Read, Write};

use spike_sys::SecretBuffer;

use crate::wire::{
    DecodeError, Field, FrameRule, FrameWriter, Kind, Shape, Values, WriteError, read_request,
};

const RECORDED_HOST: u16 = 0x0010;
const REQUEST_HOST: u16 = 0x0011;
const PORT: u16 = 0x0012;
const RECORDED_PRIVATE: u16 = 0x0013;
const METHOD: u16 = 0x0014;
const PATH: u16 = 0x0015;
const HEADERS: u16 = 0x0016;
const INJECTED_NAME: u16 = 0x0017;
const INJECTED_PREFIX: u16 = 0x0018;
const SECRET: u16 = 0x0019;
const BODY: u16 = 0x001a;
const TOTAL_TIME: u16 = 0x001b;
const IDLE_LIMIT: u16 = 0x001c;
const RESPONSE_CAP: u16 = 0x001d;

const SEND_RESPONSE_CAP: u32 = 1024 * 1024;
const UPDATE_RESPONSE_CAP: u32 = 8 * 1024;

const REQUEST_HOST_FIELD: Field = Field::new(REQUEST_HOST, 1, 253, Shape::Ascii);
const PORT_FIELD: Field = Field::number(PORT, 2, |port| port >= 1);
const PATH_FIELD: Field = Field::new(PATH, 1, 8192, Shape::Bytes);
const TOTAL_TIME_FIELD: Field = Field::number(TOTAL_TIME, 4, |ms| (1..=55_000).contains(&ms));
const IDLE_LIMIT_FIELD: Field = Field::number(IDLE_LIMIT, 4, |ms| (1..=20_000).contains(&ms));

const SEND: Kind = Kind {
    number: 0x0100,
    cap: (1024 + 128) * 1024,
    fields: &[
        Field::new(RECORDED_HOST, 1, 253, Shape::Ascii),
        REQUEST_HOST_FIELD,
        PORT_FIELD,
        Field::number(RECORDED_PRIVATE, 1, |flag| flag <= 1),
        Field::new(METHOD, 1, 32, Shape::Ascii),
        PATH_FIELD,
        Field::new(HEADERS, 0, 32 * 1024, Shape::Bytes),
        Field::new(INJECTED_NAME, 1, 64, Shape::Bytes),
        Field::new(INJECTED_PREFIX, 0, 64, Shape::Bytes),
        Field::new(SECRET, 1, 64 * 1024, Shape::Secret),
        Field::new(BODY, 0, 1024 * 1024, Shape::Bytes),
        TOTAL_TIME_FIELD,
        IDLE_LIMIT_FIELD,
        Field::number(RESPONSE_CAP, 4, |cap| cap == SEND_RESPONSE_CAP),
    ],
};

const UPDATE_CHECK: Kind = Kind {
    number: 0x0101,
    cap: 16 * 1024,
    fields: &[
        REQUEST_HOST_FIELD,
        PORT_FIELD,
        PATH_FIELD,
        TOTAL_TIME_FIELD,
        IDLE_LIMIT_FIELD,
        Field::number(RESPONSE_CAP, 4, |cap| cap == UPDATE_RESPONSE_CAP),
    ],
};

/// The courier sends this frame before the core sends the job. It is not a frame of ADR 0060: only
/// this experiment uses it, to give the core a write by the courier's own process before it reads
/// the audit token of the connection.
const READY: Kind = Kind {
    number: 0x0102,
    cap: 0,
    fields: &[],
};

/// The time limits of a job. The response cap has one legal value for each kind, so it is no field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    /// Total time left when the core writes the job, 1 to 55,000 ms.
    pub total_ms: u32,
    /// Longest time without a byte from the server, 1 to 20,000 ms.
    pub idle_ms: u32,
}

/// A request with a secret value. It has no `Debug`, because it holds the value.
pub struct SendJob {
    /// The host in the record.
    pub recorded_host: Vec<u8>,
    /// The host in the agent's request. The exchange module compares the two.
    pub request_host: Vec<u8>,
    /// The port in the record, not 0.
    pub port: u16,
    /// The record allows a private address.
    pub recorded_private: bool,
    /// The request method.
    pub method: Vec<u8>,
    /// Path and query.
    pub path: Vec<u8>,
    /// Header lines of the agent, each with its CRLF.
    pub headers: Vec<u8>,
    /// Name of the header that carries the secret value.
    pub injected_name: Vec<u8>,
    /// Text before the secret value in that header.
    pub injected_prefix: Vec<u8>,
    /// The secret value.
    pub secret: SecretBuffer,
    /// The request body. `None` means no body, an empty value means an empty body.
    pub body: Option<Vec<u8>>,
    /// The time limits.
    pub limits: Limits,
}

/// The update check. It carries no secret and no header.
pub struct UpdateJob {
    /// The host.
    pub host: Vec<u8>,
    /// The port, not 0.
    pub port: u16,
    /// Path and query.
    pub path: Vec<u8>,
    /// The time limits.
    pub limits: Limits,
}

/// One job for the courier.
pub enum Job {
    /// Kind `send`.
    Send(SendJob),
    /// Kind `update_check`.
    UpdateCheck(UpdateJob),
}

/// Reads the one job of a connection. The secret value goes straight into its own buffer.
///
/// # Errors
///
/// Returns the first error in the decoder order of ADR 0060 section 1. [`DecodeError::refusal`]
/// says whether a refusal frame answers it.
pub fn read_job(stream: &mut impl Read) -> Result<Job, DecodeError> {
    read_request(stream, &[&SEND, &UPDATE_CHECK], |kind, values| {
        if kind == SEND.number {
            send_job(values)
        } else {
            update_job(values)
        }
    })
}

fn limits(values: &mut Values) -> Result<Limits, FrameRule> {
    values.require(RESPONSE_CAP)?;
    Ok(Limits {
        total_ms: values.require_number(TOTAL_TIME)?,
        idle_ms: values.require_number(IDLE_LIMIT)?,
    })
}

fn send_job(values: &mut Values) -> Result<Job, FrameRule> {
    Ok(Job::Send(SendJob {
        recorded_host: values.require(RECORDED_HOST)?,
        request_host: values.require(REQUEST_HOST)?,
        port: values.require_short(PORT)?,
        recorded_private: values.require_flag(RECORDED_PRIVATE)?,
        method: values.require(METHOD)?,
        path: values.require(PATH)?,
        headers: values.require(HEADERS)?,
        injected_name: values.require(INJECTED_NAME)?,
        injected_prefix: values.require(INJECTED_PREFIX)?,
        secret: values.require_secret()?,
        body: values.take(BODY),
        limits: limits(values)?,
    }))
}

fn update_job(values: &mut Values) -> Result<Job, FrameRule> {
    Ok(Job::UpdateCheck(UpdateJob {
        host: values.require(REQUEST_HOST)?,
        port: values.require_short(PORT)?,
        path: values.require(PATH)?,
        limits: limits(values)?,
    }))
}

/// Writes one job. The secret value goes from its buffer straight to the stream.
///
/// # Errors
///
/// Returns [`WriteError::InjectedHeader`] or [`WriteError::Rule`], with nothing written, for a job
/// that the decoder would refuse, and [`WriteError::Stream`] when the stream fails.
pub fn write_job(stream: &mut impl Write, job: &Job) -> Result<(), WriteError> {
    match job {
        Job::Send(job) => write_send(stream, job),
        Job::UpdateCheck(job) => write_update(stream, job),
    }
}

fn write_limits(
    frame: &mut FrameWriter<'_>,
    limits: Limits,
    response_cap: u32,
) -> Result<(), FrameRule> {
    frame.field(TOTAL_TIME, &limits.total_ms.to_be_bytes())?;
    frame.field(IDLE_LIMIT, &limits.idle_ms.to_be_bytes())?;
    frame.field(RESPONSE_CAP, &response_cap.to_be_bytes())
}

fn write_send(stream: &mut impl Write, job: &SendJob) -> Result<(), WriteError> {
    let mut frame = FrameWriter::new(&SEND);
    frame.field(RECORDED_HOST, &job.recorded_host)?;
    frame.field(REQUEST_HOST, &job.request_host)?;
    frame.field(PORT, &job.port.to_be_bytes())?;
    frame.field(RECORDED_PRIVATE, &[u8::from(job.recorded_private)])?;
    frame.field(METHOD, &job.method)?;
    frame.field(PATH, &job.path)?;
    frame.field(HEADERS, &job.headers)?;
    // Both fields hold any bytes, so their length is the only rule that can break here.
    frame
        .field(INJECTED_NAME, &job.injected_name)
        .map_err(|_| WriteError::InjectedHeader)?;
    frame
        .field(INJECTED_PREFIX, &job.injected_prefix)
        .map_err(|_| WriteError::InjectedHeader)?;
    frame.secret(SECRET, &job.secret)?;
    if let Some(body) = &job.body {
        frame.field(BODY, body)?;
    }
    write_limits(&mut frame, job.limits, SEND_RESPONSE_CAP)?;
    frame.write(stream)
}

fn write_update(stream: &mut impl Write, job: &UpdateJob) -> Result<(), WriteError> {
    let mut frame = FrameWriter::new(&UPDATE_CHECK);
    frame.field(REQUEST_HOST, &job.host)?;
    frame.field(PORT, &job.port.to_be_bytes())?;
    frame.field(PATH, &job.path)?;
    write_limits(&mut frame, job.limits, UPDATE_RESPONSE_CAP)?;
    frame.write(stream)
}

/// Writes the `ready` frame of the courier.
///
/// # Errors
///
/// Returns [`WriteError::Stream`] when the stream fails or passes its deadline.
pub fn write_ready(stream: &mut impl Write) -> Result<(), WriteError> {
    FrameWriter::new(&READY).write(stream)
}

/// Reads the `ready` frame. Any other frame, a refusal frame included, is an error.
///
/// # Errors
///
/// Returns the first error in the decoder order. The core then sends no job and closes.
pub fn read_ready(stream: &mut impl Read) -> Result<(), DecodeError> {
    read_request(stream, &[&READY], |_, _| Ok(()))
}
