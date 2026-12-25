//! Bytes as printable text, for the case files and for comparing replies.

use std::fmt::Write;

/// Reads text with the escapes `\r`, `\n`, `\\` and `\xNN`. Line breaks of the text itself do not
/// count, so a file can hold one header per line. Returns `None` for any other escape.
pub fn unescape(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes().filter(|byte| !matches!(byte, b'\r' | b'\n'));
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'\\' => match rest.next()? {
                b'r' => b'\r',
                b'n' => b'\n',
                b'\\' => b'\\',
                b'x' => digit(rest.next()?)? << 4 | digit(rest.next()?)?,
                _ => return None,
            },
            byte => byte,
        });
    }
    Some(bytes)
}

fn digit(byte: u8) -> Option<u8> {
    char::from(byte).to_digit(16)?.try_into().ok()
}

/// Spells `bytes` as one printable line that [`unescape`] reads back.
pub fn escape(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    for &byte in bytes {
        match byte {
            b'\r' => text.push_str("\\r"),
            b'\n' => text.push_str("\\n"),
            b'\\' => text.push_str("\\\\"),
            b' '..=b'~' => text.push(char::from(byte)),
            _ => {
                // Writing to a `String` cannot fail.
                let _ = write!(text, "\\x{byte:02x}");
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{escape, unescape};

    #[test]
    fn every_byte_survives() {
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(unescape(&escape(&bytes)), Some(bytes));
    }

    #[test]
    fn line_breaks_of_the_file_do_not_count() {
        assert_eq!(
            unescape("a: b\\r\\n\n\\r\\n\r\n"),
            Some(b"a: b\r\n\r\n".to_vec())
        );
    }

    #[test]
    fn a_broken_escape_is_refused() {
        for text in ["\\", "\\t", "\\x", "\\x1", "\\xg0"] {
            assert_eq!(unescape(text), None, "{text}");
        }
    }
}
