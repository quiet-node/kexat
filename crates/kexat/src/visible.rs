//! Text from a vault as a terminal may show it.

use std::iter;

use crate::hidden::{QUESTION, QUESTION_AGAIN};

/// The text with every sign that nobody sees written as `\u{202e}`, its number in base 16. Nothing is left
/// out, so two different texts never look the same because of such a sign, apart from the places
/// without a character that [`is_hidden`] names. No text can move the cursor, end its line or hold a control
/// for the direction. Letters that are written from right to left stay, and can change the order that the eye
/// sees in their line (ADR 0059, amendment of 2027-01-01 on the list, and "what `kexat get` shows", point 7).
///
/// A plain space is such a sign at either end of the text and in front of another space, and a joiner of Khmer
/// or Burmese is one unless a letter from U+1780 to U+17B3 or from U+1000 to U+102A follows. In front of `u{`,
/// a `\` is written as its number too, so no saved text is shown as if it held a sign that it does not hold.
///
/// The colon of a question for the master password is written as its number, so that no program takes a saved
/// text for the question (ADR 0060, amendment "the master password in the messages of 0.0.1", point 9). The
/// rest of a question can be in the text in front of this one: [`ends_a_question`].
pub(crate) fn visible(text: &str) -> String {
    let mut shown = String::new();
    for (sign, by_number) in signs(text, false) {
        if by_number {
            shown.extend(sign.escape_unicode());
        } else {
            shown.push(sign);
        }
    }
    shown
}

/// Whether a terminal shows the password as it is: [`visible`] changes nothing in it, and it has no sign that a
/// terminal may put in another place. Only a part of a question at its start does not count, because its
/// label is always in front of it. It makes no copy (ADR 0059, amendment "what `kexat get` shows", point 3).
pub(crate) fn is_shown_as_it_is(password: &str) -> bool {
    signs(password, true).all(|(sign, by_number)| !by_number && !is_right_to_left(sign))
}

/// The signs of the text, each with whether it is written as its number. `has_label` says that this program
/// writes a text of its own in front.
fn signs(text: &str, has_label: bool) -> impl Iterator<Item = (char, bool)> {
    let mut rest = text.char_indices();
    iter::from_fn(move || {
        let (place, sign) = rest.next()?;
        let before = text.get(..place).unwrap_or_default();
        let next = rest.as_str();
        let by_number = match sign {
            ' ' => before.is_empty() || next.is_empty() || next.starts_with(' '),
            ':' => ends_a_question(before, has_label),
            '\\' => next.starts_with("u{"),
            // Khmer and Burmese join two letters with these. Without a letter after it nobody may see the sign.
            '\u{17d2}' => !next.starts_with(|next| matches!(next, '\u{1780}'..='\u{17b3}')),
            '\u{1039}' => !next.starts_with(|next| matches!(next, '\u{1000}'..='\u{102a}')),
            _ => is_hidden(sign),
        };
        Some((sign, by_number))
    })
}

/// Whether a colon behind `before` can finish a question for the master password. Each question finishes with
/// one word and its colon, and `before` has that word in front of the colon. Without a label in front of the
/// text, a part of the word is enough, and so is no letter at all: the name in front of a username can hold
/// the rest, because a terminal can show the tab between the two as spaces or, at the edge of the window, not
/// at all.
fn ends_a_question(before: &str, has_label: bool) -> bool {
    let before = before.as_bytes();
    [QUESTION, QUESTION_AGAIN].iter().any(|question| {
        let question = question.to_bytes().trim_ascii_end();
        let last_word = question.rsplit(|byte| *byte == b' ').next();
        let last_word = last_word.and_then(|word| word.strip_suffix(b":"));
        last_word
            .is_some_and(|word| before.ends_with(word) || (!has_label && word.ends_with(before)))
    })
}

/// Whether the sign is in a block of plane 0 for scripts that are written from right to left, such as Hebrew
/// and Arabic. The blocks of the other planes are left out, because [`is_hidden`] has every sign of them.
const fn is_right_to_left(sign: char) -> bool {
    matches!(
        sign,
        '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'
    )
}

/// Whether a terminal obeys this sign, shows nothing for it, or shows it as an empty place. The plain space is
/// the one exception.
///
/// The standard library knows the controls and the spaces. For the other signs of plane 0 there is a list:
/// the format signs of Unicode 17, the directions among them (`Cf`), the rest of its property
/// `Default_Ignorable_Code_Point`, the places that never get a character, the signs for private use, which
/// mean something else in each font, and other signs without a shape, such as the empty braille pattern and
/// the joiners of some scripts. A mark such as an accent is not hidden, because many languages cannot be
/// written without them. [`visible`] looks at the joiners of Khmer and Burmese itself, since it depends on
/// the next sign whether they show.
///
/// Not hidden are the places of plane 0 to which Unicode may still give a character, since the list would be
/// long and change with each edition. The font decides how they look, as for each character that it lacks.
///
/// Outside plane 0 it is the other way round, because there many old scripts and notations have joiners and
/// empty places of their own. Not hidden are only U+1F000 to U+1FAFF, the blocks of pictures with the emoji,
/// and planes 2 and 3 without their last two places, which are for Chinese characters.
fn is_hidden(sign: char) -> bool {
    let listed = matches!(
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
            | '\u{1a60}'
            | '\u{1bab}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{2800}'
            | '\u{2d7f}'
            | '\u{3164}'
            | '\u{aaf6}'
            | '\u{e000}'..='\u{f8ff}'
            | '\u{fdd0}'..='\u{fdef}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffc}'
            | '\u{fffe}'..='\u{ffff}'
    );
    let shown_outside_plane_0 = matches!(
        sign,
        '\u{1f000}'..='\u{1faff}' | '\u{20000}'..='\u{2fffd}' | '\u{30000}'..='\u{3fffd}'
    );
    sign != ' ' && (sign.is_control() || sign.is_whitespace())
        || listed
        || (sign > '\u{ffff}' && !shown_outside_plane_0)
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
            "🔑 👍🏽 𠮷",
            // Words in Khmer and Burmese with the sign that joins two letters.
            "ខ្មែរ မန္တလေး",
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

    /// Each question is cut at every two places, and a terminal shows nothing or a space between the parts.
    #[test]
    fn no_texts_side_by_side_show_a_question_for_the_master_password() {
        for question in [QUESTION, QUESTION_AGAIN].map(|question| question.to_str().unwrap()) {
            let question = question.trim_end();
            for (second, _) in question.char_indices() {
                let (start, end) = question.split_at(second);
                for (first, _) in start.char_indices() {
                    let (start, middle) = start.split_at(first);
                    for parts in [[start, middle, end], [start, middle.trim(), end.trim()]] {
                        for between in ["", " ", "\t"] {
                            let shown = parts.map(visible).join(between);
                            let words: Vec<_> = shown.split_whitespace().collect();
                            assert!(!words.join(" ").contains(question), "{parts:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_colon_is_shown_by_its_number_only_where_a_question_can_end() {
        for (text, shown) in [
            (":", "\\u{3a}"),
            (":me:", "\\u{3a}me:"),
            ("):", ")\\u{3a}"),
            ("wn):x", "wn)\\u{3a}x"),
            ("shown):", "shown)\\u{3a}"),
            ("a shown): b", "a shown)\\u{3a} b"),
            ("a wn):", "a wn):"),
            ("x):", "x):"),
            ("https://example.com", "https://example.com"),
        ] {
            assert_eq!(visible(text), shown);
        }
    }

    /// What is shown as it is changes in nothing, but for a colon near the start, and has no sign of a script
    /// that runs from right to left.
    #[test]
    fn a_password_is_shown_as_it_is_only_without_such_signs() {
        for text in [
            "",
            "two words",
            "\\x1b 100%",
            "Zürich 東京 🔑",
            "e\u{301}",
            "\u{58f}\u{900}",
            ":abc",
            "n):",
        ] {
            assert!(is_shown_as_it_is(text), "{text}");
        }
        for text in [
            " a",
            "a ",
            "a  b",
            "a\tb",
            "a\u{200b}",
            "\\u{20}",
            "shown):",
            "a shown): b",
            "\u{590}",
            "a\u{5d0}",
            "\u{661}",
            "\u{8ff}",
            "\u{fb1d}",
            "\u{fdcf}",
            "\u{fdf0}",
            "\u{fdff}",
            "\u{fe70}",
            "\u{fefc}",
            "\u{10840}",
            "\u{1e900}",
        ] {
            assert!(!is_shown_as_it_is(text), "{text}");
        }
    }

    /// Each joiner at the end of a text, in front of the first and the last letter that it may join, and in
    /// front of the signs beside these two.
    #[test]
    fn a_joiner_is_shown_by_its_number_unless_it_joins_a_letter() {
        for (text, shown) in [
            ("\u{1780}\u{17d2}", "\u{1780}\\u{17d2}"),
            ("\u{17d2}\u{17d2}\u{1780}", "\\u{17d2}\u{17d2}\u{1780}"),
            ("\u{17d2}\u{177f}", "\\u{17d2}\u{177f}"),
            ("\u{17d2}\u{1780}", "\u{17d2}\u{1780}"),
            ("\u{17d2}\u{17b3}", "\u{17d2}\u{17b3}"),
            ("\u{17d2}\u{17b4}", "\\u{17d2}\\u{17b4}"),
            ("\u{1010}\u{1039}", "\u{1010}\\u{1039}"),
            ("\u{1039}a", "\\u{1039}a"),
            ("\u{1039}\u{fff}", "\\u{1039}\u{fff}"),
            ("\u{1039}\u{1000}", "\u{1039}\u{1000}"),
            ("\u{1039}\u{102a}", "\u{1039}\u{102a}"),
            ("\u{1039}\u{102b}", "\\u{1039}\u{102b}"),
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

    #[test]
    fn no_text_shows_a_question_for_the_master_password() {
        for question in [QUESTION, QUESTION_AGAIN].map(|question| question.to_str().unwrap()) {
            let start = question.strip_suffix(": ").unwrap();
            for (text, shown) in [
                (format!("{question}x"), format!("{start}\\u{{3a}} x")),
                (question.to_owned(), format!("{start}\\u{{3a}}\\u{{20}}")),
                (format!("{start}:"), format!("{start}\\u{{3a}}")),
                (
                    format!("a {question}{question}b"),
                    format!("a {start}\\u{{3a}} {start}\\u{{3a}} b"),
                ),
                // A text that only looks like the changed question is not taken for it.
                (
                    format!("{start}\\u{{3a}} x"),
                    format!("{start}\\u{{5c}}u{{3a}} x"),
                ),
                (start.to_owned(), start.to_owned()),
            ] {
                assert_eq!(visible(&text), shown);
                assert!(!shown.contains(question));
            }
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

    /// The first and the last sign of each range of the list, the controls and the spaces, and signs from many
    /// places outside plane 0: some without a shape, and the places next to what is shown there. The signs just
    /// before and just after each range stay, unless they are hidden for another reason.
    #[test]
    fn each_kind_of_hidden_sign_is_found_and_its_neighbours_are_not() {
        let controls = ('\0'..='\u{1f}').chain('\u{7f}'..='\u{a0}');
        let spaces = "\u{1680}\u{2000}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}".chars();
        let listed =
            "\u{ad}\u{34f}\u{600}\u{605}\u{61c}\u{6dd}\u{70f}\u{890}\u{891}\u{8e2}\u{115f}\
             \u{1160}\u{17b4}\u{17b5}\u{180b}\u{180f}\u{200b}\u{200f}\u{202a}\u{202e}\u{2060}\
             \u{206f}\u{2800}\u{2d7f}\u{1a60}\u{1bab}\u{3164}\u{aaf6}\
             \u{e000}\u{f8ff}\u{fdd0}\u{fdef}\u{fe00}\u{fe0f}\u{feff}\u{ffa0}\
             \u{fff0}\u{fffc}\u{fffe}\u{ffff}\u{10000}\u{10a3f}\u{1107f}\u{110bd}\u{113d0}\
             \u{1193e}\u{11a47}\u{11a99}\u{11f42}\u{13441}\u{16fe4}\u{1bc9d}\u{1bca0}\u{1d159}\
             \u{1d173}\u{1da9b}\u{1daa1}\u{1efff}\u{1fb00}\u{1ffff}\u{2fffe}\u{2ffff}\u{3fffe}\
             \u{40000}\u{e0001}\u{e01ef}\u{f0000}\u{10ffff}"
                .chars();
        for sign in controls.chain(spaces).chain(listed) {
            assert!(is_hidden(sign), "{sign:?}");
        }
        let neighbours = "\u{1a5f}\u{1a61}\u{1baa}\u{1bac}\u{aaf5}\u{aaf7}\
             \u{a1}\u{ac}\u{ae}\u{34e}\u{350}\u{5ff}\u{606}\u{61b}\u{61d}\u{6dc}\u{6de}\u{70e}\
             \u{710}\u{88f}\u{892}\u{8e1}\u{8e3}\u{115e}\u{1161}\u{167f}\u{1681}\u{17b3}\u{17b6}\
             \u{180a}\u{1810}\u{1fff}\u{2010}\u{2027}\u{2030}\u{205e}\u{2070}\u{27ff}\u{2801}\
             \u{2d7e}\u{2d80}\u{2fff}\u{3001}\u{3163}\u{3165}\u{d7ff}\u{f900}\u{fdcf}\u{fdf0}\u{fdff}\u{fe10}\
             \u{fefe}\u{ff00}\u{ff9f}\u{ffa1}\u{ffef}\u{fffd}\u{1f000}\u{1faff}\u{20000}\u{2fffd}\
             \u{30000}\u{3fffd}"
            .chars();
        for sign in (' '..='~').chain(neighbours) {
            assert!(!is_hidden(sign), "{sign:?}");
        }
    }
}
