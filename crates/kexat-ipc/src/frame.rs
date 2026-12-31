use std::io::{self, Read, Write};
use std::ops::RangeInclusive;

use kexat_types::{BorrowedSecret, VersionNumber};

use crate::message::Refusal;

/// The one protocol version of 0.0.1.
const PROTO: u16 = 1;

/// The bit of `kind` that marks a reply.
pub(crate) const REPLY: u16 = 0x8000;

/// The number of bytes in front of the value of a field: the tag and the length.
const FIELD_HEAD: u32 = 6;

/// The tag of the code, in a refusal frame and in every reply.
pub(crate) const CODE: u16 = 0x0001;

/// Why a frame was not read. It holds nothing of the content of the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// The stream ended, failed or passed its deadline. The connection is closed without an answer.
    Stream(io::ErrorKind),
    /// The frame has another protocol version.
    Outdated {
        /// The operation id that the frame carries.
        op_id: u64,
    },
    /// The frame breaks a rule of the format.
    Invalid {
        /// The operation id that the frame carries.
        op_id: u64,
    },
}

impl From<io::Error> for FrameError {
    fn from(error: io::Error) -> Self {
        Self::Stream(error.kind())
    }
}

/// The 16 bytes in front of the fields.
pub(crate) struct Header {
    length: u32,
    proto: u16,
    pub(crate) kind: u16,
    pub(crate) op_id: u64,
}

impl Header {
    /// Reads the header and checks nothing yet.
    pub(crate) fn read(reader: &mut impl Read) -> Result<Self, FrameError> {
        Ok(Self {
            length: u32::from_be_bytes(array(reader)?),
            proto: u16::from_be_bytes(array(reader)?),
            kind: u16::from_be_bytes(array(reader)?),
            op_id: u64::from_be_bytes(array(reader)?),
        })
    }

    /// The error for a frame that breaks a rule.
    pub(crate) fn invalid(&self) -> FrameError {
        FrameError::Invalid { op_id: self.op_id }
    }

    /// Refuses another protocol version.
    pub(crate) fn check_proto(&self) -> Result<(), FrameError> {
        if self.proto == PROTO {
            Ok(())
        } else {
            Err(FrameError::Outdated { op_id: self.op_id })
        }
    }

    /// Checks the length against `cap` and the operation id, in this order, and goes on to the fields.
    pub(crate) fn fields<'r, R: Read>(
        &self,
        reader: &'r mut R,
        cap: u32,
        op_id: u64,
    ) -> Result<Fields<'r, R>, FrameError> {
        if self.length > cap || self.op_id != op_id {
            return Err(self.invalid());
        }
        Ok(Fields {
            reader,
            left: self.length,
            head: None,
            op_id,
        })
    }
}

/// Reads the fields of one frame in the order in which the caller names their tags. A field that the
/// caller does not name next, such as an unknown one, a second one or one out of order, stays unread
/// and fails the next required field or [`Fields::finish`].
pub(crate) struct Fields<'r, R> {
    reader: &'r mut R,
    /// The bytes of the payload that are still on the stream.
    left: u32,
    /// The tag and the length of a field whose value is still on the stream.
    head: Option<(u16, u32)>,
    op_id: u64,
}

impl<R: Read> Fields<'_, R> {
    /// The error for a frame that breaks a rule.
    pub(crate) fn invalid(&self) -> FrameError {
        FrameError::Invalid { op_id: self.op_id }
    }

    /// Counts `bytes` as read.
    fn take(&mut self, bytes: u32) -> Result<(), FrameError> {
        self.left = self.left.checked_sub(bytes).ok_or(self.invalid())?;
        Ok(())
    }

    /// The length of the next field if it has the tag `tag`, else `None`. The value stays on the stream.
    fn length(
        &mut self,
        tag: u16,
        bounds: &RangeInclusive<u32>,
    ) -> Result<Option<u32>, FrameError> {
        if self.head.is_none() && self.left > 0 {
            self.take(FIELD_HEAD)?;
            let tag = u16::from_be_bytes(array(self.reader)?);
            self.head = Some((tag, u32::from_be_bytes(array(self.reader)?)));
        }
        let Some((_, length)) = self.head.filter(|(found, _)| *found == tag) else {
            return Ok(None);
        };
        if !bounds.contains(&length) || length > self.left {
            return Err(self.invalid());
        }
        Ok(Some(length))
    }

    /// Reads a field of `N` bytes, if it comes next.
    pub(crate) fn optional<const N: usize>(
        &mut self,
        tag: u16,
    ) -> Result<Option<[u8; N]>, FrameError> {
        let width = u32::try_from(N).map_err(|_| self.invalid())?;
        if self.length(tag, &(width..=width))?.is_none() {
            return Ok(None);
        }
        self.head = None;
        self.take(width)?;
        array(self.reader).map(Some)
    }

    /// Reads a field of `N` bytes, which has to come next.
    pub(crate) fn required<const N: usize>(&mut self, tag: u16) -> Result<[u8; N], FrameError> {
        self.optional(tag)?.ok_or(self.invalid())
    }

    /// Reads a field of up to `longest` bytes, if it comes next. `longest` is small, since the bytes
    /// go to the heap.
    pub(crate) fn bytes(
        &mut self,
        tag: u16,
        bounds: &RangeInclusive<u32>,
    ) -> Result<Option<Vec<u8>>, FrameError> {
        let Some(length) = self.length(tag, bounds)? else {
            return Ok(None);
        };
        self.head = None;
        self.take(length)?;
        let mut value = vec![0; usize::try_from(length).map_err(|_| self.invalid())?];
        self.reader.read_exact(&mut value)?;
        Ok(Some(value))
    }

    /// Ends the reading in front of the value of the last field, and returns its length. The caller
    /// reads exactly that many bytes next.
    pub(crate) fn last_value(
        mut self,
        tag: u16,
        bounds: &RangeInclusive<u32>,
    ) -> Result<u32, FrameError> {
        let length = self.length(tag, bounds)?;
        length
            .filter(|length| *length == self.left)
            .ok_or(self.invalid())
    }

    /// Ends the reading. Every byte of the payload has to be read.
    pub(crate) fn finish(self) -> Result<(), FrameError> {
        if self.head.is_none() && self.left == 0 {
            Ok(())
        } else {
            Err(self.invalid())
        }
    }
}

/// Reads exactly `N` bytes.
fn array<const N: usize>(reader: &mut impl Read) -> Result<[u8; N], FrameError> {
    let mut bytes = [0; N];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

/// The fields of a frame to be written. They hold no secret.
#[derive(Default)]
pub(crate) struct Payload(Vec<u8>);

impl Payload {
    /// Adds one field.
    pub(crate) fn field(&mut self, tag: u16, value: &[u8]) -> io::Result<()> {
        self.head(tag, value.len())?;
        self.0.extend_from_slice(value);
        Ok(())
    }

    /// Adds a field with a version number.
    pub(crate) fn version(&mut self, tag: u16, version: VersionNumber) -> io::Result<()> {
        self.field(tag, &version.get().to_be_bytes())
    }

    /// Adds the tag and the length of a field.
    fn head(&mut self, tag: u16, length: usize) -> io::Result<()> {
        let length = u32::try_from(length).map_err(|_| io::ErrorKind::InvalidInput)?;
        self.0.extend_from_slice(&tag.to_be_bytes());
        self.0.extend_from_slice(&length.to_be_bytes());
        Ok(())
    }

    /// Writes the frame.
    pub(crate) fn write(self, writer: &mut impl Write, kind: u16, op_id: u64) -> io::Result<()> {
        self.write_before(writer, kind, op_id, &[])
    }

    /// Writes the frame with the secret as its last field, straight from the memory of the caller.
    pub(crate) fn write_with_secret(
        mut self,
        writer: &mut impl Write,
        kind: u16,
        op_id: u64,
        (tag, secret, longest): (u16, &BorrowedSecret<'_>, u32),
    ) -> io::Result<()> {
        let secret = secret.expose();
        if !u32::try_from(secret.len()).is_ok_and(|length| (1..=longest).contains(&length)) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.head(tag, secret.len())?;
        self.write_before(writer, kind, op_id, secret)
    }

    /// Writes the header, the fields and then `end`, which the length counts too.
    fn write_before(
        self,
        writer: &mut impl Write,
        kind: u16,
        op_id: u64,
        end: &[u8],
    ) -> io::Result<()> {
        let length = self.0.len().checked_add(end.len());
        let length = length.and_then(|length| u32::try_from(length).ok());
        let length = length.ok_or(io::ErrorKind::InvalidInput)?;
        let mut start = Vec::new();
        start.extend_from_slice(&length.to_be_bytes());
        start.extend_from_slice(&PROTO.to_be_bytes());
        start.extend_from_slice(&kind.to_be_bytes());
        start.extend_from_slice(&op_id.to_be_bytes());
        start.extend_from_slice(&self.0);
        writer.write_all(&start)?;
        writer.write_all(end)
    }
}

/// Writes the refusal frame for a frame that was not read. For a stream that ended there is none, and
/// nothing is written. The caller closes the connection in every case.
///
/// # Errors
///
/// The error of `writer`.
pub fn write_refusal(writer: &mut impl Write, error: &FrameError) -> io::Result<()> {
    let (op_id, code) = match *error {
        FrameError::Stream(_) => return Ok(()),
        FrameError::Outdated { op_id } => (op_id, Refusal::ClientOutdated),
        FrameError::Invalid { op_id } => (op_id, Refusal::InvalidRequest),
    };
    let mut payload = Payload::default();
    payload.field(CODE, &code.number().to_be_bytes())?;
    payload.write(writer, REPLY, op_id)
}
