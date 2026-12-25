//! The header, the field list and the frame rules that every kind shares (ADR 0060 section 1).

use std::io::{self, Read, Write};

use spike_sys::SecretBuffer;

/// The one protocol version of the courier socket.
const PROTO: u16 = 1;
/// The one operation id of the courier socket.
const OP_ID: u64 = 1;
const HEADER_LEN: usize = 16;
const FIELD_HEADER_LEN: usize = 6;
/// Kind of the refusal frame.
const REFUSAL: u16 = 0x8000;
/// Tag of the code, in the refusal frame and in each reply.
pub(crate) const TAG_CODE: u16 = 0x0001;

/// The code of a refusal frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RefusalCode {
    /// The protocol version is not supported.
    ClientOutdated,
    /// The frame breaks another rule.
    InvalidRequest,
}

impl RefusalCode {
    fn number(self) -> u16 {
        match self {
            Self::ClientOutdated => 1,
            Self::InvalidRequest => 2,
        }
    }
}

/// The frame rule that a frame breaks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FrameRule {
    /// The protocol version is not 1.
    Proto,
    /// The kind is not accepted here.
    Kind,
    /// The payload is over the cap of the kind, or not of its exact length.
    Length,
    /// The operation id is not 1.
    OpId,
    /// The kind has no field with this tag.
    UnknownTag,
    /// A tag is lower than the tag before it.
    TagOrder,
    /// A tag appears more often than allowed.
    Repeated,
    /// A field is under its least length, over its cap or not of the size of its integer.
    FieldLength,
    /// The header names and values are over their common total.
    GroupTotal,
    /// A field runs past the payload.
    PastPayload,
    /// An integer is outside its range, or an ASCII field holds another byte.
    Value,
    /// The numbers of header names and header values differ.
    PairCount,
    /// Another field forbids this field.
    ForbiddenField,
    /// A required field did not arrive.
    MissingField,
    /// Bytes follow the last field.
    TrailingBytes,
}

/// Why no frame was read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecodeError {
    /// The stream ended, failed or passed its deadline. It gets no answer.
    Stream(io::ErrorKind),
    /// No locked memory for the secret value. It gets no answer.
    Memory(io::ErrorKind),
    /// The frame breaks a rule.
    Broken {
        /// The first rule that the frame breaks.
        rule: FrameRule,
        /// The operation id that the frame carries.
        op_id: u64,
    },
    /// The other side answered with a refusal frame. Only the functions that read a reply return it.
    Refused(RefusalCode),
}

impl DecodeError {
    /// The code and operation id of the refusal frame that answers this error, if one does.
    pub fn refusal(&self) -> Option<(RefusalCode, u64)> {
        match *self {
            Self::Broken {
                rule: FrameRule::Proto,
                op_id,
            } => Some((RefusalCode::ClientOutdated, op_id)),
            Self::Broken { op_id, .. } => Some((RefusalCode::InvalidRequest, op_id)),
            Self::Stream(_) | Self::Memory(_) | Self::Refused(_) => None,
        }
    }
}

/// Why a frame was not written in full. Nothing is written unless the error is `Stream`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WriteError {
    /// The injected header name or prefix is outside its frame cap. The call ends as
    /// `forbidden_request` (ADR 0060 section 4).
    InjectedHeader,
    /// The frame would break this rule.
    Rule(FrameRule),
    /// The stream failed or passed its deadline.
    Stream(io::ErrorKind),
}

impl From<FrameRule> for WriteError {
    fn from(rule: FrameRule) -> Self {
        Self::Rule(rule)
    }
}

/// What the bytes of a field are.
#[derive(Clone, Copy)]
pub(crate) enum Shape {
    /// Any bytes.
    Bytes,
    /// Bytes from 0x21 to 0x7E.
    Ascii,
    /// An unsigned integer that passes the check. Its size is the length of the field.
    Number(fn(u32) -> bool),
    /// Bytes that go straight into the secret buffer.
    Secret,
}

/// The rules of a table row that hold for the field alone.
#[derive(Clone, Copy)]
pub(crate) struct Field {
    pub(crate) tag: u16,
    pub(crate) least: usize,
    pub(crate) cap: usize,
    pub(crate) shape: Shape,
    /// How often the tag may appear.
    pub(crate) count: usize,
    /// The common total of all fields that have one. A kind has at most one such group.
    pub(crate) group_total: Option<usize>,
}

impl Field {
    /// A field that appears at most once and belongs to no group.
    pub(crate) const fn new(tag: u16, least: usize, cap: usize, shape: Shape) -> Self {
        Self {
            tag,
            least,
            cap,
            shape,
            count: 1,
            group_total: None,
        }
    }

    /// A field that holds an integer of `size` bytes.
    pub(crate) const fn number(tag: u16, size: usize, check: fn(u32) -> bool) -> Self {
        Self::new(tag, size, size, Shape::Number(check))
    }
}

/// One kind of frame.
pub(crate) struct Kind {
    pub(crate) number: u16,
    pub(crate) cap: usize,
    pub(crate) fields: &'static [Field],
}

const REFUSAL_KIND: Kind = Kind {
    number: REFUSAL,
    cap: 8,
    fields: &[Field::number(TAG_CODE, 2, |code| code == 1 || code == 2)],
};

/// The state of the rules that hold while the fields pass one by one.
struct Order {
    kind: &'static Kind,
    last_tag: Option<u16>,
    seen: usize,
    group: usize,
}

impl Order {
    fn new(kind: &'static Kind) -> Self {
        Self {
            kind,
            last_tag: None,
            seen: 0,
            group: 0,
        }
    }

    /// Checks each rule that the tag and the length settle, and returns the row of the field.
    fn admit(&mut self, tag: u16, len: usize) -> Result<&'static Field, FrameRule> {
        let fields = self.kind.fields;
        let field = fields
            .iter()
            .find(|field| field.tag == tag)
            .ok_or(FrameRule::UnknownTag)?;
        self.seen = match self.last_tag {
            Some(last) if tag < last => return Err(FrameRule::TagOrder),
            Some(last) if tag == last => self.seen.saturating_add(1),
            _ => 1,
        };
        self.last_tag = Some(tag);
        if self.seen > field.count {
            return Err(FrameRule::Repeated);
        }
        if len < field.least || len > field.cap {
            return Err(FrameRule::FieldLength);
        }
        if let Some(total) = field.group_total {
            self.group = self.group.saturating_add(len);
            if self.group > total {
                return Err(FrameRule::GroupTotal);
            }
        }
        Ok(field)
    }
}

/// The integer in `bytes`, or `None` if it has more than 4 bytes.
fn number(bytes: &[u8]) -> Option<u32> {
    let mut wide = [0; 4];
    let start = wide.len().checked_sub(bytes.len())?;
    wide.get_mut(start..)?.copy_from_slice(bytes);
    Some(u32::from_be_bytes(wide))
}

fn check_value(shape: Shape, value: &[u8]) -> Result<(), FrameRule> {
    let good = match shape {
        Shape::Bytes | Shape::Secret => true,
        Shape::Ascii => value.iter().all(|byte| (0x21..=0x7e).contains(byte)),
        Shape::Number(check) => number(value).is_some_and(check),
    };
    if good { Ok(()) } else { Err(FrameRule::Value) }
}

/// The fields of a frame that was read, each checked on its own.
pub(crate) struct Values {
    fields: Vec<(u16, Vec<u8>)>,
    secret: Option<SecretBuffer>,
}

impl Values {
    pub(crate) fn has(&self, tag: u16) -> bool {
        self.fields.iter().any(|(other, _)| *other == tag)
    }

    /// Takes every value of `tag`, in the order of the frame.
    pub(crate) fn take_all(&mut self, tag: u16) -> Vec<Vec<u8>> {
        self.fields
            .extract_if(.., |(other, _)| *other == tag)
            .map(|(_, value)| value)
            .collect()
    }

    pub(crate) fn take(&mut self, tag: u16) -> Option<Vec<u8>> {
        self.take_all(tag).pop()
    }

    pub(crate) fn require(&mut self, tag: u16) -> Result<Vec<u8>, FrameRule> {
        self.take(tag).ok_or(FrameRule::MissingField)
    }

    pub(crate) fn require_number(&mut self, tag: u16) -> Result<u32, FrameRule> {
        number(&self.require(tag)?).ok_or(FrameRule::FieldLength)
    }

    pub(crate) fn require_short(&mut self, tag: u16) -> Result<u16, FrameRule> {
        u16::try_from(self.require_number(tag)?).map_err(|_| FrameRule::Value)
    }

    pub(crate) fn require_flag(&mut self, tag: u16) -> Result<bool, FrameRule> {
        Ok(self.require_number(tag)? == 1)
    }

    pub(crate) fn require_secret(&mut self) -> Result<SecretBuffer, FrameRule> {
        self.secret.take().ok_or(FrameRule::MissingField)
    }
}

fn read_array<const N: usize>(stream: &mut impl Read) -> Result<[u8; N], DecodeError> {
    let mut bytes = [0; N];
    stream
        .read_exact(&mut bytes)
        .map_err(|error| DecodeError::Stream(error.kind()))?;
    Ok(bytes)
}

/// Reads one frame of one of `kinds`, in the decoder order of ADR 0060 section 1.
///
/// `finish` gets the number of the kind and its fields, and checks the rules that depend on more
/// than one field.
pub(crate) fn read_request<T>(
    stream: &mut impl Read,
    kinds: &[&'static Kind],
    finish: impl FnOnce(u16, &mut Values) -> Result<T, FrameRule>,
) -> Result<T, DecodeError> {
    read_frame(stream, kinds, false, finish)
}

/// Reads one reply of `kind`, or a refusal frame in its place.
pub(crate) fn read_reply<T>(
    stream: &mut impl Read,
    kind: &'static Kind,
    finish: impl FnOnce(&mut Values) -> Result<T, FrameRule>,
) -> Result<T, DecodeError> {
    let outcome = read_frame(stream, &[kind, &REFUSAL_KIND], true, |number, values| {
        if number != REFUSAL {
            return finish(values).map(Ok);
        }
        Ok(Err(match values.require_number(TAG_CODE)? {
            1 => RefusalCode::ClientOutdated,
            _ => RefusalCode::InvalidRequest,
        }))
    })?;
    outcome.map_err(DecodeError::Refused)
}

fn read_frame<T>(
    stream: &mut impl Read,
    kinds: &[&'static Kind],
    refusal_with_any_proto: bool,
    finish: impl FnOnce(u16, &mut Values) -> Result<T, FrameRule>,
) -> Result<T, DecodeError> {
    // Steps 1 to 5: the header.
    let header: [u8; HEADER_LEN] = read_array(stream)?;
    let [l0, l1, l2, l3, p0, p1, k0, k1, op_id @ ..] = header;
    let length = u32::from_be_bytes([l0, l1, l2, l3]);
    let proto = u16::from_be_bytes([p0, p1]);
    let number = u16::from_be_bytes([k0, k1]);
    let op_id = u64::from_be_bytes(op_id);
    let broken = |rule| DecodeError::Broken { rule, op_id };

    if proto != PROTO && !(refusal_with_any_proto && number == REFUSAL) {
        return Err(broken(FrameRule::Proto));
    }
    let kind = *kinds
        .iter()
        .find(|kind| kind.number == number)
        .ok_or(broken(FrameRule::Kind))?;
    let mut left = usize::try_from(length).map_err(|_| broken(FrameRule::Length))?;
    if left > kind.cap || (number == REFUSAL && left != kind.cap) {
        return Err(broken(FrameRule::Length));
    }
    if op_id != OP_ID {
        return Err(broken(FrameRule::OpId));
    }

    // Step 6: each field, with every check on its tag and length before its value is read.
    let mut order = Order::new(kind);
    let mut values = Values {
        fields: Vec::new(),
        secret: None,
    };
    while let Some(after_header) = left.checked_sub(FIELD_HEADER_LEN) {
        let [t0, t1, l0, l1, l2, l3] = read_array(stream)?;
        let tag = u16::from_be_bytes([t0, t1]);
        let len = usize::try_from(u32::from_be_bytes([l0, l1, l2, l3]))
            .map_err(|_| broken(FrameRule::FieldLength))?;
        let field = order.admit(tag, len).map_err(broken)?;
        left = after_header
            .checked_sub(len)
            .ok_or(broken(FrameRule::PastPayload))?;
        if let Shape::Secret = field.shape {
            let mut secret =
                SecretBuffer::new(len).map_err(|error| DecodeError::Memory(error.kind()))?;
            stream
                .read_exact(secret.bytes_mut())
                .map_err(|error| DecodeError::Stream(error.kind()))?;
            values.secret = Some(secret);
        } else {
            let mut value = vec![0; len];
            stream
                .read_exact(&mut value)
                .map_err(|error| DecodeError::Stream(error.kind()))?;
            check_value(field.shape, &value).map_err(broken)?;
            values.fields.push((tag, value));
        }
    }

    // Step 7: the rules between fields, the required fields, then the bytes left.
    if left > 0 {
        // Too few bytes for a field. They are read by nobody: the connection closes.
        finish(number, &mut values).map_err(broken)?;
        return Err(broken(FrameRule::TrailingBytes));
    }
    finish(number, &mut values).map_err(broken)
}

/// Builds one frame under the same rules that the decoder checks.
pub(crate) struct FrameWriter<'a> {
    order: Order,
    /// Bytes before the secret value, the header left out.
    head: Vec<u8>,
    secret: Option<&'a SecretBuffer>,
    /// Bytes after the secret value.
    tail: Vec<u8>,
}

impl<'a> FrameWriter<'a> {
    pub(crate) fn new(kind: &'static Kind) -> Self {
        Self {
            order: Order::new(kind),
            head: Vec::new(),
            secret: None,
            tail: Vec::new(),
        }
    }

    fn open(&mut self, tag: u16, len: usize) -> Result<&'static Field, FrameRule> {
        let field = self.order.admit(tag, len)?;
        let wire_len = u32::try_from(len).map_err(|_| FrameRule::FieldLength)?;
        let part = if self.secret.is_some() {
            &mut self.tail
        } else {
            &mut self.head
        };
        part.extend(tag.to_be_bytes());
        part.extend(wire_len.to_be_bytes());
        Ok(field)
    }

    pub(crate) fn field(&mut self, tag: u16, value: &[u8]) -> Result<(), FrameRule> {
        let field = self.open(tag, value.len())?;
        check_value(field.shape, value)?;
        let part = if self.secret.is_some() {
            &mut self.tail
        } else {
            &mut self.head
        };
        part.extend(value);
        Ok(())
    }

    /// Adds the secret value by reference: it is never copied into the frame.
    pub(crate) fn secret(&mut self, tag: u16, value: &'a SecretBuffer) -> Result<(), FrameRule> {
        self.open(tag, value.bytes().len())?;
        self.secret = Some(value);
        Ok(())
    }

    /// Writes the frame. The secret value goes from its buffer straight to the stream.
    pub(crate) fn write(self, stream: &mut impl Write) -> Result<(), WriteError> {
        let secret = self.secret.map_or(&[][..], SecretBuffer::bytes);
        let length = self
            .head
            .len()
            .checked_add(secret.len())
            .and_then(|sum| sum.checked_add(self.tail.len()))
            .filter(|sum| *sum <= self.order.kind.cap)
            .and_then(|sum| u32::try_from(sum).ok())
            .ok_or(FrameRule::Length)?;
        let mut head = header(length, self.order.kind.number, OP_ID);
        head.extend(self.head);
        for part in [&head[..], secret, &self.tail[..]] {
            stream
                .write_all(part)
                .map_err(|error| WriteError::Stream(error.kind()))?;
        }
        Ok(())
    }
}

fn header(length: u32, kind: u16, op_id: u64) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(HEADER_LEN);
    bytes.extend(length.to_be_bytes());
    bytes.extend(PROTO.to_be_bytes());
    bytes.extend(kind.to_be_bytes());
    bytes.extend(op_id.to_be_bytes());
    bytes
}

/// Writes the refusal frame with `code`, for a frame that carried `op_id`.
///
/// # Errors
///
/// Returns [`WriteError::Stream`] when the stream fails or passes its deadline.
pub fn write_refusal(
    stream: &mut impl Write,
    code: RefusalCode,
    op_id: u64,
) -> Result<(), WriteError> {
    let mut bytes = header(8, REFUSAL, op_id);
    bytes.extend(TAG_CODE.to_be_bytes());
    bytes.extend(2_u32.to_be_bytes());
    bytes.extend(code.number().to_be_bytes());
    stream
        .write_all(&bytes)
        .map_err(|error| WriteError::Stream(error.kind()))
}
