//! The hello, setup, the saving of a login, the list of the logins, and the showing, the change and the
//! deletion of one, each with its reply
//! (ADR 0060 sections 2 and 3, and its amendments for 0.0.1). Any other kind of message is refused like an
//! unknown one.

use std::io::{self, Read, Write};
use std::iter;
use std::ops::RangeInclusive;
use std::slice;

use kexat_types::{LONGEST_MASTER_PASSWORD, MasterPassword, SHORTEST_MASTER_PASSWORD};

use crate::BUILD;
use crate::frame::{
    CLIENT_OUTDATED, CODE, Fields, FrameError, INVALID_REQUEST, Kind, REFUSAL, Rule, write_frame,
    write_frame_with_secrets,
};

const HELLO: Kind = Kind(0x0001, 0..=256);
const HELLO_REPLY: Kind = Kind(0x8001, 0..=2_048);
const SETUP: Kind = Kind(0x0060, 0..=512);
const SETUP_REPLY: Kind = Kind(0x8060, 0..=4_096);
const CREATE_SECRET: Kind = Kind(0x0013, 0..=262_144);
const CREATE_SECRET_REPLY: Kind = Kind(0x8013, 0..=131_072);
const LIST: Kind = Kind(0x0061, 0..=4_096);
const LIST_REPLY: Kind = Kind(0x8061, 0..=131_072);
const REVEAL: Kind = Kind(0x0018, 0..=4_096);
const REVEAL_REPLY: Kind = Kind(0x8018, 0..=131_072);
const SET_VALUE: Kind = Kind(0x0014, 0..=131_072);
const SET_VALUE_REPLY: Kind = Kind(0x8014, 0..=131_072);
const DELETE_ITEM: Kind = Kind(0x0016, 0..=4_096);
const DELETE_ITEM_REPLY: Kind = Kind(0x8016, 0..=131_072);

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
/// The tags of the master password in every request after the hello, and of its second entry in setup. It
/// comes after every other secret (ADR 0060, amendment of 2027-01-01 on the master password, point 3).
const MASTER_PASSWORD: u16 = 0x0020;
const AGAIN: u16 = 0x0021;
/// The tags of the request to save a login, and of the same fields in the requests to show, change or delete
/// one and in their replies.
/// The secrets have the highest ones, so the frame rules on every other field have been checked before one is
/// read (ADR 0060, amendment of 2026-12-31, point 2).
const NAME: u16 = 0x0010;
const USERNAME: u16 = 0x0011;
const PASSWORD: u16 = 0x0015;
/// The tag of the second entry of the new password in the request to change a login (ADR 0060, amendment
/// "`set_value` and `delete_item` in 0.0.1", point 1).
const PASSWORD_AGAIN: u16 = 0x0016;
/// The tag of the one own field of its reply, of the optional field of the request for the list, and of the
/// first repeated field of a part of the list.
const ITEM_ID: u16 = 0x0010;
/// The tags of the other fields of a part of the list. The nth id, name and username belong together.
const LISTED_NAME: u16 = 0x0011;
const LISTED_USERNAME: u16 = 0x0012;
const MORE: u16 = 0x0013;

/// The number of bytes that a name and a username can have (the same point).
const NAME_LENGTHS: RangeInclusive<usize> = 1..=256;
const USERNAME_LENGTHS: RangeInclusive<usize> = 0..=256;
/// The number of bytes of the longest password (the same point). The shortest has one.
pub const LONGEST_PASSWORD: usize = 1_024;
const PASSWORD_LENGTHS: RangeInclusive<usize> = 1..=LONGEST_PASSWORD;
/// The most logins in one part of the list (the same point), and the most usernames in the reply to the
/// request to show a login (ADR 0060, amendment "`reveal` in 0.0.1", point 1).
pub const MOST_LISTED: usize = 100;

/// The codes of the replies to these requests when no login fits, and when the request does not say which one
/// is meant.
const NOTHING_AVAILABLE: u16 = 4;
const AMBIGUOUS_SECRET: u16 = 6;
/// The code of the reply to the request to change a login when the two entries of the new password differ.
const ENTRIES_DIFFER: u16 = 31;

/// The states of the vault that 0.0.1 has (ADR 0060, amendment of 2027-01-01 on the master password,
/// point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultState {
    /// There is no vault yet.
    Uninitialized,
    /// Something is in the place of the vault, and it does not open.
    Degraded(Fault),
    /// A vault is there and closed. That does not mean that it is in good order.
    Locked,
}

impl VaultState {
    /// The state, its reason and its detail as a reply carries them.
    const fn numbers(self) -> (u16, u16, u32) {
        match self {
            Self::Uninitialized => (1, 0, 0),
            Self::Degraded(Fault { reason, detail }) => (2, reason, detail),
            Self::Locked => (3, 0, 0),
        }
    }

    /// The state with these numbers, or `None` if 0.0.1 does not have it.
    fn from_numbers(state: u16, reason: u16, detail: u32) -> Option<Self> {
        match (state, reason, detail) {
            (1, 0, 0) => Some(Self::Uninitialized),
            (2, _, _) => Fault::new(reason, detail).map(Self::Degraded),
            (3, 0, 0) => Some(Self::Locked),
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

    /// The number of the reason.
    #[must_use]
    pub const fn reason(self) -> u16 {
        self.reason
    }
}

/// Why `kexatd` did not set up a vault. The connection stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupError {
    /// A vault is there that this setup did not make. The code `invalid_request` has this one meaning in
    /// the reply to setup: a frame with a wrong field gets a refusal frame (ADR 0060, amendment of
    /// 2027-01-01 on the master password, points 1 and 6).
    VaultExists,
    /// Something is in the place of the vault, and it does not open. The state beside this
    /// error says why.
    VaultLocked,
    /// This setup left no vault that opens, and no other error fits (ADR 0060, amendment of 2027-01-01
    /// on the first two programs, point 2).
    StorageError,
    /// The two entries of the master password are not the same. Nothing was written.
    EntriesDiffer,
}

impl SetupError {
    /// The number of the code (ADR 0060 section 2).
    const fn number(self) -> u16 {
        match self {
            Self::VaultExists => 2,
            Self::VaultLocked => 3,
            Self::StorageError => 17,
            Self::EntriesDiffer => 31,
        }
    }

    /// The outcome of setup with this code, or `None` for a code that setup does not give.
    const fn outcome(code: u16) -> Option<Result<(), Self>> {
        match code {
            0 => Some(Ok(())),
            2 => Some(Err(Self::VaultExists)),
            3 => Some(Err(Self::VaultLocked)),
            17 => Some(Err(Self::StorageError)),
            31 => Some(Err(Self::EntriesDiffer)),
            _ => None,
        }
    }
}

/// Whether the reply to setup can have `outcome` beside `state`, the state after the call (ADR 0060,
/// amendment of 2027-01-01 on the master password, point 6).
const fn go_together(outcome: Result<(), SetupError>, state: VaultState) -> bool {
    matches!(
        (outcome, state),
        (Ok(()) | Err(SetupError::VaultExists), VaultState::Locked)
            | (Err(SetupError::VaultLocked), VaultState::Degraded(_))
            | (
                Err(SetupError::StorageError),
                VaultState::Uninitialized | VaultState::Degraded(_)
            )
            | (Err(SetupError::EntriesDiffer), VaultState::Uninitialized)
    )
}

/// Why `kexatd` did not save a login, or does not know whether it did. The connection stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateError {
    /// The name or the username is a text that cannot be saved.
    InvalidRequest,
    /// No vault can be opened. The state beside this error says whether there is one.
    VaultLocked,
    /// The vault failed, and nobody knows whether the login was saved.
    StorageError,
    /// A saved login has this name and this username already.
    LoginExists,
    /// The encrypted key in the key file did not open: the master password is wrong, or the key file is
    /// damaged. Nobody can tell which (ADR 0060, amendment of 2027-01-01 on the master password, point 5).
    KeyNotOpened,
}

impl CreateError {
    /// The number of the code (ADR 0060 section 2 and its amendments).
    const fn number(self) -> u16 {
        match self {
            Self::InvalidRequest => 2,
            Self::VaultLocked => 3,
            Self::StorageError => 17,
            Self::LoginExists => 29,
            Self::KeyNotOpened => 30,
        }
    }

    /// The outcome with this code, or `None` for a code that this call does not give.
    const fn outcome(code: u16) -> Option<Result<(), Self>> {
        match code {
            0 => Some(Ok(())),
            2 => Some(Err(Self::InvalidRequest)),
            3 => Some(Err(Self::VaultLocked)),
            17 => Some(Err(Self::StorageError)),
            29 => Some(Err(Self::LoginExists)),
            30 => Some(Err(Self::KeyNotOpened)),
            _ => None,
        }
    }
}

/// Whether the reply to the request to save a login can have `answer` beside `state`, the state after the
/// call (ADR 0060, amendment of 2027-01-01 on the master password, point 7). After a failure of the vault
/// each state is possible, none included: its folder can be gone.
const fn answer_fits(answer: Result<[u8; 16], CreateError>, state: VaultState) -> bool {
    matches!(
        (answer, state),
        (
            Ok(_)
                | Err(CreateError::InvalidRequest
                    | CreateError::LoginExists
                    | CreateError::KeyNotOpened),
            VaultState::Locked
        ) | (
            Err(CreateError::VaultLocked),
            VaultState::Uninitialized | VaultState::Degraded(_)
        ) | (Err(CreateError::StorageError), _)
    )
}

/// Why `kexatd` gives no part of the list, or does not do what a request to show, change or delete a login asks
/// for. The connection stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListError {
    /// No vault can be opened. The state beside this error says whether there is one.
    VaultLocked,
    /// The system refused a step, the vault is no longer in its place, or the list cannot go on. After a
    /// request to change or delete a login nobody knows whether that was done.
    StorageError,
    /// As [`CreateError::KeyNotOpened`].
    KeyNotOpened,
}

impl ListError {
    /// The number of the code (ADR 0060 section 2).
    const fn number(self) -> u16 {
        match self {
            Self::VaultLocked => 3,
            Self::StorageError => 17,
            Self::KeyNotOpened => 30,
        }
    }

    /// The outcome with this code, or `None` for a code that this call does not give.
    const fn outcome(code: u16) -> Option<Result<(), Self>> {
        match code {
            0 => Some(Ok(())),
            3 => Some(Err(Self::VaultLocked)),
            17 => Some(Err(Self::StorageError)),
            30 => Some(Err(Self::KeyNotOpened)),
            _ => None,
        }
    }
}

/// Whether the reply to the request for the list, or to show, change or delete a login, can have `outcome` beside `state`,
/// the state after the call (ADR 0060, amendment of 2027-01-01 on the master password, point 7, and amendment
/// "`reveal` in 0.0.1", point 4; amendment "`set_value` and `delete_item` in 0.0.1", point 4).
const fn list_fits(outcome: Result<(), ListError>, state: VaultState) -> bool {
    matches!(
        (outcome, state),
        (Ok(()) | Err(ListError::KeyNotOpened), VaultState::Locked)
            | (
                Err(ListError::VaultLocked),
                VaultState::Uninitialized | VaultState::Degraded(_)
            )
            | (Err(ListError::StorageError), _)
    )
}

/// A saved login as the list shows it. It has no password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedLogin {
    /// The item id.
    pub id: [u8; 16],
    /// The name, 1 to 256 bytes.
    pub name: String,
    /// The username, up to 256 bytes. It is empty for a login without one.
    pub username: String,
}

/// A part of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListPart {
    /// The logins, at most [`MOST_LISTED`], with rising ids.
    pub logins: Vec<ListedLogin>,
    /// Whether the list goes on after the last login of this part.
    pub more: bool,
}

impl ListPart {
    /// Whether this part can follow the login with the id `after`, or start the list. Each id is higher
    /// than the one before, so no login comes twice, and a list that goes on has a login to go on from. So
    /// a client that asks for one part after the other comes to an end.
    fn follows(&self, after: Option<[u8; 16]>) -> bool {
        let ids = self.logins.iter().map(|login| Some(login.id));
        let before = iter::once(after).chain(ids.clone());
        before.zip(ids).all(|(before, id)| before < id) && !(self.more && self.logins.is_empty())
    }

    /// Whether a reply can carry this part after some login.
    fn can_be_sent(&self) -> bool {
        let in_bounds = |login: &ListedLogin| {
            NAME_LENGTHS.contains(&login.name.len())
                && USERNAME_LENGTHS.contains(&login.username.len())
        };
        self.logins.len() <= MOST_LISTED && self.logins.iter().all(in_bounds) && self.follows(None)
    }
}

/// What a search for a login to show has found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Revealed {
    /// No saved login fits.
    None,
    /// One login fits. Its password is in the buffer that the caller lends.
    One {
        /// The username, up to 256 bytes. It is empty for a login without one.
        username: String,
        /// The number of bytes of the password, which are the first ones of the buffer.
        password_length: usize,
    },
    /// Several logins fit. These are their usernames, 2 to [`MOST_LISTED`], or none for more logins.
    Several(Vec<String>),
}

impl Revealed {
    /// The number of the code (ADR 0060 section 2).
    const fn number(&self) -> u16 {
        match self {
            Self::None => NOTHING_AVAILABLE,
            Self::One { .. } => 0,
            Self::Several(_) => AMBIGUOUS_SECRET,
        }
    }

    /// The usernames that the reply carries.
    fn usernames(&self) -> &[String] {
        match self {
            Self::None => &[],
            Self::One { username, .. } => slice::from_ref(username),
            Self::Several(usernames) => usernames,
        }
    }
}

/// A call that changes a saved login.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// To replace the password.
    SetValue,
    /// To delete the login.
    DeleteItem,
}

impl Edit {
    /// The kind of the reply.
    const fn reply(self) -> Kind {
        match self {
            Self::SetValue => SET_VALUE_REPLY,
            Self::DeleteItem => DELETE_ITEM_REPLY,
        }
    }
}

/// What came of a request to change or delete a login.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edited {
    /// The one login was changed or deleted.
    Done,
    /// No saved login has the name, or the request has bytes that no login can have. Nothing was changed.
    NoLogin,
    /// The name has saved logins, and the request does not name one of them in full. Nothing was changed.
    /// These are their usernames, 1 to [`MOST_LISTED`], or none for more logins.
    NotInFull(Vec<String>),
    /// The two entries of the new password are not the same. Nothing was changed. Only [`Edit::SetValue`] can
    /// have this answer.
    EntriesDiffer,
}

impl Edited {
    /// The number of the code (ADR 0060 section 2).
    const fn number(&self) -> u16 {
        match self {
            Self::Done => 0,
            Self::NoLogin => NOTHING_AVAILABLE,
            Self::NotInFull(_) => AMBIGUOUS_SECRET,
            Self::EntriesDiffer => ENTRIES_DIFFER,
        }
    }

    /// The usernames that the reply carries.
    fn usernames(&self) -> &[String] {
        match self {
            Self::Done | Self::NoLogin | Self::EntriesDiffer => &[],
            Self::NotInFull(usernames) => usernames,
        }
    }
}

/// The login that a request names. Both texts are bytes as they came: one that no login can have is not found
/// (ADR 0060, amendment "`reveal` in 0.0.1", point 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The name, 1 to 256 bytes.
    pub name: Vec<u8>,
    /// The username, up to 256 bytes and empty for the login without one, or `None` if the request has none.
    pub username: Option<Vec<u8>>,
}

/// A request that follows the hello. Its secrets are in the three buffers that the caller of [`read_request`]
/// has lent, and a length here says how many bytes at the start of one of them belong to the secret.
#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    /// To set up a vault. Whether the two entries are the same is for `kexatd` to check, which answers with
    /// [`SetupError::EntriesDiffer`] if not.
    Setup {
        /// The length of the first entry, which is in `master_password`.
        master_password_length: usize,
        /// The length of the second entry, which is in `secret`.
        again_length: usize,
    },
    /// To save a login.
    CreateSecret {
        /// The login, whose password is in `secret`.
        login: NewLogin,
        /// The length of the master password, which is in `master_password`.
        master_password_length: usize,
    },
    /// To list logins.
    List {
        /// The item id after which the list goes on, or `None` for a list from the start.
        after: Option<[u8; 16]>,
        /// The length of the master password, which is in `master_password`.
        master_password_length: usize,
    },
    /// To show a login.
    Reveal {
        /// The login, with any username if it names none.
        target: Target,
        /// The length of the master password, which is in `master_password`.
        master_password_length: usize,
    },
    /// To replace the password of a login. Whether the two entries of the new one are the same is for `kexatd`
    /// to check, which answers with [`Edited::EntriesDiffer`] if not.
    SetValue {
        /// The login.
        target: Target,
        /// The length of the first entry of the new password, which is in `secret`.
        password_length: usize,
        /// The length of the second entry, which is in `again`.
        again_length: usize,
        /// The length of the master password, which is in `master_password`.
        master_password_length: usize,
    },
    /// To delete a login.
    DeleteItem {
        /// The login.
        target: Target,
        /// The length of the master password, which is in `master_password`.
        master_password_length: usize,
    },
}

/// The login of a request to save one. Its password is in the buffer that the caller of [`read_request`]
/// has lent.
///
/// The name and the username are bytes as they came, with a length that is allowed. Whether they are
/// UTF-8 without control characters is for `kexatd` to check, which answers with
/// [`CreateError::InvalidRequest`] if not (ADR 0060, amendment of 2026-12-31, point 2).
#[derive(Debug, PartialEq, Eq)]
pub struct NewLogin {
    /// The name, 1 to 256 bytes.
    pub name: Vec<u8>,
    /// The username, up to 256 bytes.
    pub username: Vec<u8>,
    /// The number of bytes of the password, which are the first ones of the buffer.
    pub password_length: usize,
}

/// Why there is no reply to a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyError {
    /// `kexat` and `kexatd` have different builds or protocol versions.
    Outdated,
    /// `kexatd` refused the request, because its frame breaks a rule of the format.
    Refused,
    /// The reply was not read. The caller closes the connection.
    Frame(FrameError),
}

impl From<FrameError> for ReplyError {
    /// Gives another protocol version the same name as another build, and keeps every other error.
    fn from(error: FrameError) -> Self {
        match error {
            FrameError::Outdated { .. } => Self::Outdated,
            error => Self::Frame(error),
        }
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
        (bytes == COMMAND_LINE.to_be_bytes()).then_some(())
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
    write_reply(writer, HELLO_REPLY.0, HELLO_OP_ID, 0, state, &own, &[])
}

/// Reads the reply to the hello and returns the state of the vault.
///
/// # Errors
///
/// [`ReplyError::Outdated`] for another build, [`ReplyError::Refused`] for a refused request and
/// [`ReplyError::Frame`] with the first rule that the frame breaks.
pub fn read_hello_reply(reader: &mut impl Read) -> Result<VaultState, ReplyError> {
    let mut fields = open_reply(reader, HELLO_REPLY, HELLO_OP_ID)?;
    let ((), state) = common_fields(&mut fields, |code| (code == 0).then_some(()))?;
    let build = fields.field(HELLO_BUILD, |bytes| Some(u32::from_be_bytes(bytes)))?;
    let state = state.ok_or(fields.invalid(Rule::Value))?;
    fields.finish()?;
    match build {
        BUILD => Ok(state),
        _ => Err(ReplyError::Outdated),
    }
}

/// Writes the request to set up a vault with the two entries of its master password, which nobody has
/// compared yet. `op_id` is one more than that of the request before it. Each entry goes to `writer`
/// straight from the memory of the caller, in a call of its own, and is copied nowhere here.
///
/// # Errors
///
/// The error of `writer`.
pub fn write_setup(
    writer: &mut impl Write,
    op_id: u64,
    master_password: &MasterPassword<'_>,
    again: &MasterPassword<'_>,
) -> io::Result<()> {
    let secrets = [
        (MASTER_PASSWORD, master_password.expose()),
        (AGAIN, again.expose()),
    ];
    write_frame_with_secrets(writer, SETUP.0, op_id, [].into_iter(), &secrets)
}

/// Writes the request to save a login. `op_id` is one more than that of the request before it. Both
/// passwords go to `writer` as in [`write_setup`].
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] with nothing written for a name, a username or a password with a length
/// that [`read_request`] would refuse. Else the error of `writer`.
pub fn write_create_secret(
    writer: &mut impl Write,
    op_id: u64,
    name: &str,
    username: &str,
    password: &[u8],
    master_password: &MasterPassword<'_>,
) -> io::Result<()> {
    if !(NAME_LENGTHS.contains(&name.len())
        && USERNAME_LENGTHS.contains(&username.len())
        && PASSWORD_LENGTHS.contains(&password.len()))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let fields = [(NAME, name.as_bytes()), (USERNAME, username.as_bytes())].into_iter();
    let secrets = [
        (PASSWORD, password),
        (MASTER_PASSWORD, master_password.expose()),
    ];
    write_frame_with_secrets(writer, CREATE_SECRET.0, op_id, fields, &secrets)
}

/// Writes the request for a part of the list: the logins after the one with the item id `after`, or from the
/// start. `op_id` is one more than that of the request before it. The master password goes to `writer` as in
/// [`write_setup`].
///
/// # Errors
///
/// The error of `writer`.
pub fn write_list(
    writer: &mut impl Write,
    op_id: u64,
    after: Option<[u8; 16]>,
    master_password: &MasterPassword<'_>,
) -> io::Result<()> {
    let after = after.as_ref().map(|id| (ITEM_ID, id.as_slice()));
    let secrets = [(MASTER_PASSWORD, master_password.expose())];
    write_frame_with_secrets(writer, LIST.0, op_id, after.into_iter(), &secrets)
}

/// Writes the request to show the login with this name and this username. An empty username means the login
/// without one, and `None` any username. `op_id` is one more than that of the request before it. The master
/// password goes to `writer` as in [`write_setup`].
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] with nothing written for a name or a username with a length that
/// [`read_request`] would refuse. Else the error of `writer`.
pub fn write_reveal(
    writer: &mut impl Write,
    op_id: u64,
    name: &str,
    username: Option<&str>,
    master_password: &MasterPassword<'_>,
) -> io::Result<()> {
    let secrets = [(MASTER_PASSWORD, master_password.expose())];
    write_targeted(writer, REVEAL.0, op_id, name, username, &secrets)
}

/// Writes the request to replace the password of the login with this name and this username. An empty username
/// means the login without one, and `None` that the login is the only one with the name and has none. `op_id`
/// is one more than that of the request before it. `passwords` are the two entries of the new password, and it
/// is for `kexatd` to compare them. They and the master password go to `writer` as in [`write_setup`].
///
/// # Errors
///
/// As [`write_create_secret`].
pub fn write_set_value(
    writer: &mut impl Write,
    op_id: u64,
    name: &str,
    username: Option<&str>,
    passwords: [&[u8]; 2],
    master_password: &MasterPassword<'_>,
) -> io::Result<()> {
    if !passwords
        .iter()
        .all(|entry| PASSWORD_LENGTHS.contains(&entry.len()))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let [password, again] = passwords;
    let secrets = [
        (PASSWORD, password),
        (PASSWORD_AGAIN, again),
        (MASTER_PASSWORD, master_password.expose()),
    ];
    write_targeted(writer, SET_VALUE.0, op_id, name, username, &secrets)
}

/// Writes the request to delete the login with this name and this username, which mean the same as in
/// [`write_set_value`]. `op_id` is one more than that of the request before it. The master password goes to
/// `writer` as in [`write_setup`].
///
/// # Errors
///
/// As [`write_reveal`].
pub fn write_delete_item(
    writer: &mut impl Write,
    op_id: u64,
    name: &str,
    username: Option<&str>,
    master_password: &MasterPassword<'_>,
) -> io::Result<()> {
    let secrets = [(MASTER_PASSWORD, master_password.expose())];
    write_targeted(writer, DELETE_ITEM.0, op_id, name, username, &secrets)
}

/// Writes a request of this kind that names a login, with these secrets behind it. It fails as
/// [`write_reveal`] does.
fn write_targeted(
    writer: &mut impl Write,
    kind: u16,
    op_id: u64,
    name: &str,
    username: Option<&str>,
    secrets: &[(u16, &[u8])],
) -> io::Result<()> {
    if !NAME_LENGTHS.contains(&name.len())
        || !USERNAME_LENGTHS.contains(&username.map_or(0, str::len))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let username = username.map(|text| (USERNAME, text.as_bytes()));
    let fields = iter::once((NAME, name.as_bytes())).chain(username);
    write_frame_with_secrets(writer, kind, op_id, fields, secrets)
}

/// Reads a request after the hello, which has to have the id `op_id`: one to set up a vault, one to save a
/// login, one for a part of the list, or one to show, change or delete a login. The master password is read
/// straight into the start of `master_password`, the password of a login or the second entry of setup into the
/// start of `secret`, and the second entry of a new password into the start of `again`. Every length is checked
/// before its value is read.
///
/// # Errors
///
/// The first rule that the frame breaks. The caller answers as after [`read_hello`]. A secret, or a part of
/// one, can be in each of the three buffers then too, so the caller has to lend memory that is wiped when it
/// is dropped, and to drop it after an error.
pub fn read_request(
    reader: &mut impl Read,
    op_id: u64,
    secret: &mut [u8; LONGEST_PASSWORD],
    again: &mut [u8; LONGEST_PASSWORD],
    master_password: &mut [u8; LONGEST_MASTER_PASSWORD],
) -> Result<Request, FrameError> {
    let kinds = [SETUP, CREATE_SECRET, LIST, REVEAL, SET_VALUE, DELETE_ITEM];
    let (number, mut fields) = Fields::open(reader, &kinds, op_id)?;
    let request = if number == SETUP.0 {
        Request::Setup {
            master_password_length: entry(&mut fields, MASTER_PASSWORD, master_password)?,
            again_length: entry(&mut fields, AGAIN, secret)?,
        }
    } else if number == LIST.0 {
        Request::List {
            after: if fields.has(ITEM_ID)? {
                Some(fields.field(ITEM_ID, Some)?)
            } else {
                None
            },
            master_password_length: entry(&mut fields, MASTER_PASSWORD, master_password)?,
        }
    } else if number == REVEAL.0 {
        Request::Reveal {
            target: target(&mut fields)?,
            master_password_length: entry(&mut fields, MASTER_PASSWORD, master_password)?,
        }
    } else if number == SET_VALUE.0 {
        Request::SetValue {
            target: target(&mut fields)?,
            password_length: fields.secret(PASSWORD, PASSWORD_LENGTHS, secret)?,
            again_length: fields.secret(PASSWORD_AGAIN, PASSWORD_LENGTHS, again)?,
            master_password_length: entry(&mut fields, MASTER_PASSWORD, master_password)?,
        }
    } else if number == DELETE_ITEM.0 {
        Request::DeleteItem {
            target: target(&mut fields)?,
            master_password_length: entry(&mut fields, MASTER_PASSWORD, master_password)?,
        }
    } else {
        Request::CreateSecret {
            login: NewLogin {
                name: fields.bytes(NAME, NAME_LENGTHS)?,
                username: fields.bytes(USERNAME, USERNAME_LENGTHS)?,
                password_length: fields.secret(PASSWORD, PASSWORD_LENGTHS, secret)?,
            },
            master_password_length: entry(&mut fields, MASTER_PASSWORD, master_password)?,
        }
    };
    fields.finish()?;
    Ok(request)
}

/// Reads the name and the optional username of a request that names a login. It fails with the first rule that
/// one of them breaks.
fn target<R: Read>(fields: &mut Fields<'_, R>) -> Result<Target, FrameError> {
    Ok(Target {
        name: fields.bytes(NAME, NAME_LENGTHS)?,
        username: if fields.has(USERNAME)? {
            Some(fields.bytes(USERNAME, USERNAME_LENGTHS)?)
        } else {
            None
        },
    })
}

/// Reads the next field, an entry of the master password, straight into the start of `buffer` and returns
/// its length. It fails as [`Fields::secret`] does, and with [`Rule::Value`] for a character that a master
/// password cannot have: that is a rule of the frame here (ADR 0060, amendment of 2027-01-01 on the master
/// password, point 1).
fn entry<R: Read>(
    fields: &mut Fields<'_, R>,
    tag: u16,
    buffer: &mut [u8],
) -> Result<usize, FrameError> {
    let lengths = SHORTEST_MASTER_PASSWORD..=LONGEST_MASTER_PASSWORD;
    let length = fields.secret(tag, lengths, buffer)?;
    match buffer.get(..length).map(MasterPassword::new) {
        Some(Ok(_)) => Ok(length),
        _ => Err(fields.invalid(Rule::Value)),
    }
}

/// Writes the reply to setup. `state` is the state of the vault after it: locked after `Ok` and
/// [`SetupError::VaultExists`], degraded with [`SetupError::VaultLocked`], none or degraded with
/// [`SetupError::StorageError`], and none with [`SetupError::EntriesDiffer`].
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] with nothing written for an `outcome` with another state, which
/// [`read_setup_reply`] would refuse. Else the error of `writer`.
pub fn write_setup_reply(
    writer: &mut impl Write,
    op_id: u64,
    state: VaultState,
    outcome: Result<(), SetupError>,
) -> io::Result<()> {
    if !go_together(outcome, state) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let code = outcome.map_or_else(SetupError::number, |()| 0);
    write_reply(writer, SETUP_REPLY.0, op_id, code, state, &[], &[])
}

/// Reads the reply to the setup request with the id `op_id` and returns the outcome of setup
/// with the state of the vault after it.
///
/// # Errors
///
/// Those of [`read_hello_reply`]. An outcome beside a state that [`write_setup_reply`] does not allow
/// with it breaks [`Rule::Value`].
pub fn read_setup_reply(
    reader: &mut impl Read,
    op_id: u64,
) -> Result<(Result<(), SetupError>, VaultState), ReplyError> {
    let mut fields = open_reply(reader, SETUP_REPLY, op_id)?;
    let (outcome, state) = common_fields(&mut fields, SetupError::outcome)?;
    let state = state
        .filter(|state| go_together(outcome, *state))
        .ok_or(fields.invalid(Rule::Value))?;
    fields.finish()?;
    Ok((outcome, state))
}

/// Writes the reply to the request to save a login. `answer` is the item id of the login that was saved,
/// and `state` is the state of the vault after the call: locked after `Ok`, [`CreateError::InvalidRequest`],
/// [`CreateError::LoginExists`] and [`CreateError::KeyNotOpened`], none or degraded with
/// [`CreateError::VaultLocked`], and any with [`CreateError::StorageError`].
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] with nothing written for an `answer` with another state, which
/// [`read_create_secret_reply`] would refuse. Else the error of `writer`.
pub fn write_create_secret_reply(
    writer: &mut impl Write,
    op_id: u64,
    state: VaultState,
    answer: Result<[u8; 16], CreateError>,
) -> io::Result<()> {
    if !answer_fits(answer, state) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let code = answer.map_or_else(CreateError::number, |_| 0);
    let id = answer.ok();
    let own: Option<(u16, &[u8])> = id.as_ref().map(|id| (ITEM_ID, id.as_slice()));
    write_reply(
        writer,
        CREATE_SECRET_REPLY.0,
        op_id,
        code,
        state,
        own.as_slice(),
        &[],
    )
}

/// Reads the reply to the request with the id `op_id` to save a login. Returns the item id of the login or
/// the reason why there is none, with the state of the vault after the call.
///
/// # Errors
///
/// Those of [`read_hello_reply`]. An answer beside a state that [`write_create_secret_reply`] does not allow
/// with it breaks [`Rule::Value`].
pub fn read_create_secret_reply(
    reader: &mut impl Read,
    op_id: u64,
) -> Result<(Result<[u8; 16], CreateError>, VaultState), ReplyError> {
    let mut fields = open_reply(reader, CREATE_SECRET_REPLY, op_id)?;
    let (outcome, state) = common_fields(&mut fields, CreateError::outcome)?;
    let answer = match outcome {
        Ok(()) => Ok(fields.field(ITEM_ID, Some)?),
        Err(error) => Err(error),
    };
    let state = state
        .filter(|state| answer_fits(answer, *state))
        .ok_or(fields.invalid(Rule::Value))?;
    fields.finish()?;
    Ok((answer, state))
}

/// Writes the reply to the request for a part of the list. `state` is the state of the vault after the call:
/// locked after `Ok` and [`ListError::KeyNotOpened`], none or degraded with [`ListError::VaultLocked`], and
/// any with [`ListError::StorageError`].
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] with nothing written for an `answer` with another state, and for a part
/// that [`read_list_reply`] would refuse. Else the error of `writer`.
pub fn write_list_reply(
    writer: &mut impl Write,
    op_id: u64,
    state: VaultState,
    answer: Result<&ListPart, ListError>,
) -> io::Result<()> {
    if !list_fits(answer.map(|_| ()), state) || answer.is_ok_and(|part| !part.can_be_sent()) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let code = answer.map_or_else(ListError::number, |_| 0);
    let more = [u8::from(answer.is_ok_and(|part| part.more))];
    let mut own: Vec<(u16, &[u8])> = Vec::new();
    if let Ok(ListPart { logins, .. }) = answer {
        own.extend(logins.iter().map(|login| (ITEM_ID, login.id.as_slice())));
        own.extend(
            logins
                .iter()
                .map(|login| (LISTED_NAME, login.name.as_bytes())),
        );
        let usernames = logins.iter().map(|login| login.username.as_bytes());
        own.extend(usernames.map(|username| (LISTED_USERNAME, username)));
        own.push((MORE, &more));
    }
    write_reply(writer, LIST_REPLY.0, op_id, code, state, &own, &[])
}

/// Reads the reply to the request with the id `op_id` for the logins after `after`. Returns that part of the
/// list or the reason why there is none, with the state of the vault after the call. A name can hold any
/// character, so the caller makes those visible that a terminal would obey or hide.
///
/// # Errors
///
/// Those of [`read_hello_reply`]. An answer beside a state that [`write_list_reply`] does not allow with it, a
/// text that is not UTF-8, an id that is not higher than the one before, `after` included, and an empty
/// part of a list that goes on break [`Rule::Value`].
pub fn read_list_reply(
    reader: &mut impl Read,
    op_id: u64,
    after: Option<[u8; 16]>,
) -> Result<(Result<ListPart, ListError>, VaultState), ReplyError> {
    let mut fields = open_reply(reader, LIST_REPLY, op_id)?;
    let (outcome, state) = common_fields(&mut fields, ListError::outcome)?;
    let answer = match outcome {
        Ok(()) => Ok(list_part(&mut fields)?),
        Err(error) => Err(error),
    };
    let follows = answer.as_ref().map_or(true, |part| part.follows(after));
    let state = state
        .filter(|state| follows && list_fits(outcome, *state))
        .ok_or(fields.invalid(Rule::Value))?;
    fields.finish()?;
    Ok((answer, state))
}

/// Reads the own fields of a part of the list: at most [`MOST_LISTED`] ids, then as many names, then as many
/// usernames, then whether the list goes on. It fails with the first rule that one of them breaks.
fn list_part<R: Read>(fields: &mut Fields<'_, R>) -> Result<ListPart, FrameError> {
    let mut ids: Vec<[u8; 16]> = Vec::new();
    while ids.len() < MOST_LISTED && fields.has(ITEM_ID)? {
        ids.push(fields.field(ITEM_ID, Some)?);
    }
    let names: Vec<String> = ids
        .iter()
        .map(|_| text(fields, LISTED_NAME, NAME_LENGTHS))
        .collect::<Result<_, _>>()?;
    let mut logins = Vec::new();
    for (id, name) in ids.into_iter().zip(names) {
        let username = text(fields, LISTED_USERNAME, USERNAME_LENGTHS)?;
        logins.push(ListedLogin { id, name, username });
    }
    let more = fields.field(MORE, |[more]| match more {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    })?;
    Ok(ListPart { logins, more })
}

/// Whether a reply without a password can have this number of usernames.
const fn can_be_several(usernames: usize) -> bool {
    usernames != 1 && usernames <= MOST_LISTED
}

/// Writes the reply to the request to show a login. `state` is the state of the vault after the call, as in
/// [`write_list_reply`]. The password goes to `writer` straight from the start of `password`, and is copied
/// nowhere here.
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] with nothing written for an `answer` that [`read_reveal_reply`] would
/// refuse, and for a password that is longer than `password`. Else the error of `writer`.
pub fn write_reveal_reply(
    writer: &mut impl Write,
    op_id: u64,
    state: VaultState,
    answer: Result<&Revealed, ListError>,
    password: &[u8],
) -> io::Result<()> {
    let refused = io::ErrorKind::InvalidInput;
    let usernames = answer.map_or(&[][..], Revealed::usernames);
    let secret = match answer {
        Ok(Revealed::One {
            password_length, ..
        }) => Some(password.get(..*password_length).ok_or(refused)?),
        _ => None,
    };
    if !list_fits(answer.map(|_| ()), state)
        || secret.is_some_and(|secret| !PASSWORD_LENGTHS.contains(&secret.len()))
        || (secret.is_none() && !can_be_several(usernames.len()))
        || usernames
            .iter()
            .any(|username| !USERNAME_LENGTHS.contains(&username.len()))
    {
        return Err(refused.into());
    }
    let code = answer.map_or_else(ListError::number, Revealed::number);
    let own: Vec<(u16, &[u8])> = usernames
        .iter()
        .map(|username| (USERNAME, username.as_bytes()))
        .collect();
    let secrets: Vec<_> = secret.iter().map(|secret| (PASSWORD, *secret)).collect();
    write_reply(writer, REVEAL_REPLY.0, op_id, code, state, &own, &secrets)
}

/// Reads the reply to the request with the id `op_id` to show a login. Returns what was found or the reason
/// why nothing was looked for, with the state of the vault after the call. The password is read straight into
/// the start of `password`. A username can hold any character, as in [`read_list_reply`].
///
/// # Errors
///
/// Those of [`read_hello_reply`]. An answer beside a state that [`write_reveal_reply`] does not allow with it,
/// a username that is not UTF-8 and a single username of several logins break [`Rule::Value`]. The password,
/// or a part of it, can be in the buffer then too, so the caller has to lend memory that is wiped when it is
/// dropped, and to drop it after an error.
pub fn read_reveal_reply(
    reader: &mut impl Read,
    op_id: u64,
    password: &mut [u8; LONGEST_PASSWORD],
) -> Result<(Result<Revealed, ListError>, VaultState), ReplyError> {
    let mut fields = open_reply(reader, REVEAL_REPLY, op_id)?;
    let (outcome, state) = common_fields(&mut fields, found_or_error)?;
    let answer = match outcome {
        Ok(NOTHING_AVAILABLE) => Ok(Revealed::None),
        Ok(AMBIGUOUS_SECRET) => {
            let usernames = usernames(&mut fields)?;
            Ok(Revealed::Several(usernames))
        }
        Ok(_) => Ok(Revealed::One {
            username: text(&mut fields, USERNAME, USERNAME_LENGTHS)?,
            password_length: fields.secret(PASSWORD, PASSWORD_LENGTHS, password)?,
        }),
        Err(error) => Err(error),
    };
    let fits = match &answer {
        Ok(Revealed::Several(usernames)) => can_be_several(usernames.len()),
        _ => true,
    };
    let state = state
        .filter(|state| fits && list_fits(outcome.map(|_| ()), *state))
        .ok_or(fields.invalid(Rule::Value))?;
    fields.finish()?;
    Ok((answer, state))
}

/// Writes the reply to this call. `state` is the state of the vault after it, as in [`write_list_reply`].
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] with nothing written for an `answer` that [`read_edit_reply`] would refuse.
/// Else the error of `writer`.
pub fn write_edit_reply(
    writer: &mut impl Write,
    op_id: u64,
    call: Edit,
    state: VaultState,
    answer: Result<&Edited, ListError>,
) -> io::Result<()> {
    let usernames = answer.map_or(&[][..], Edited::usernames);
    let in_bounds = |username: &String| USERNAME_LENGTHS.contains(&username.len());
    if !list_fits(answer.map(|_| ()), state)
        || usernames.len() > MOST_LISTED
        || !usernames.iter().all(in_bounds)
        || (call == Edit::DeleteItem && answer == Ok(&Edited::EntriesDiffer))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let code = answer.map_or_else(ListError::number, Edited::number);
    let own: Vec<(u16, &[u8])> = usernames
        .iter()
        .map(|username| (USERNAME, username.as_bytes()))
        .collect();
    write_reply(writer, call.reply().0, op_id, code, state, &own, &[])
}

/// Reads the reply to this call with the id `op_id`. Returns what came of it or the reason why it was not done,
/// with the state of the vault after it. A username can hold any character, as in [`read_list_reply`].
///
/// # Errors
///
/// Those of [`read_hello_reply`]. An answer beside a state that [`write_edit_reply`] does not allow with it and
/// a username that is not UTF-8 break [`Rule::Value`].
pub fn read_edit_reply(
    reader: &mut impl Read,
    op_id: u64,
    call: Edit,
) -> Result<(Result<Edited, ListError>, VaultState), ReplyError> {
    let mut fields = open_reply(reader, call.reply(), op_id)?;
    let (outcome, state) = common_fields(&mut fields, |code| match code {
        ENTRIES_DIFFER if call == Edit::SetValue => Some(Ok(code)),
        _ => found_or_error(code),
    })?;
    let answer = match outcome {
        Ok(ENTRIES_DIFFER) => Ok(Edited::EntriesDiffer),
        Ok(NOTHING_AVAILABLE) => Ok(Edited::NoLogin),
        Ok(AMBIGUOUS_SECRET) => Ok(Edited::NotInFull(usernames(&mut fields)?)),
        Ok(_) => Ok(Edited::Done),
        Err(error) => Err(error),
    };
    let state = state
        .filter(|state| list_fits(outcome.map(|_| ()), *state))
        .ok_or(fields.invalid(Rule::Value))?;
    fields.finish()?;
    Ok((answer, state))
}

/// The code of a reply to a request that names a login: one that says what was found, or an error. `None` for a
/// code that no such call gives.
fn found_or_error(code: u16) -> Option<Result<u16, ListError>> {
    match code {
        NOTHING_AVAILABLE | AMBIGUOUS_SECRET => Some(Ok(code)),
        _ => ListError::outcome(code).map(|outcome| outcome.map(|()| code)),
    }
}

/// Reads the usernames of the logins that a request can mean, at most [`MOST_LISTED`]. It fails as [`text`]
/// does.
fn usernames<R: Read>(fields: &mut Fields<'_, R>) -> Result<Vec<String>, FrameError> {
    let mut usernames = Vec::new();
    while usernames.len() < MOST_LISTED && fields.has(USERNAME)? {
        usernames.push(text(fields, USERNAME, USERNAME_LENGTHS)?);
    }
    Ok(usernames)
}

/// Reads the next field as a text. It fails as [`Fields::bytes`] does, and with [`Rule::Value`] if the text is
/// not UTF-8.
fn text<R: Read>(
    fields: &mut Fields<'_, R>,
    tag: u16,
    lengths: RangeInclusive<usize>,
) -> Result<String, FrameError> {
    let bytes = fields.bytes(tag, lengths)?;
    String::from_utf8(bytes).map_err(|_| fields.invalid(Rule::Value))
}

/// Writes a reply: the code, the eight fields of every reply, then `own` and `secrets`, the fields of
/// its kind. It fails as `writer` does.
fn write_reply(
    writer: &mut impl Write,
    kind: u16,
    op_id: u64,
    code: u16,
    state: VaultState,
    own: &[(u16, &[u8])],
    secrets: &[(u16, &[u8])],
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
    write_frame_with_secrets(
        writer,
        kind,
        op_id,
        common.iter().chain(own).copied(),
        secrets,
    )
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
    let refusal = fields.field(CODE, |bytes| match u16::from_be_bytes(bytes) {
        CLIENT_OUTDATED => Some(ReplyError::Outdated),
        INVALID_REQUEST => Some(ReplyError::Refused),
        _ => None,
    })?;
    fields.finish()?;
    Err(refusal)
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
        Some(u16::from_be_bytes(bytes)).filter(|state| matches!(state, 1..=3))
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
