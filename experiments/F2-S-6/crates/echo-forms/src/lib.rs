//! Throwaway values, and a second implementation of the forms in which a server can echo a text.
//!
//! The scrub of the `exchange` crate is checked against it, so it shares no code with that crate and
//! is written for easy reading, not for speed. Test code only: it panics when the system fails.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::ops::Range;

/// Characters of a throwaway value. `%` and `\` are left out: they make a mixed reading ambiguous,
/// which has a test of its own.
const VALUE_CHARACTERS: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz01234567/+=&";

/// A generated throwaway value. It is no real secret.
pub fn throwaway(len: usize) -> Vec<u8> {
    random(len)
        .into_iter()
        .map(|byte| VALUE_CHARACTERS[usize::from(byte % 64)])
        .collect()
}

/// Bytes from the system's random generator.
///
/// # Panics
///
/// Panics when the system gives none.
pub fn random(len: usize) -> Vec<u8> {
    let mut bytes = vec![0; len];
    getrandom::fill(&mut bytes).expect("the system gives random bytes");
    bytes
}

/// An echo of a text, and which of its bytes must be hidden.
pub struct Echo {
    /// The echo with the text around it.
    pub bytes: Vec<u8>,
    /// The bytes that hold at least one bit of the text.
    pub hidden: Range<usize>,
}

impl Echo {
    /// The echo after a correct scrub.
    pub fn scrubbed(&self) -> Vec<u8> {
        [
            &self.bytes[..self.hidden.start],
            b"[hidden]",
            &self.bytes[self.hidden.end..],
        ]
        .concat()
    }
}

/// One form of an echo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    /// The text as it is.
    Raw,
    /// Two hex digits for each byte, in lower case.
    HexLower,
    /// Two hex digits for each byte, in upper case.
    HexUpper,
    /// Base64 with the standard alphabet.
    Base64,
    /// Base64 with the alphabet for URLs.
    Base64Url,
    /// Every byte as `%` and two digits, in lower case.
    PercentLower,
    /// Every byte as `%` and two digits, in upper case.
    PercentUpper,
    /// The spelling changes from byte to byte.
    PercentMixed,
    /// Every byte as `\u00` and two digits, in lower case.
    JsonLower,
    /// Every byte as `\u00` and two digits, in upper case.
    JsonUpper,
    /// The spelling changes from byte to byte.
    JsonMixed,
}

/// Every form.
pub const FORMS: [Form; 11] = [
    Form::Raw,
    Form::HexLower,
    Form::HexUpper,
    Form::Base64,
    Form::Base64Url,
    Form::PercentLower,
    Form::PercentUpper,
    Form::PercentMixed,
    Form::JsonLower,
    Form::JsonUpper,
    Form::JsonMixed,
];

impl Form {
    /// Says whether the bytes beside the text change its echo.
    pub fn is_base64(self) -> bool {
        matches!(self, Self::Base64 | Self::Base64Url)
    }

    /// Spells `before`, `text` and `after` as one string. For Base64 all three are encoded together,
    /// for the other forms only `text` is.
    pub fn echo(self, before: &[u8], text: &[u8], after: &[u8]) -> Echo {
        if self.is_base64() {
            return self.base64_echo(before, text, after);
        }
        let choices = random(text.len());
        let spelled: Vec<u8> = text
            .iter()
            .zip(choices)
            .flat_map(|(&byte, choice)| self.spell(byte, choice))
            .collect();
        Echo {
            hidden: before.len()..before.len() + spelled.len(),
            bytes: [before, &spelled, after].concat(),
        }
    }

    fn spell(self, byte: u8, choice: u8) -> Vec<u8> {
        let lower = format!("{byte:02x}");
        let upper = format!("{byte:02X}");
        match self {
            Self::Raw | Self::Base64 | Self::Base64Url => vec![byte],
            Self::HexLower => lower.into_bytes(),
            Self::HexUpper => upper.into_bytes(),
            Self::PercentLower => format!("%{lower}").into_bytes(),
            Self::PercentUpper => format!("%{upper}").into_bytes(),
            Self::PercentMixed => match choice % 3 {
                0 if byte == b' ' => vec![b'+'],
                0 => vec![byte],
                1 => format!("%{lower}").into_bytes(),
                _ => format!("%{upper}").into_bytes(),
            },
            Self::JsonLower => format!("\\u00{lower}").into_bytes(),
            Self::JsonUpper => format!("\\u00{upper}").into_bytes(),
            Self::JsonMixed => match choice % 4 {
                0 => vec![byte],
                1 if matches!(byte, b'"' | b'\\' | b'/') => vec![b'\\', byte],
                1 if byte == b'\t' => b"\\t".to_vec(),
                1 | 2 => format!("\\u00{lower}").into_bytes(),
                _ => format!("\\u00{upper}").into_bytes(),
            },
        }
    }

    /// Encodes bit by bit. A character must be hidden when it holds at least one bit of the text.
    fn base64_echo(self, before: &[u8], text: &[u8], after: &[u8]) -> Echo {
        let last = match self {
            Self::Base64Url => "-_",
            _ => "+/",
        };
        let alphabet: Vec<char> = ('A'..='Z')
            .chain('a'..='z')
            .chain('0'..='9')
            .chain(last.chars())
            .collect();
        let bits: Vec<u8> = [before, text, after]
            .concat()
            .iter()
            .flat_map(|byte| (0..8).rev().map(move |shift| byte >> shift & 1))
            .collect();
        let mut encoded: String = bits
            .chunks(6)
            .map(|group| {
                let mut index = 0;
                for place in 0..6 {
                    index = index * 2 + usize::from(group.get(place).copied().unwrap_or(0));
                }
                alphabet[index]
            })
            .collect();
        let start = before.len() * 8 / 6;
        let mut end = ((before.len() + text.len()) * 8).div_ceil(6);
        while !encoded.len().is_multiple_of(4) {
            encoded.push('=');
        }
        if after.is_empty() {
            end = encoded.len();
        }
        Echo {
            bytes: encoded.into_bytes(),
            hidden: start..end,
        }
    }
}
