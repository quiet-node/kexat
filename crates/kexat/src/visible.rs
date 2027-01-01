//! Text from a vault as a terminal may show it.

/// The text with every sign that nobody sees written as `\u{202e}`, its number in base 16. Nothing is left
/// out, so two different texts never look the same because of such a sign, and no text can move the cursor,
/// end its line or turn the direction of what follows (ADR 0059, amendment of 2027-01-01 on the list).
///
/// Nobody can save a text that looks like such a form: in front of `u{`, a `\` is written as a number
/// too. Everywhere else it stays.
pub(crate) fn visible(text: &str) -> String {
    let mut shown = String::new();
    let mut rest = text.chars();
    while let Some(sign) = rest.next() {
        if is_hidden(sign) || (sign == '\\' && rest.as_str().starts_with("u{")) {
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
/// `Default_Ignorable_Code_Point`, the signs for private use, which mean something else in each font, and
/// three without a shape: the empty braille pattern, the place of an object and the end of plane 0. A
/// mark such as an accent is not hidden: many languages cannot be written without them.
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
                | '\u{3164}'
                | '\u{e000}'..='\u{f8ff}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff0}'..='\u{fffc}'
                | '\u{fffe}'..='\u{ffff}'
                | '\u{110bd}'
                | '\u{110cd}'
                | '\u{13430}'..='\u{1343f}'
                | '\u{1bca0}'..='\u{1bca3}'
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
            "  two  spaces ",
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
        let parts = ["\\", "u", "{", "}", "5c", "202e", "\u{202e}", "\t"];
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

    /// At least one sign of each range of the list, its first and its last, the controls and the spaces.
    /// The signs next to a range stay.
    #[test]
    fn each_kind_of_hidden_sign_is_found_and_its_neighbours_are_not() {
        let controls = ('\0'..='\u{1f}').chain('\u{7f}'..='\u{a0}');
        let spaces = "\u{1680}\u{2000}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}".chars();
        let directions = "\u{61c}\u{200e}\u{200f}\u{202a}\u{202e}\u{2066}\u{2069}".chars();
        let formats = "\u{ad}\u{600}\u{605}\u{6dd}\u{70f}\u{890}\u{891}\u{8e2}\u{200b}\u{200d}\u{2060}\u{206f}\u{feff}\u{fff9}\u{fffb}\u{110bd}\u{110cd}\u{13430}\u{1343f}\u{1bca0}\u{1bca3}\u{1d173}\u{1d17a}\u{e0001}\u{e007f}".chars();
        let ignored = "\u{34f}\u{115f}\u{1160}\u{17b4}\u{17b5}\u{180b}\u{180f}\u{3164}\u{fe00}\u{fe0f}\u{ffa0}\u{fff0}\u{e0000}\u{e0100}\u{e01ef}\u{e0fff}".chars();
        let others = "\u{2800}\u{e000}\u{f8ff}\u{fffc}\u{fffe}\u{ffff}\u{f0000}\u{10ffff}".chars();
        for sign in controls
            .chain(spaces)
            .chain(directions)
            .chain(formats)
            .chain(ignored)
            .chain(others)
        {
            assert!(is_hidden(sign), "{sign:?}");
        }
        for sign in (' '..='~').chain("\u{a1}\u{ac}\u{ae}\u{34e}\u{350}\u{2010}\u{2027}\u{2030}\u{205e}\u{2801}\u{fdff}\u{fe10}\u{ff9f}\u{fffd}".chars()) {
            assert!(!is_hidden(sign), "{sign:?}");
        }
    }
}
