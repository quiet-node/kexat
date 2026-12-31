use kexat_types::BorrowedSecret;

/// The largest number of bytes of a name or a username.
pub(crate) const LONGEST_TEXT: u32 = 256;

/// The largest number of bytes of a password.
pub const LONGEST_PASSWORD: u32 = 1_024;

/// The bytes are not UTF-8, are too long or hold a control character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidText;

/// A name or a username: at most 256 bytes of UTF-8 without a control character, so that printing it
/// cannot steer a terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text(String);

impl Text {
    /// Takes the bytes of the text.
    ///
    /// # Errors
    ///
    /// [`InvalidText`] if the bytes break a rule of the type. Nothing is repaired.
    pub fn new(bytes: Vec<u8>) -> Result<Self, InvalidText> {
        let text = String::from_utf8(bytes).map_err(|_| InvalidText)?;
        let fits = u32::try_from(text.len()).is_ok_and(|length| length <= LONGEST_TEXT);
        if fits && !text.contains(char::is_control) {
            Ok(Self(text))
        } else {
            Err(InvalidText)
        }
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether the bytes can be a password of version 0.0.1: 1 to 1,024 bytes of UTF-8 without a control
/// character, since `kexat get` writes them to the terminal.
#[must_use]
pub fn is_password(value: &BorrowedSecret<'_>) -> bool {
    let bytes = value.expose();
    u32::try_from(bytes.len()).is_ok_and(|length| (1..=LONGEST_PASSWORD).contains(&length))
        && core::str::from_utf8(bytes).is_ok_and(|text| !text.contains(char::is_control))
}
