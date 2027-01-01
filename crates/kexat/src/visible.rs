//! Text from a vault as a terminal may show it.

/// The text with every sign that nobody sees written as `\u{202e}`, its number in base 16. Nothing is left
/// out, so two different texts never look the same because of such a sign, and no text can move the cursor,
/// end its line or turn the direction of what follows (ADR 0059, amendment of 2027-01-01 on the list).
///
/// A plain space is such a sign at either end of the text and in front of another space. In front of `u{`,
/// a `\` is written as its number too, so no saved text is shown as if it held a sign that it does not hold.
pub(crate) fn visible(text: &str) -> String {
    let mut shown = String::new();
    let mut rest = text.chars();
    while let Some(sign) = rest.next() {
        let next = rest.as_str();
        let unseen = match sign {
            ' ' => shown.is_empty() || next.is_empty() || next.starts_with(' '),
            '\\' => next.starts_with("u{"),
            _ => is_hidden(sign),
        };
        if unseen {
            shown.extend(sign.escape_unicode());
        } else {
            shown.push(sign);
        }
    }
    shown
}

/// Whether a terminal obeys this sign, shows nothing for it, or shows it as an empty place. The plain space is
/// the one exception.
///
/// The standard library knows the controls and the spaces. The list holds what it has no question for: the
/// format signs of Unicode 17, the directions among them (`Cf`), the rest of its property
/// `Default_Ignorable_Code_Point`, and the signs for private use, which mean something else in each font. No
/// property names the others. They are the places without a shape, such as the empty braille pattern and the
/// empty note head, the signs that only join or choose the shape of signs of rare scripts, and the end of
/// plane 0. A mark such as an accent is not hidden: many languages cannot be written without them.
fn is_hidden(sign: char) -> bool {
    sign != ' ' && (sign.is_control() || sign.is_whitespace())
        || matches!(
            sign,
            '\u{ad}'
                | '\u{34f}'
                | '\u{600}'..='\u{605}'
                | '\u{61c}'
                | '\u{6dd}'
                | '\u{70f}'
                | '\u{890}'..='\u{891}'
                | '\u{8e2}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{2800}'
                | '\u{2d7f}'
                | '\u{3164}'
                | '\u{e000}'..='\u{f8ff}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff0}'..='\u{fffc}'
                | '\u{fffe}'..='\u{ffff}'
                | '\u{1107f}'
                | '\u{110bd}'
                | '\u{110cd}'
                | '\u{13430}'..='\u{13442}'
                | '\u{16fe4}'
                | '\u{1bc9d}'
                | '\u{1bca0}'..='\u{1bca3}'
                | '\u{1d159}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0000}'..='\u{e0fff}'
                | '\u{f0000}'..='\u{10ffff}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_everybody_sees_stays_as_it_is() {
        for text in [
            "",
            "Made-up mail",
            "two words",
            "it's \"quoted\" \\ 100%",
            "CORP\\user",
            "\\u202e \\x{1b} u{202e}",
            "Zürich, Đà Nẵng, Ελλάδα, Москва, 東京, 서울",
            // An accent as a mark of its own, and marks that Hindi and Thai cannot do without.
            "e\u{301}",
            "\u{301}e",
            "हिन्दी ไทยนี้",
            "עברית العربية",
            "🔑",
        ] {
            assert_eq!(visible(text), text);
        }
    }

    #[test]
    fn a_hidden_sign_is_shown_by_its_number() {
        for (text, shown) in [
            ("bank\u{202e}moc", "bank\\u{202e}moc"),
            ("ma\u{200b}il\u{feff}", "ma\\u{200b}il\\u{feff}"),
            (
                "\t\n\r\u{1b}[2J\u{7f}\u{9b}",
                "\\u{9}\\u{a}\\u{d}\\u{1b}[2J\\u{7f}\\u{9b}",
            ),
            ("a\u{a0}b", "a\\u{a0}b"),
            (" a  b ", "\\u{20}a\\u{20} b\\u{20}"),
            (" ", "\\u{20}"),
            ("a\u{200b} b", "a\\u{200b} b"),
        ] {
            assert_eq!(visible(text), shown);
        }
    }

    #[test]
    fn a_text_like_a_visible_form_cannot_be_taken_for_one() {
        for (text, shown) in [
            ("\\u{202e}", "\\u{5c}u{202e}"),
            ("\\\\u{", "\\\\u{5c}u{"),
            ("\\\u{202e}", "\\\\u{202e}"),
            ("\\u{5c}u{202e}", "\\u{5c}u{5c}u{202e}"),
        ] {
            assert_eq!(visible(text), shown);
        }
    }

    /// Two different texts never look the same: the shown text gives back the one that was saved.
    #[test]
    fn the_shown_text_says_exactly_what_was_saved() {
        let parts = ["\\", "u", "{", "}", "5c", "202e", "\u{202e}", " "];
        let mut texts = vec![String::new()];
        for _ in 0..5 {
            let longer = |text: &String| parts.map(|part| format!("{text}{part}"));
            texts = texts.iter().flat_map(longer).collect();
        }
        for text in texts {
            let shown = visible(&text);
            assert!(!shown.chars().any(is_hidden));
            let mut pieces = shown.split("\\u{");
            let mut back = pieces.next().unwrap().to_owned();
            for piece in pieces {
                let (number, rest) = piece.split_once('}').unwrap();
                back.extend(char::from_u32(u32::from_str_radix(number, 16).unwrap()));
                back.push_str(rest);
            }
            assert_eq!(back, text);
        }
    }

    /// The first and the last sign of each range of the list, the controls and the spaces. The signs just
    /// before and just after each range stay, unless they are hidden for another reason.
    #[test]
    fn each_kind_of_hidden_sign_is_found_and_its_neighbours_are_not() {
        let controls = ('\0'..='\u{1f}').chain('\u{7f}'..='\u{a0}');
        let spaces = "\u{1680}\u{2000}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}".chars();
        let listed =
            "\u{ad}\u{34f}\u{600}\u{605}\u{61c}\u{6dd}\u{70f}\u{890}\u{891}\u{8e2}\u{115f}\
             \u{1160}\u{17b4}\u{17b5}\u{180b}\u{180f}\u{200b}\u{200f}\u{202a}\u{202e}\u{2060}\
             \u{206f}\u{2800}\u{2d7f}\u{3164}\u{e000}\u{f8ff}\u{fe00}\u{fe0f}\u{feff}\u{ffa0}\
             \u{fff0}\u{fffc}\u{fffe}\u{ffff}\u{1107f}\u{110bd}\u{110cd}\u{13430}\u{13442}\
             \u{16fe4}\u{1bc9d}\u{1bca0}\u{1bca3}\u{1d159}\u{1d173}\u{1d17a}\u{e0000}\u{e0fff}\
             \u{f0000}\u{10ffff}"
                .chars();
        for sign in controls.chain(spaces).chain(listed) {
            assert!(is_hidden(sign), "{sign:?}");
        }
        let neighbours =
            "\u{a1}\u{ac}\u{ae}\u{34e}\u{350}\u{5ff}\u{606}\u{61b}\u{61d}\u{6dc}\u{6de}\u{70e}\
             \u{710}\u{88f}\u{892}\u{8e1}\u{8e3}\u{115e}\u{1161}\u{167f}\u{1681}\u{17b3}\u{17b6}\
             \u{180a}\u{1810}\u{1fff}\u{2010}\u{2027}\u{2030}\u{205e}\u{2070}\u{27ff}\u{2801}\
             \u{2d7e}\u{2d80}\u{2fff}\u{3001}\u{3163}\u{3165}\u{f900}\u{fdff}\u{fe10}\u{fefe}\
             \u{ff00}\u{ff9f}\u{ffa1}\u{ffef}\u{fffd}\u{10000}\u{1107e}\u{11080}\u{110bc}\
             \u{110be}\u{110cc}\u{110ce}\u{1342f}\u{13443}\u{16fe3}\u{16fe5}\u{1bc9c}\u{1bc9e}\
             \u{1bc9f}\u{1bca4}\u{1d158}\u{1d15a}\u{1d172}\u{1d17b}\u{dffff}\u{e1000}\u{effff}"
                .chars();
        for sign in (' '..='~').chain(neighbours) {
            assert!(!is_hidden(sign), "{sign:?}");
        }
    }
}
