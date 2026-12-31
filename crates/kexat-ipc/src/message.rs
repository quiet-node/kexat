use std::io::{self, Read, Write};
use std::ops::RangeInclusive;

use kexat_types::{BorrowedSecret, ItemId, RecordKind, VersionNumber};

use crate::frame::{CODE, Fields, FrameError, Header, Payload, REPLY};
use crate::text::{LONGEST_HOST, LONGEST_PASSWORD, LONGEST_TEXT, Text};

/// The largest number of rows in one answer to [`Call::List`] or [`Call::Versions`].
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
const TAG_5: u16 = 0x0014;
const TAG_6: u16 = 0x0015;
const TAG_7: u16 = 0x0016;

/// The tags of the state of the vault in every reply, of its reason and of the detail.
const VAULT_STATE: u16 = 0x0006;
const STATE_REASON: u16 = 0x0007;
const STATE_DETAIL: u16 = 0x0008;

const NAME: RangeInclusive<u32> = 1..=LONGEST_TEXT;
const USERNAME: RangeInclusive<u32> = 0..=LONGEST_TEXT;
const WEBSITE: RangeInclusive<u32> = 0..=LONGEST_HOST;
const PASSWORD: RangeInclusive<u32> = 1..=LONGEST_PASSWORD;

/// The kinds of messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The first message of a connection.
    Hello,
    /// Saves a login or an API key.
    Create,
    /// Replaces a password.
    SetValue,
    /// Changes a name or a username.
    Edit,
    /// Deletes a login.
    Delete,
    /// Brings an earlier version back.
    Restore,
    /// Shows a password.
    Reveal,
    /// Creates the vault.
    Setup,
    /// Lists the logins.
    List,
    /// Ends `kexatd`.
    Stop,
    /// Lists the versions of a login.
    Versions,
}

impl Kind {
    /// The number on the wire, and the largest length of a request and of a reply.
    const fn numbers(self) -> (u16, u32, u32) {
        match self {
            Self::Hello => (0x0001, 256, 2 * 1_024),
            Self::Create => (0x0013, 256 * 1_024, 128 * 1_024),
            Self::SetValue => (0x0014, 128 * 1_024, 4 * 1_024),
            Self::Edit => (0x0015, 128 * 1_024, 4 * 1_024),
            Self::Delete => (0x0016, 4 * 1_024, 4 * 1_024),
            Self::Restore => (0x0017, 4 * 1_024, 4 * 1_024),
            Self::Reveal => (0x0018, 4 * 1_024, 128 * 1_024),
            Self::Setup => (0x0060, 0, 4 * 1_024),
            Self::List => (0x0061, 4 * 1_024, 128 * 1_024),
            Self::Stop => (0x0062, 0, 4 * 1_024),
            Self::Versions => (0x0063, 4 * 1_024, 8 * 1_024),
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
            Self::SetValue,
            Self::Edit,
            Self::Delete,
            Self::Restore,
            Self::Reveal,
            Self::Setup,
            Self::List,
            Self::Stop,
            Self::Versions,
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
    /// The website is no plain host name.
    BadHost,
    /// The vault could not be read or written.
    StorageError,
    /// The login has another version by now than the request names.
    VersionConflict,
    /// The system gave no random bytes.
    RandomError,
}

impl Refusal {
    const ALL: [Self; 8] = [
        Self::ClientOutdated,
        Self::InvalidRequest,
        Self::VaultLocked,
        Self::NothingAvailable,
        Self::BadHost,
        Self::StorageError,
        Self::VersionConflict,
        Self::RandomError,
    ];

    /// The number of the code (ADR 0060, section 2).
    pub(crate) const fn number(self) -> u16 {
        match self {
            Self::ClientOutdated => 1,
            Self::InvalidRequest => 2,
            Self::VaultLocked => 3,
            Self::NothingAvailable => 4,
            Self::BadHost => 10,
            Self::StorageError => 17,
            Self::VersionConflict => 18,
            Self::RandomError => 28,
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
    /// Saves a login or an API key.
    Create {
        /// Which of both.
        kind: RecordKind,
        /// The name, which is not empty.
        name: &'a Text,
        /// The username, which can be empty. An API key has none.
        username: &'a Text,
        /// The host name of the website, which can be empty. An API key has none.
        website: &'a Text,
        /// The password or the API key, or `None` if the vault shall make the password of a login.
        value: Option<BorrowedSecret<'a>>,
    },
    /// Replaces the password of a login. The old one stays as an earlier version.
    SetValue {
        /// The login.
        id: ItemId,
        /// The version that it has now. With any other one nothing is saved.
        expected: VersionNumber,
        /// The new password, or `None` if the vault shall make the password of a login.
        value: Option<BorrowedSecret<'a>>,
    },
    /// Changes the name, the username or both.
    Edit {
        /// The login.
        id: ItemId,
        /// The version that it has now. With any other one nothing is saved.
        expected: VersionNumber,
        /// The new name, which is not empty.
        name: Option<&'a Text>,
        /// The new username. An empty one takes it away.
        username: Option<&'a Text>,
    },
    /// Marks a login as deleted.
    Delete {
        /// The login.
        id: ItemId,
        /// The version that it has now. With any other one nothing is saved.
        expected: VersionNumber,
    },
    /// Makes a copy of a version the current one, also of a deleted login, which is then back.
    Restore {
        /// The login.
        id: ItemId,
        /// The version that it has now. With any other one nothing is saved.
        expected: VersionNumber,
        /// The version to bring back.
        number: VersionNumber,
    },
    /// Asks for the password of a login.
    Reveal {
        /// The login.
        id: ItemId,
        /// The version, or `None` for the current one.
        version: Option<VersionNumber>,
    },
    /// Asks for the logins in the order of their ids, at most [`MOST_ROWS`] at once.
    List {
        /// The last id of the answer before, if there was one.
        after: Option<ItemId>,
        /// Whether to list the deleted logins instead of the others.
        deleted: bool,
    },
    /// Ends `kexatd`.
    Stop,
    /// Asks for the versions of a login, deleted or not, in the order of their numbers, at most
    /// [`MOST_ROWS`] at once.
    Versions {
        /// The login.
        id: ItemId,
        /// The last number of the answer before, if there was one.
        after: Option<VersionNumber>,
    },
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
    /// Saves a login or an API key. The password or the key is still on the stream.
    Create {
        /// Which of both.
        kind: RecordKind,
        /// The name. [`Text::new`] checks it.
        name: Vec<u8>,
        /// The username, empty for an API key. [`Text::new`] checks it.
        username: Vec<u8>,
        /// The host name of the website, empty for an API key. [`Text::new`] checks it.
        website: Vec<u8>,
        /// The length of the password or the key, 1 to [`LONGEST_PASSWORD`]. The caller reads exactly
        /// that many bytes from the stream before anything else. `None` asks the vault to make the
        /// password of a login.
        value_length: Option<u32>,
    },
    /// Replaces the password of a login. The new one is still on the stream.
    SetValue {
        /// The login.
        id: ItemId,
        /// The version that the client expects.
        expected: VersionNumber,
        /// The length of the password, as in [`Request::Create`].
        value_length: Option<u32>,
    },
    /// Changes the name, the username or both.
    Edit {
        /// The login.
        id: ItemId,
        /// The version that the client expects.
        expected: VersionNumber,
        /// The new name. [`Text::new`] checks it.
        name: Option<Vec<u8>>,
        /// The new username. [`Text::new`] checks it.
        username: Option<Vec<u8>>,
    },
    /// Marks a login as deleted.
    Delete {
        /// The login.
        id: ItemId,
        /// The version that the client expects.
        expected: VersionNumber,
    },
    /// Makes a copy of a version the current one.
    Restore {
        /// The login.
        id: ItemId,
        /// The version that the client expects.
        expected: VersionNumber,
        /// The version to bring back.
        number: VersionNumber,
    },
    /// Asks for the password of a login.
    Reveal {
        /// The login.
        id: ItemId,
        /// The version, or `None` for the current one.
        version: Option<VersionNumber>,
    },
    /// Asks for the logins after an id.
    List {
        /// The last id that the client has, if it has one.
        after: Option<ItemId>,
        /// Whether to list the deleted logins instead of the others.
        deleted: bool,
    },
    /// Ends `kexatd`.
    Stop,
    /// Asks for the versions of a login after a number.
    Versions {
        /// The login.
        id: ItemId,
        /// The last number that the client has, if it has one.
        after: Option<VersionNumber>,
    },
}

/// One login or API key of a list, without the password or the key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The id.
    pub id: ItemId,
    /// Which of both.
    pub kind: RecordKind,
    /// The name.
    pub name: Text,
    /// The username, which can be empty.
    pub username: Text,
    /// The host name of the website, which can be empty.
    pub website: Text,
    /// The current version.
    pub version: VersionNumber,
}

/// One version of a login, without its password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    /// The number.
    pub number: VersionNumber,
    /// The time of the save, in seconds since 1970 in UTC.
    pub saved_at: u64,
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
        /// Its version.
        version: VersionNumber,
    },
    /// The login was changed, deleted or brought back.
    Changed {
        /// Its current version now.
        version: VersionNumber,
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
    /// The versions of a login.
    Versions {
        /// At most [`MOST_ROWS`] of them.
        versions: &'a [Version],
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
        /// Its version.
        version: VersionNumber,
    },
    /// The login was changed, deleted or brought back.
    Changed {
        /// Its current version now.
        version: VersionNumber,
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
    /// The versions of a login.
    Versions {
        /// At most [`MOST_ROWS`] of them.
        versions: Vec<Version>,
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
            kind,
            name,
            username,
            website,
            value,
        } => {
            payload.field(TAG_1, name.as_str().as_bytes())?;
            payload.field(TAG_2, username.as_str().as_bytes())?;
            payload.field(TAG_3, &[kind.number()])?;
            payload.field(TAG_4, website.as_str().as_bytes())?;
            if let Some(value) = value {
                let secret = (TAG_6, value, LONGEST_PASSWORD);
                return payload.write_with_secret(writer, Kind::Create.number(), op_id, secret);
            }
            payload.field(TAG_5, &[1])?;
            Kind::Create
        }
        Call::SetValue {
            id,
            expected,
            value,
        } => {
            payload.field(TAG_1, id.as_bytes())?;
            payload.version(TAG_2, *expected)?;
            if let Some(value) = value {
                let secret = (TAG_4, value, LONGEST_PASSWORD);
                return payload.write_with_secret(writer, Kind::SetValue.number(), op_id, secret);
            }
            payload.field(TAG_3, &[1])?;
            Kind::SetValue
        }
        Call::Edit {
            id,
            expected,
            name,
            username,
        } => {
            payload.field(TAG_1, id.as_bytes())?;
            payload.version(TAG_2, *expected)?;
            if let Some(name) = name {
                payload.field(TAG_3, name.as_str().as_bytes())?;
            }
            if let Some(username) = username {
                payload.field(TAG_4, username.as_str().as_bytes())?;
            }
            Kind::Edit
        }
        Call::Delete { id, expected } => {
            payload.field(TAG_1, id.as_bytes())?;
            payload.version(TAG_2, *expected)?;
            Kind::Delete
        }
        Call::Restore {
            id,
            expected,
            number,
        } => {
            payload.field(TAG_1, id.as_bytes())?;
            payload.version(TAG_2, *expected)?;
            payload.version(TAG_3, *number)?;
            Kind::Restore
        }
        Call::Reveal { id, version } => {
            payload.field(TAG_1, id.as_bytes())?;
            if let Some(version) = version {
                payload.version(TAG_2, *version)?;
            }
            Kind::Reveal
        }
        Call::List { after, deleted } => {
            if let Some(id) = after {
                payload.field(TAG_1, id.as_bytes())?;
            }
            if *deleted {
                payload.field(TAG_2, &[1])?;
            }
            Kind::List
        }
        Call::Stop => Kind::Stop,
        Call::Versions { id, after } => {
            payload.field(TAG_1, id.as_bytes())?;
            if let Some(number) = after {
                payload.version(TAG_2, *number)?;
            }
            Kind::Versions
        }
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
            let kind = record_kind(&mut fields, TAG_3)?;
            let website = fields.bytes(TAG_4, &WEBSITE)?.ok_or(fields.invalid())?;
            let invalid = fields.invalid();
            let value_length = new_value(fields, TAG_5, TAG_6)?;
            let is_login = !username.is_empty() || !website.is_empty() || value_length.is_none();
            if kind == RecordKind::ApiKey && is_login {
                return Err(invalid);
            }
            return Ok(Request::Create {
                kind,
                name,
                username,
                website,
                value_length,
            });
        }
        Kind::SetValue => {
            let (id, expected) = target(&mut fields)?;
            let value_length = new_value(fields, TAG_3, TAG_4)?;
            return Ok(Request::SetValue {
                id,
                expected,
                value_length,
            });
        }
        Kind::Edit => {
            let (id, expected) = target(&mut fields)?;
            let name = fields.bytes(TAG_3, &NAME)?;
            let username = fields.bytes(TAG_4, &USERNAME)?;
            if name.is_none() && username.is_none() {
                return Err(fields.invalid());
            }
            Request::Edit {
                id,
                expected,
                name,
                username,
            }
        }
        Kind::Delete => {
            let (id, expected) = target(&mut fields)?;
            Request::Delete { id, expected }
        }
        Kind::Restore => {
            let (id, expected) = target(&mut fields)?;
            let number = version(&mut fields, TAG_3)?.ok_or(fields.invalid())?;
            Request::Restore {
                id,
                expected,
                number,
            }
        }
        Kind::Reveal => Request::Reveal {
            id: id(&mut fields)?.ok_or(fields.invalid())?,
            version: version(&mut fields, TAG_2)?,
        },
        Kind::List => Request::List {
            after: id(&mut fields)?,
            deleted: is_set(&mut fields, TAG_2)?,
        },
        Kind::Stop => Request::Stop,
        Kind::Versions => Request::Versions {
            id: id(&mut fields)?.ok_or(fields.invalid())?,
            after: version(&mut fields, TAG_2)?,
        },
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

/// Reads the login that a change is about and the version that the client expects, or the login that
/// was saved and its version.
fn target<R: Read>(fields: &mut Fields<'_, R>) -> Result<(ItemId, VersionNumber), FrameError> {
    let id = id(fields)?.ok_or(fields.invalid())?;
    let expected = version(fields, TAG_2)?.ok_or(fields.invalid())?;
    Ok((id, expected))
}

/// Reads a version number, if it comes next. The number 0 breaks a rule.
fn version<R: Read>(
    fields: &mut Fields<'_, R>,
    tag: u16,
) -> Result<Option<VersionNumber>, FrameError> {
    let number = fields.optional(tag)?.map(u64::from_be_bytes);
    let number = number.map(VersionNumber::new).transpose();
    number.map_err(|_| fields.invalid())
}

/// Reads a yes or no, which comes next.
fn flag<R: Read>(fields: &mut Fields<'_, R>, tag: u16) -> Result<bool, FrameError> {
    match fields.required(tag)? {
        [0] => Ok(false),
        [1] => Ok(true),
        _ => Err(fields.invalid()),
    }
}

/// Whether a field comes next that is there only for a yes.
fn is_set<R: Read>(fields: &mut Fields<'_, R>, tag: u16) -> Result<bool, FrameError> {
    match fields.optional(tag)? {
        None => Ok(false),
        Some([1]) => Ok(true),
        Some(_) => Err(fields.invalid()),
    }
}

/// Reads the kind of a record, which comes next.
fn record_kind<R: Read>(fields: &mut Fields<'_, R>, tag: u16) -> Result<RecordKind, FrameError> {
    let [number] = fields.required(tag)?;
    RecordKind::from_number(number).map_err(|_| fields.invalid())
}

/// Reads the end of a request that saves a password: the wish for one that the vault makes, or the
/// length of the one that is still on the stream.
fn new_value<R: Read>(
    mut fields: Fields<'_, R>,
    generate: u16,
    value: u16,
) -> Result<Option<u32>, FrameError> {
    if is_set(&mut fields, generate)? {
        fields.finish().map(|()| None)
    } else {
        fields.last_value(value, &PASSWORD).map(Some)
    }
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
        Answer::Created { id, version } => {
            payload.field(TAG_1, id.as_bytes())?;
            payload.version(TAG_2, *version)?;
        }
        Answer::Changed { version } => payload.version(TAG_1, *version)?,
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
            for row in *rows {
                payload.field(TAG_5, &[row.kind.number()])?;
            }
            for row in *rows {
                payload.field(TAG_6, row.website.as_str().as_bytes())?;
            }
            for row in *rows {
                payload.version(TAG_7, row.version)?;
            }
        }
        Answer::Versions { versions, more } => {
            if versions.len() > MOST_ROWS {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            for version in *versions {
                payload.version(TAG_1, version.number)?;
            }
            for version in *versions {
                payload.field(TAG_2, &version.saved_at.to_be_bytes())?;
            }
            payload.field(TAG_3, &[u8::from(*more)])?;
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
        Kind::Create => {
            let (id, version) = target(&mut fields)?;
            Reply::Created { id, version }
        }
        Kind::Reveal => {
            let length = fields.last_value(TAG_1, &PASSWORD)?;
            return Ok(Reply::Value { length });
        }
        Kind::SetValue | Kind::Edit | Kind::Delete | Kind::Restore => Reply::Changed {
            version: version(&mut fields, TAG_1)?.ok_or(fields.invalid())?,
        },
        Kind::List => rows(&mut fields)?,
        Kind::Versions => versions(&mut fields)?,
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

/// Reads the rows of a list: all ids, then as many names and usernames, whether more rows follow, and
/// as many kinds, websites and versions.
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
    let mut usernames = Vec::new();
    for _ in &ids {
        usernames.push(text(fields, TAG_3, &USERNAME)?);
    }
    let more = flag(fields, TAG_4)?;
    let mut kinds = Vec::new();
    for _ in &ids {
        kinds.push(record_kind(fields, TAG_5)?);
    }
    let mut websites = Vec::new();
    for _ in &ids {
        websites.push(text(fields, TAG_6, &WEBSITE)?);
    }
    let mut rows = Vec::new();
    let texts = names.into_iter().zip(usernames).zip(websites);
    for ((id, kind), ((name, username), website)) in ids.into_iter().zip(kinds).zip(texts) {
        rows.push(Row {
            id,
            kind,
            name,
            username,
            website,
            version: version(fields, TAG_7)?.ok_or(fields.invalid())?,
        });
    }
    Ok(Reply::Rows { rows, more })
}

/// Reads the versions of a login: all numbers, which have to rise, then as many times.
fn versions<R: Read>(fields: &mut Fields<'_, R>) -> Result<Reply, FrameError> {
    let mut numbers: Vec<VersionNumber> = Vec::new();
    while numbers.len() < MOST_ROWS
        && let Some(number) = version(fields, TAG_1)?
    {
        if numbers
            .last()
            .is_some_and(|last| last.get() >= number.get())
        {
            return Err(fields.invalid());
        }
        numbers.push(number);
    }
    let mut versions = Vec::new();
    for number in numbers {
        versions.push(Version {
            number,
            saved_at: u64::from_be_bytes(fields.required(TAG_2)?),
        });
    }
    let more = flag(fields, TAG_3)?;
    Ok(Reply::Versions { versions, more })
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
