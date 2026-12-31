use std::io::{self, Read, Write};
use std::ops::RangeInclusive;

use kexat_types::{BorrowedSecret, ItemId};

use crate::frame::{CODE, Fields, FrameError, Header, Payload, REPLY};
use crate::text::{LONGEST_PASSWORD, LONGEST_TEXT, Text};

/// The largest number of rows in one answer to [`Call::List`].
pub const MOST_ROWS: usize = 100;

/// The operation id of the hello, the first frame of a connection. Each later one is one higher.
const FIRST: u64 = 1;

/// The client kind of the command line, the only one of 0.0.1.
const COMMAND_LINE: u16 = 1;

/// The payload length of the refusal frame.
const REFUSAL_LENGTH: u32 = 8;

/// The fields of each kind start here. The tags below belong to every reply.
const TAG_1: u16 = 0x0010;
const TAG_2: u16 = 0x0011;
const TAG_3: u16 = 0x0012;
const TAG_4: u16 = 0x0013;
const CREATE_VALUE: u16 = 0x0015;

/// The tags of the state of the vault in every reply, of its reason and of the detail.
const VAULT_STATE: u16 = 0x0006;
const STATE_REASON: u16 = 0x0007;
const STATE_DETAIL: u16 = 0x0008;

const NAME: RangeInclusive<u32> = 1..=LONGEST_TEXT;
const USERNAME: RangeInclusive<u32> = 0..=LONGEST_TEXT;
const PASSWORD: RangeInclusive<u32> = 1..=LONGEST_PASSWORD;

/// The kinds of messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The first message of a connection.
    Hello,
    /// Saves a login.
    Create,
    /// Shows a password.
    Reveal,
    /// Creates the vault.
    Setup,
    /// Lists the logins.
    List,
    /// Ends `kexatd`.
    Stop,
}

impl Kind {
    /// The number on the wire, and the largest length of a request and of a reply.
    const fn numbers(self) -> (u16, u32, u32) {
        match self {
            Self::Hello => (0x0001, 256, 2 * 1_024),
            Self::Create => (0x0013, 256 * 1_024, 128 * 1_024),
            Self::Reveal => (0x0018, 4 * 1_024, 128 * 1_024),
            Self::Setup => (0x0060, 0, 4 * 1_024),
            Self::List => (0x0061, 4 * 1_024, 128 * 1_024),
            Self::Stop => (0x0062, 0, 4 * 1_024),
        }
    }

    /// The number on the wire.
    const fn number(self) -> u16 {
        self.numbers().0
    }

    /// The kind that a frame with this operation id may have: the hello first, and never again.
    fn from_request(number: u16, op_id: u64) -> Option<Self> {
        let later = [
            Self::Create,
            Self::Reveal,
            Self::Setup,
            Self::List,
            Self::Stop,
        ];
        let allowed: &[Self] = if op_id == FIRST {
            &[Self::Hello]
        } else {
            &later
        };
        allowed.iter().copied().find(|kind| kind.number() == number)
    }
}

/// Why `kexatd` did not do what it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// `kexat` and `kexatd` are of different builds.
    ClientOutdated,
    /// The request breaks a rule.
    InvalidRequest,
    /// There is no vault yet.
    VaultLocked,
    /// There is no such login.
    NothingAvailable,
    /// The vault could not be read or written.
    StorageError,
}

impl Refusal {
    const ALL: [Self; 5] = [
        Self::ClientOutdated,
        Self::InvalidRequest,
        Self::VaultLocked,
        Self::NothingAvailable,
        Self::StorageError,
    ];

    /// The number of the code (ADR 0060, section 2).
    pub(crate) const fn number(self) -> u16 {
        match self {
            Self::ClientOutdated => 1,
            Self::InvalidRequest => 2,
            Self::VaultLocked => 3,
            Self::NothingAvailable => 4,
            Self::StorageError => 17,
        }
    }

    /// The refusal with this number.
    fn from_number(number: u16) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|refusal| refusal.number() == number)
    }
}

/// The states of the vault that 0.0.1 has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultState {
    /// There is no vault yet.
    Uninitialized,
    /// There is a vault that cannot be opened.
    Degraded {
        /// The number of the reason, 4 to 13 (ADR 0060, state reasons).
        reason: u16,
        /// The number that some reasons add, otherwise 0.
        detail: u32,
    },
    /// The vault is open.
    Unlocked,
}

impl VaultState {
    /// The state, the reason and the detail as a message carries them.
    const fn numbers(self) -> (u16, u16, u32) {
        match self {
            Self::Uninitialized => (1, 0, 0),
            Self::Degraded { reason, detail } => (2, reason, detail),
            Self::Unlocked => (6, 0, 0),
        }
    }

    const fn from_numbers(numbers: (u16, u16, u32)) -> Option<Self> {
        match numbers {
            (1, 0, 0) => Some(Self::Uninitialized),
            (2, reason @ 4..=13, detail) => Some(Self::Degraded { reason, detail }),
            (6, 0, 0) => Some(Self::Unlocked),
            _ => None,
        }
    }
}

/// A request as `kexat` sends it.
pub enum Call<'a> {
    /// The first message, with the build number of `kexat`.
    Hello {
        /// The build number.
        build: u32,
    },
    /// Creates the vault.
    Setup,
    /// Saves a login.
    Create {
        /// The name, which is not empty.
        name: &'a Text,
        /// The username, which can be empty.
        username: &'a Text,
        /// The password.
        value: BorrowedSecret<'a>,
    },
    /// Asks for the password of a login.
    Reveal {
        /// The login.
        id: ItemId,
    },
    /// Asks for the logins in the order of their ids, at most [`MOST_ROWS`] at once.
    List {
        /// The last id of the answer before, if there was one.
        after: Option<ItemId>,
    },
    /// Ends `kexatd`.
    Stop,
}

/// A request as `kexatd` reads it.
#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    /// The first message, with the build number of `kexat`.
    Hello {
        /// The build number.
        build: u32,
    },
    /// Creates the vault.
    Setup,
    /// Saves a login. The password is still on the stream.
    Create {
        /// The name. [`Text::new`] checks it.
        name: Vec<u8>,
        /// The username. [`Text::new`] checks it.
        username: Vec<u8>,
        /// The length of the password, 1 to [`LONGEST_PASSWORD`]. The caller reads exactly that many
        /// bytes from the stream before anything else.
        value_length: u32,
    },
    /// Asks for the password of a login.
    Reveal {
        /// The login.
        id: ItemId,
    },
    /// Asks for the logins after an id.
    List {
        /// The last id that the client has, if it has one.
        after: Option<ItemId>,
    },
    /// Ends `kexatd`.
    Stop,
}

/// One login of a list, without its password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The id.
    pub id: ItemId,
    /// The name.
    pub name: Text,
    /// The username, which can be empty.
    pub username: Text,
}

/// An answer as `kexatd` sends it.
pub enum Answer<'a> {
    /// To the hello, with the build number of `kexatd`.
    Hello {
        /// The build number.
        build: u32,
    },
    /// The vault was created, or `kexatd` ends now.
    Done,
    /// The login was saved.
    Created {
        /// Its id.
        id: ItemId,
    },
    /// The password.
    Value(BorrowedSecret<'a>),
    /// The logins.
    Rows {
        /// At most [`MOST_ROWS`] of them.
        rows: &'a [Row],
        /// Whether there are more after the last one.
        more: bool,
    },
    /// The request was not carried out.
    Refused(Refusal),
}

/// An answer as `kexat` reads it.
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    /// To the hello.
    Hello {
        /// The build number of `kexatd`.
        build: u32,
        /// The state of the vault.
        state: VaultState,
    },
    /// The vault was created, or `kexatd` ends now.
    Done,
    /// The login was saved.
    Created {
        /// Its id.
        id: ItemId,
    },
    /// The password, which is still on the stream.
    Value {
        /// Its length, 1 to [`LONGEST_PASSWORD`]. The caller reads exactly that many bytes from the
        /// stream before anything else.
        length: u32,
    },
    /// The logins.
    Rows {
        /// At most [`MOST_ROWS`] of them.
        rows: Vec<Row>,
        /// Whether there are more after the last one.
        more: bool,
    },
    /// The request was not carried out.
    Refused(Refusal),
}

/// Writes one request.
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] if the password is empty or too long, with nothing written, and
/// the errors of `writer`.
pub fn write_call(writer: &mut impl Write, op_id: u64, call: &Call<'_>) -> io::Result<()> {
    let mut payload = Payload::default();
    let kind = match call {
        Call::Hello { build } => {
            payload.field(TAG_1, &build.to_be_bytes())?;
            payload.field(TAG_2, &COMMAND_LINE.to_be_bytes())?;
            Kind::Hello
        }
        Call::Setup => Kind::Setup,
        Call::Create {
            name,
            username,
            value,
        } => {
            payload.field(TAG_1, name.as_str().as_bytes())?;
            payload.field(TAG_2, username.as_str().as_bytes())?;
            let secret = (CREATE_VALUE, value, LONGEST_PASSWORD);
            return payload.write_with_secret(writer, Kind::Create.number(), op_id, secret);
        }
        Call::Reveal { id } => {
            payload.field(TAG_1, id.as_bytes())?;
            Kind::Reveal
        }
        Call::List { after } => {
            if let Some(id) = after {
                payload.field(TAG_1, id.as_bytes())?;
            }
            Kind::List
        }
        Call::Stop => Kind::Stop,
    };
    payload.write(writer, kind.number(), op_id)
}

/// Reads one request in the order of ADR 0060, section 1: version, kind, length, operation id, then
/// each field. `op_id` is the id that this frame must have: 1 for the first of a connection, which
/// must be the hello, and one more for each later one.
///
/// # Errors
///
/// The first rule that the frame breaks. [`write_refusal`](crate::write_refusal) answers it, and the
/// caller closes the connection.
pub fn read_request(reader: &mut impl Read, op_id: u64) -> Result<Request, FrameError> {
    let header = Header::read(reader)?;
    header.check_proto()?;
    let kind = Kind::from_request(header.kind, op_id).ok_or(header.invalid())?;
    let mut fields = header.fields(reader, kind.numbers().1, op_id)?;
    let request = match kind {
        Kind::Hello => {
            let build = u32::from_be_bytes(fields.required(TAG_1)?);
            if u16::from_be_bytes(fields.required(TAG_2)?) != COMMAND_LINE {
                return Err(fields.invalid());
            }
            Request::Hello { build }
        }
        Kind::Setup => Request::Setup,
        Kind::Create => {
            let name = fields.bytes(TAG_1, &NAME)?.ok_or(fields.invalid())?;
            let username = fields.bytes(TAG_2, &USERNAME)?.ok_or(fields.invalid())?;
            let value_length = fields.last_value(CREATE_VALUE, &PASSWORD)?;
            return Ok(Request::Create {
                name,
                username,
                value_length,
            });
        }
        Kind::Reveal => Request::Reveal {
            id: id(&mut fields)?.ok_or(fields.invalid())?,
        },
        Kind::List => Request::List {
            after: id(&mut fields)?,
        },
        Kind::Stop => Request::Stop,
    };
    fields.finish()?;
    Ok(request)
}

/// Reads an id, if it comes next. An id of 16 zero bytes breaks a rule.
fn id<R: Read>(fields: &mut Fields<'_, R>) -> Result<Option<ItemId>, FrameError> {
    let bytes = fields.optional(TAG_1)?;
    let id = bytes.map(ItemId::from_bytes).transpose();
    id.map_err(|_| fields.invalid())
}

/// Writes one answer to a request of the kind `kind`. `state` is the state of the vault now.
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] if the password is empty or too long or there are more than
/// [`MOST_ROWS`] rows, with nothing written, and the errors of `writer`.
pub fn write_answer(
    writer: &mut impl Write,
    op_id: u64,
    kind: Kind,
    state: VaultState,
    answer: &Answer<'_>,
) -> io::Result<()> {
    let code = match answer {
        Answer::Refused(refusal) => refusal.number(),
        _ => 0,
    };
    let (state, reason, detail) = state.numbers();
    let mut payload = Payload::default();
    payload.field(CODE, &code.to_be_bytes())?;
    for (tag, width) in FIXED {
        match tag {
            VAULT_STATE => payload.field(tag, &state.to_be_bytes())?,
            STATE_REASON => payload.field(tag, &reason.to_be_bytes())?,
            STATE_DETAIL => payload.field(tag, &detail.to_be_bytes())?,
            _ => payload.field(tag, [0; 4].get(..width).unwrap_or_default())?,
        }
    }
    let number = kind.number() | REPLY;
    match answer {
        Answer::Hello { build } => payload.field(TAG_1, &build.to_be_bytes())?,
        Answer::Done | Answer::Refused(_) => {}
        Answer::Created { id } => payload.field(TAG_1, id.as_bytes())?,
        Answer::Value(value) => {
            let secret = (TAG_1, value, LONGEST_PASSWORD);
            return payload.write_with_secret(writer, number, op_id, secret);
        }
        Answer::Rows { rows, more } => {
            if rows.len() > MOST_ROWS {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            for row in *rows {
                payload.field(TAG_1, row.id.as_bytes())?;
            }
            for row in *rows {
                payload.field(TAG_2, row.name.as_str().as_bytes())?;
            }
            for row in *rows {
                payload.field(TAG_3, row.username.as_str().as_bytes())?;
            }
            payload.field(TAG_4, &[u8::from(*more)])?;
        }
    }
    payload.write(writer, number, op_id)
}

/// The tags that every reply carries after its code, with their widths. Apart from the state of the
/// vault each of them is 0: 0.0.1 has no backup and no notice.
const FIXED: [(u16, usize); 8] = [
    (0x0004, 1),
    (0x0005, 1),
    (VAULT_STATE, 2),
    (STATE_REASON, 2),
    (STATE_DETAIL, 4),
    (0x0009, 2),
    (0x000A, 1),
    (0x000B, 1),
];

/// Reads the answer to the request `op_id` of the kind `kind`. A refusal frame is an answer too, with
/// any protocol version.
///
/// # Errors
///
/// The first rule that the frame breaks. The caller closes the connection and reports that `kexatd`
/// cannot be reached.
pub fn read_reply(reader: &mut impl Read, op_id: u64, kind: Kind) -> Result<Reply, FrameError> {
    let header = Header::read(reader)?;
    if header.kind == REPLY {
        let mut fields = header.fields(reader, REFUSAL_LENGTH, op_id)?;
        let code = Refusal::from_number(u16::from_be_bytes(fields.required(CODE)?));
        fields.finish()?;
        return code
            .filter(|code| matches!(code, Refusal::ClientOutdated | Refusal::InvalidRequest))
            .map(Reply::Refused)
            .ok_or(header.invalid());
    }
    header.check_proto()?;
    if header.kind != kind.number() | REPLY {
        return Err(header.invalid());
    }
    let mut fields = header.fields(reader, kind.numbers().2, op_id)?;
    let code = u16::from_be_bytes(fields.required(CODE)?);
    let state = fixed_fields(&mut fields)?;
    if code != 0 {
        let refusal = Refusal::from_number(code).ok_or(fields.invalid())?;
        fields.finish()?;
        return Ok(Reply::Refused(refusal));
    }
    let reply = match kind {
        Kind::Hello => Reply::Hello {
            build: u32::from_be_bytes(fields.required(TAG_1)?),
            state,
        },
        Kind::Setup | Kind::Stop => Reply::Done,
        Kind::Create => Reply::Created {
            id: id(&mut fields)?.ok_or(fields.invalid())?,
        },
        Kind::Reveal => {
            let length = fields.last_value(TAG_1, &PASSWORD)?;
            return Ok(Reply::Value { length });
        }
        Kind::List => rows(&mut fields)?,
    };
    fields.finish()?;
    Ok(reply)
}

/// Reads the fields of [`FIXED`] and returns the state of the vault.
fn fixed_fields<R: Read>(fields: &mut Fields<'_, R>) -> Result<VaultState, FrameError> {
    let (mut state, mut reason, mut detail) = (0, 0, 0);
    for (tag, width) in FIXED {
        match tag {
            VAULT_STATE => state = u16::from_be_bytes(fields.required(tag)?),
            STATE_REASON => reason = u16::from_be_bytes(fields.required(tag)?),
            STATE_DETAIL => detail = u32::from_be_bytes(fields.required(tag)?),
            _ => {
                let width = u32::try_from(width).map_err(|_| fields.invalid())?;
                let value = fields
                    .bytes(tag, &(width..=width))?
                    .ok_or(fields.invalid())?;
                if value.iter().any(|byte| *byte != 0) {
                    return Err(fields.invalid());
                }
            }
        }
    }
    VaultState::from_numbers((state, reason, detail)).ok_or(fields.invalid())
}

/// Reads the rows of a list: all ids, then as many names, then as many usernames.
fn rows<R: Read>(fields: &mut Fields<'_, R>) -> Result<Reply, FrameError> {
    let mut ids = Vec::new();
    while ids.len() < MOST_ROWS
        && let Some(id) = id(fields)?
    {
        ids.push(id);
    }
    let mut names = Vec::new();
    for _ in &ids {
        names.push(text(fields, TAG_2, &NAME)?);
    }
    let mut rows = Vec::new();
    for (id, name) in ids.into_iter().zip(names) {
        let username = text(fields, TAG_3, &USERNAME)?;
        rows.push(Row { id, name, username });
    }
    let more = match fields.required(TAG_4)? {
        [0] => false,
        [1] => true,
        _ => return Err(fields.invalid()),
    };
    Ok(Reply::Rows { rows, more })
}

/// Reads a text that has to come next.
fn text<R: Read>(
    fields: &mut Fields<'_, R>,
    tag: u16,
    bounds: &RangeInclusive<u32>,
) -> Result<Text, FrameError> {
    let bytes = fields.bytes(tag, bounds)?.ok_or(fields.invalid())?;
    Text::new(bytes).map_err(|_| fields.invalid())
}
