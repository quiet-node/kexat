/// Whether the text is a plain host name in lower case, as 0.0.1 takes it for the website of a login
/// (ADR 0059, amendment of 2026-12-31): no scheme, port, path, dot at the end or numeric address.
///
/// The parts between the dots follow RFC 1123, section 2.1.
pub(crate) fn is_host_name(text: &str) -> bool {
    let part = |part: &str| {
        (1..=63).contains(&part.len())
            && !part.starts_with('-')
            && !part.ends_with('-')
            && part
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'))
    };
    // Programs read a name whose last part is a number as an IPv4 address.
    let number = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    text.len() <= 253 && text.split('.').all(part) && !text.rsplit('.').take(1).any(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_host_name_in_lower_case_is_taken() {
        let part = "a".repeat(63);
        let longest = format!("{part}.{part}.{part}.{}", "a".repeat(61));
        assert_eq!(longest.len(), 253);
        for good in [
            "example.com",
            "a",
            "1.example",
            "x-1.example.com",
            "xn--bcher-kva.example",
            &part,
            &longest,
        ] {
            assert!(is_host_name(good), "{good}");
        }
        for bad in [
            "",
            ".",
            "example.com.",
            ".example.com",
            "a..example",
            "Example.com",
            "b\u{fc}cher.example",
            "-a.example",
            "a-.example",
            "a_b.example",
            "example.com:443",
            "https://example.com",
            "example.com/",
            "user@example.com",
            " example.com",
            "example.com\n",
            "192.0.2.1",
            "1",
            "[2001:db8::1]",
            &format!("{part}a.example"),
            &format!("{longest}a"),
        ] {
            assert!(!is_host_name(bad), "{bad:?}");
        }
    }
}
