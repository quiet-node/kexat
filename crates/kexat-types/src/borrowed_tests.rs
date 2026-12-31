//! What the type for borrowed secrets lends, and that no code of the crate adds a way to its bytes.

use crate::BorrowedSecret;

/// Bytes that are no text show that nothing is converted on the way.
#[test]
fn it_lends_the_same_bytes() {
    let made_up = [0x00, 0xFF, 0x80, 0x0A];
    assert!(std::ptr::eq(
        BorrowedSecret::new(&made_up).expose(),
        &raw const made_up[..]
    ));
    assert!(BorrowedSecret::new(&[]).expose().is_empty());
}

/// Only the file of the type can reach the private field, so its whole code is compared. A line that
/// starts with `//` is a comment: the code below opens no string and no block comment that could
/// reach into the next line.
#[test]
fn its_file_holds_new_and_expose_and_no_other_code() {
    const CODE: &str = "
pub struct BorrowedSecret<'a>(&'a [u8]);

impl<'a> BorrowedSecret<'a> {
#[must_use]
pub const fn new(bytes: &'a [u8]) -> Self {
Self(bytes)
}

#[must_use]
pub const fn expose(&self) -> &'a [u8] {
self.0
}
}
";
    let lines = include_str!("borrowed.rs").lines().map(str::trim);
    let code: Vec<_> = lines.filter(|line| !line.starts_with("//")).collect();
    assert_eq!(code, CODE.trim_start().lines().collect::<Vec<_>>());
}

/// Only this crate can implement a trait of another crate, such as `Debug`, for the type. Outside its
/// tests, the rest of the crate is one file. Its code starts with the lines that pass the type on, so
/// no macro stands around them, and no later line names the type, its module or a further file,
/// comments included.
#[test]
fn the_rest_of_the_crate_only_passes_it_on() {
    const START: [&str; 8] = [
        "",
        "#![forbid(unsafe_code)]",
        "",
        "mod borrowed;",
        "#[cfg(test)]",
        "mod borrowed_tests;",
        "",
        "pub use borrowed::BorrowedSecret;",
    ];
    const WORDS: [&str; 5] = ["BorrowedSecret", "borrowed", "mod", "include", "path"];
    let text = include_str!("lib.rs");
    let code: Vec<_> = text
        .lines()
        .skip_while(|line| line.starts_with("//!"))
        .collect();
    let (start, rest) = code.split_at(START.len());
    assert_eq!(start, START);
    let named = rest.iter().filter(|line| {
        line.split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| WORDS.contains(&word))
    });
    assert_eq!(named.collect::<Vec<_>>(), [&"mod tests {"]);
    assert!(text.contains("\n#[cfg(test)]\nmod tests {\n"));
}

/// Another file as the root of the crate would take the test above away from what a program links.
#[test]
fn the_manifest_names_no_other_file() {
    const MANIFEST: &str = r#"[package]
name = "kexat-types"
version = "0.1.0"
edition = "2024"
publish = false

[lints]
workspace = true

[dependencies]
"#;
    assert_eq!(include_str!("../Cargo.toml"), MANIFEST);
}
