//! The hello and setup, each with its reply (ADR 0060 sections 2 and 3, and its amendment of
//! 2026-12-31 for 0.0.1). Any other kind of message is refused like an unknown one.

use std::io::{self, Read, Write};

use crate::BUILD;
use crate::frame::{CODE, Fields, FrameError, Kind, REFUSAL, Rule, write_frame};

const HELLO: Kind = Kind(0x0001, 0..=256);
const HELLO_REPLY: Kind = Kind(0x8001, 0..=2_048);
const SETUP: Kind = Kind(0x0060, 0..=0);
const SETUP_REPLY: Kind = Kind(0x8060, 0..=4_096);

/// The operation id of the hello, the first frame of a connection. Each later one is one higher.
const HELLO_OP_ID: u64 = 1;
/// The client kind of the command line, the only one of 0.0.1.
const COMMAND_LINE: u16 = 1;

/// The tags of the eight fields that every reply carries after its code. Those beside the state, its
/// reason and its detail are 0 in 0.0.1, which has no backup and no notice.
const BACKUP_STALE: u16 = 0x0004;
const NOTICE: u16 = 0x0005;
const VAULT_STATE: u16 = 0x0006;
const STATE_REASON: u16 = 0x0007;
const STATE_DETAIL: u16 = 0x0008;
const BACKUP_FAILED: u16 = 0x0009;
const CHECK_PENDING: u16 = 0x000A;
const COPY2_STALE: u16 = 0x000B;
/// The tags of the hello. Its reply carries the build too.
const HELLO_BUILD: u16 = 0x0010;
const CLIENT_KIND: u16 = 0x0011;

/// What a refusal frame says. `kexatd` closes the connection after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// `kexat` and `kexatd` have different builds or protocol versions.
    ClientOutdated,
    /// The frame breaks a rule of the format.
    InvalidRequest,
}

impl Refusal {
    /// The number of the code (ADR 0060 section 2).
    pub(crate) const fn number(self) -> u16 {
        match self {
            Self::ClientOutdated => 1,
            Self::InvalidRequest => 2,
        }
    }

    /// The refusal with this number, or `None` for a code that no refusal frame carries.
    const fn from_number(number: u16) -> Option<Self> {
        match number {
            1 => Some(Self::ClientOutdated),
            2 => Some(Self::InvalidRequest),
            _ => None,
        }
    }
}

/// The states of the vault that 0.0.1 has (ADR 0060, amendment of 2026-12-31, point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultState {
    /// There is no vault yet.
    Uninitialized,
    /// Something is in the place of the vault, and it does not open.
    Degraded(Fault),
    /// The vault is open.
    Unlocked,
}

impl VaultState {
    /// The state, its reason and its detail as a reply carries them.
    const fn numbers(self) -> (u16, u16, u32) {
        match self {
            Self::Uninitialized => (1, 0, 0),
            Self::Degraded(Fault { reason, detail }) => (2, reason, detail),
            Self::Unlocked => (6, 0, 0),
        }
    }

    /// The state with these numbers, or `None` if 0.0.1 does not have it.
    fn from_numbers(state: u16, reason: u16, detail: u32) -> Option<Self> {
        match (state, reason, detail) {
            (1, 0, 0) => Some(Self::Uninitialized),
            (2, _, _) => Fault::new(reason, detail).map(Self::Degraded),
            (6, 0, 0) => Some(Self::Unlocked),
            _ => None,
        }
    }
}

/// Why a vault does not open, by the numbers of ADR 0060 section 2, state reasons and state detail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    reason: u16,
    detail: u32,
}

impl Fault {
    /// The fault with these numbers, or `None` if 0.0.1 does not have it. Reason 4, missing data, has
    /// the check that the key file failed as its detail; 5 is a damaged database, 10 an unknown format,
    /// 11 the runtime guard, 12 any other cause and 13 a SQLCipher that did not start.
    #[must_use]
    pub const fn new(reason: u16, detail: u32) -> Option<Self> {
        match (reason, detail) {
            (4, 0..=12) | (5 | 10..=13, 0) => Some(Self { reason, detail }),
            _ => None,
        }
    }
}

/// Why `kexatd` did not set up a vault. The connection stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupError {
    /// A vault is open already. Setup has no field that could be wrong, so the code `invalid_request`
    /// has this one meaning in its reply.
    VaultExists,
    /// Something is in the place of the vault, and it does not open. The state in the reply to the
    /// hello says why.
    VaultLocked,
    /// The vault could not be written.
    StorageError,
    /// The system gave no random bytes.
    RandomError,
}

impl SetupError {
    /// The number of the code (ADR 0060 section 2).
    const fn number(self) -> u16 {
        match self {
            Self::VaultExists => 2,
            Self::VaultLocked => 3,
            Self::StorageError => 17,
            Self::RandomError => 28,
        }
    }

    /// The outcome of setup with this code, or `None` for a code that setup does not give.
    const fn outcome(code: u16) -> Option<Result<(), Self>> {
        match code {
            0 => Some(Ok(())),
            2 => Some(Err(Self::VaultExists)),
            3 => Some(Err(Self::VaultLocked)),
            17 => Some(Err(Self::StorageError)),
            28 => Some(Err(Self::RandomError)),
            _ => None,
        }
    }
}

/// Why there is no reply to a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyError {
    /// `kexatd` refused the request, or its reply to the hello has another build.
    Refused(Refusal),
    /// The reply was not read. The caller closes the connection.
    Frame(FrameError),
}

impl From<FrameError> for ReplyError {
    /// Keeps the error as it is.
    fn from(error: FrameError) -> Self {
        Self::Frame(error)
    }
}

/// Writes the hello of this build, the first frame of a connection.
///
/// # Errors
///
/// The error of `writer`.
pub fn write_hello(writer: &mut impl Write) -> io::Result<()> {
    let (build, client): (&[u8], &[u8]) = (&BUILD.to_be_bytes(), &COMMAND_LINE.to_be_bytes());
    let fields = [(HELLO_BUILD, build), (CLIENT_KIND, client)];
    write_frame(writer, HELLO.0, HELLO_OP_ID, fields.into_iter())
}

/// Reads the hello. The build has to be the own one, the client is the command line, and a session
/// label is refused (ADR 0060, amendment of 2026-12-31, point 3). The build is checked last (section 3).
///
/// # Errors
///
/// The first rule that the frame breaks, and [`FrameError::Outdated`] for another build. The caller
/// answers with [`write_refusal`](crate::frame::write_refusal) and closes the connection.
pub fn read_hello(reader: &mut impl Read) -> Result<(), FrameError> {
    let (_, mut fields) = Fields::open(reader, &[HELLO], HELLO_OP_ID)?;
    let build = fields.field(HELLO_BUILD, |bytes| Some(u32::from_be_bytes(bytes)))?;
    fields.field(CLIENT_KIND, |bytes| {
        (u16::from_be_bytes(bytes) == COMMAND_LINE).then_some(())
    })?;
    fields.finish()?;
    match build {
        BUILD => Ok(()),
        _ => Err(FrameError::Outdated { op_id: HELLO_OP_ID }),
    }
}

/// Writes the reply to the hello. `state` is the state of the vault now.
///
/// # Errors
///
/// The error of `writer`.
pub fn write_hello_reply(writer: &mut impl Write, state: VaultState) -> io::Result<()> {
    let own: [(u16, &[u8]); 1] = [(HELLO_BUILD, &BUILD.to_be_bytes())];
    write_reply(writer, HELLO_REPLY.0, HELLO_OP_ID, 0, state, &own)
}

/// Reads the reply to the hello and returns the state of the vault.
///
/// # Errors
///
/// [`ReplyError::Refused`] for a refusal frame, and with [`Refusal::ClientOutdated`] for a reply of
/// another build. [`ReplyError::Frame`] with the first rule that the frame breaks.
pub fn read_hello_reply(reader: &mut impl Read) -> Result<VaultState, ReplyError> {
    let mut fields = open_reply(reader, HELLO_REPLY, HELLO_OP_ID)?;
    let ((), state) = common_fields(&mut fields, |code| (code == 0).then_some(()))?;
    let build = fields.field(HELLO_BUILD, |bytes| Some(u32::from_be_bytes(bytes)))?;
    let state = state.ok_or(fields.invalid(Rule::Value))?;
    fields.finish()?;
    match build {
        BUILD => Ok(state),
        _ => Err(ReplyError::Refused(Refusal::ClientOutdated)),
    }
}

/// Writes the request to set up a vault. `op_id` is one more than that of the request before it.
///
/// # Errors
///
/// The error of `writer`.
pub fn write_setup(writer: &mut impl Write, op_id: u64) -> io::Result<()> {
    write_frame(writer, SETUP.0, op_id, [].into_iter())
}

/// Reads the request to set up a vault, which has no field and has to have the id `op_id`.
///
/// # Errors
///
/// The first rule that the frame breaks. The caller answers as after [`read_hello`].
pub fn read_setup(reader: &mut impl Read, op_id: u64) -> Result<(), FrameError> {
    let (_, fields) = Fields::open(reader, &[SETUP], op_id)?;
    fields.finish()
}

/// Writes the reply to setup. `state` is the state of the vault after it.
///
/// # Errors
///
/// The error of `writer`.
pub fn write_setup_reply(
    writer: &mut impl Write,
    op_id: u64,
    state: VaultState,
    outcome: Result<(), SetupError>,
) -> io::Result<()> {
    let code = outcome.map_or_else(SetupError::number, |()| 0);
    write_reply(writer, SETUP_REPLY.0, op_id, code, state, &[])
}

/// Reads the reply to the setup request with the id `op_id` and returns the outcome of setup.
///
/// # Errors
///
/// [`ReplyError::Refused`] for a refusal frame, and [`ReplyError::Frame`] with the first rule that the
/// frame breaks.
pub fn read_setup_reply(
    reader: &mut impl Read,
    op_id: u64,
) -> Result<Result<(), SetupError>, ReplyError> {
    let mut fields = open_reply(reader, SETUP_REPLY, op_id)?;
    let (outcome, state) = common_fields(&mut fields, SetupError::outcome)?;
    state.ok_or(fields.invalid(Rule::Value))?;
    fields.finish()?;
    Ok(outcome)
}

/// Writes a reply: the code, the eight fields of every reply, then `own`, the fields of its kind. It
/// fails as `writer` does.
fn write_reply(
    writer: &mut impl Write,
    kind: u16,
    op_id: u64,
    code: u16,
    state: VaultState,
    own: &[(u16, &[u8])],
) -> io::Result<()> {
    let (state, reason, detail) = state.numbers();
    let common: [(u16, &[u8]); 9] = [
        (CODE, &code.to_be_bytes()),
        (BACKUP_STALE, &[0]),
        (NOTICE, &[0]),
        (VAULT_STATE, &state.to_be_bytes()),
        (STATE_REASON, &reason.to_be_bytes()),
        (STATE_DETAIL, &detail.to_be_bytes()),
        (BACKUP_FAILED, &[0; 2]),
        (CHECK_PENDING, &[0]),
        (COPY2_STALE, &[0]),
    ];
    write_frame(writer, kind, op_id, common.iter().chain(own).copied())
}

/// Goes on to the fields of a reply of the kind `kind`, or fails with the first rule that its header
/// breaks. A refusal frame, which can take the place of every reply, is read to its end and is an error.
fn open_reply<R: Read>(
    reader: &mut R,
    kind: Kind,
    op_id: u64,
) -> Result<Fields<'_, R>, ReplyError> {
    let (number, mut fields) = Fields::open(reader, &[REFUSAL, kind], op_id)?;
    if number != REFUSAL.0 {
        return Ok(fields);
    }
    let decode = |bytes| Refusal::from_number(u16::from_be_bytes(bytes));
    let refusal = fields.field(CODE, decode)?;
    fields.finish()?;
    Err(ReplyError::Refused(refusal))
}

/// Reads the code of a reply with `decode`, then the eight fields of every reply, or fails with the
/// first rule that one of them breaks. The state is `None` if its three numbers do not go together: a
/// rule on several fields is checked after the last one (ADR 0060 section 1, step 7), by the caller.
fn common_fields<R: Read, T>(
    fields: &mut Fields<'_, R>,
    decode: impl FnOnce(u16) -> Option<T>,
) -> Result<(T, Option<VaultState>), FrameError> {
    let code = fields.field(CODE, |bytes| decode(u16::from_be_bytes(bytes)))?;
    fields.field(BACKUP_STALE, zero::<1>)?;
    fields.field(NOTICE, zero::<1>)?;
    let state = fields.field(VAULT_STATE, |bytes| {
        Some(u16::from_be_bytes(bytes)).filter(|state| matches!(state, 1 | 2 | 6))
    })?;
    let reason = fields.field(STATE_REASON, |bytes| {
        Some(u16::from_be_bytes(bytes)).filter(|reason| matches!(reason, 0 | 4 | 5 | 10..=13))
    })?;
    let detail = fields.field(STATE_DETAIL, |bytes| {
        Some(u32::from_be_bytes(bytes)).filter(|detail| *detail <= 12)
    })?;
    fields.field(BACKUP_FAILED, zero::<2>)?;
    fields.field(CHECK_PENDING, zero::<1>)?;
    fields.field(COPY2_STALE, zero::<1>)?;
    Ok((code, VaultState::from_numbers(state, reason, detail)))
}

/// Accepts only the value 0.
fn zero<const N: usize>(bytes: [u8; N]) -> Option<()> {
    (bytes == [0; N]).then_some(())
}
