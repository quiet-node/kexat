//! The scrub against echoes from a second implementation of the forms (ADR 0020, "Tests").

use echo_forms::{FORMS, Form, throwaway};
use exchange::request::{INJECTED_LINE_CAP, Injected};
use exchange::scrub::Scrubber;

const NAME: &[u8] = b"Authorization";
const PREFIX: &[u8] = b"Bearer ";

fn injected(value: &[u8]) -> Injected<'_> {
    Injected {
        name: NAME,
        prefix: PREFIX,
        value,
    }
}

fn line_of(value: &[u8]) -> Vec<u8> {
    [NAME, b": ", PREFIX, value].concat()
}

fn scrub(value: &[u8], reply: &[u8]) -> Vec<u8> {
    let scrubber = Scrubber::new(&injected(value)).expect("the tables fit in locked memory");
    scrubber.find(reply).replace(reply, 0, reply.len() * 8)
}

#[test]
fn every_form_of_the_value_and_of_the_line_is_hidden() {
    // Three lengths in a row cover every length modulo three. 63 to 65 cross a word of the
    // bit-parallel search.
    for len in [8, 9, 10, 31, 32, 33, 63, 64, 65] {
        let value = throwaway(len);
        for text in [value.clone(), line_of(&value)] {
            for form in FORMS {
                for (before, after) in [
                    (&b""[..], &b""[..]),
                    (b"", b"\xff"),
                    (b"\xff", b"\xff"),
                    (b"ab", b"cd"),
                    (b"abc", b""),
                    (b"wxyz", b"\xff\xff\xff"),
                ] {
                    let echo = form.echo(before, &text, after);
                    assert!(
                        scrub(&value, &echo.bytes) == echo.scrubbed(),
                        "{form:?}, value of {len} bytes, text of {} bytes, {} bytes before, {} after",
                        text.len(),
                        before.len(),
                        after.len(),
                    );
                }
            }
        }
    }
}

#[test]
fn a_value_with_a_space_a_tab_a_quote_and_a_backslash_is_hidden() {
    let value = [&throwaway(9)[..], b" \t\"\\/+=", &throwaway(9)].concat();
    for form in FORMS {
        let echo = form.echo(b"<", &value, b">");
        assert!(
            scrub(&value, &echo.bytes) == echo.scrubbed(),
            "{form:?} is not hidden exactly"
        );
    }
}

#[test]
fn an_ambiguous_value_loses_no_byte_of_a_match() {
    // `%41` is three bytes of the value and also one spelling of `A`.
    let value = [&throwaway(8)[..], b"%41\\u0041%2541", &throwaway(8)].concat();
    for form in FORMS {
        let echo = form.echo(b"<", &value, b">");
        let scrubber = Scrubber::new(&injected(&value)).expect("the tables fit in locked memory");
        let marks = scrubber.find(&echo.bytes);
        let left = marks.replace(&echo.bytes, 0, usize::MAX);
        assert!(
            left.len() <= echo.scrubbed().len(),
            "{form:?} leaves bytes of the value"
        );
    }
}

#[test]
fn two_echoes_in_a_row_become_one_marker_and_two_apart_become_two() {
    let value = throwaway(20);
    let together = [&value[..], &value].concat();
    assert!(scrub(&value, &together) == b"[hidden]");
    let apart = [&value[..], b" ", &value].concat();
    assert!(scrub(&value, &apart) == b"[hidden] [hidden]");
}

#[test]
fn overlapping_echoes_of_a_repetitive_value_are_hidden_whole() {
    let value = b"abababab";
    assert_eq!(scrub(value, b"xabababababay"), b"x[hidden]ay");
}

#[test]
fn a_repetitive_value_in_a_long_reply_is_hidden() {
    let value = vec![b'a'; 1024];
    let reply = vec![b'a'; 64 * 1024];
    assert_eq!(scrub(&value, &reply), b"[hidden]");
}

#[test]
fn a_reply_without_the_value_is_unchanged() {
    let value = throwaway(32);
    let near = [&value[..31], b"!", &value[1..], b" [hidden]"].concat();
    assert!(scrub(&value, &near) == near);
    assert_eq!(scrub(&value, b""), b"");
}

#[test]
fn nothing_is_found_after_the_wipe() {
    let value = throwaway(32);
    let mut scrubber = Scrubber::new(&injected(&value)).expect("the tables fit in locked memory");
    assert!(scrubber.find(&value).any());
    scrubber.wipe();
    assert!(!scrubber.find(&value).any());
}

#[test]
fn an_empty_value_is_refused() {
    assert!(Scrubber::new(&injected(b"")).is_err());
}

#[test]
fn no_form_of_the_longest_line_is_longer_than_the_dropped_tail() {
    let fixed = NAME.len() + 2 + PREFIX.len() + 2;
    let line = line_of(&throwaway(INJECTED_LINE_CAP - fixed));
    let longest = FORMS
        .map(|form| form.echo(b"", &line, b"").bytes.len())
        .into_iter()
        .max();
    assert_eq!(longest, Some(6 * line.len()));
    assert!(longest <= Some(exchange::reply::DROPPED_TAIL));
}

#[test]
fn every_base64_neighbour_is_hidden_with_the_value() {
    let value = throwaway(16);
    for form in [Form::Base64, Form::Base64Url] {
        let echo = form.echo(b"\x00", &value, b"\x00");
        // One byte is 8 bits, so one whole character stays on each side at the most.
        assert!(echo.hidden.start == 1 && echo.bytes.len() - echo.hidden.end <= 2);
        assert!(scrub(&value, &echo.bytes) == echo.scrubbed());
    }
}
