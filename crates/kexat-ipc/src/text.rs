use kexat_types::BorrowedSecret;

/// The largest number of bytes of a name or a username.
pub(crate) const LONGEST_TEXT: u32 = 256;

/// The largest number of bytes of the host name of a website, which is that of any host name.
pub const LONGEST_HOST: u32 = 253;

/// The largest number of bytes of a password.
pub const LONGEST_PASSWORD: u32 = 1_024;

/// The bytes are not UTF-8, are too long or hold a character that a [`Text`] does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidText;

/// A name or a username: at most 256 bytes of UTF-8 without a control character, so that printing it
/// cannot steer a terminal, start a line or a column of its own, or change the order of what stands
/// beside it.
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
        if fits && !text.contains(is_steering) {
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

/// Whether the character is a control character, a line or paragraph separator, or one that sets the
/// direction of the text around it.
const fn is_steering(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

/// Whether the bytes can be a password of version 0.0.1: 1 to 1,024 bytes of UTF-8 without a control
/// character, since `kexat get` writes them to the terminal.
#[must_use]
pub fn is_password(value: &BorrowedSecret<'_>) -> bool {
    let bytes = value.expose();
    u32::try_from(bytes.len()).is_ok_and(|length| (1..=LONGEST_PASSWORD).contains(&length))
        && core::str::from_utf8(bytes).is_ok_and(|text| !text.contains(char::is_control))
}
