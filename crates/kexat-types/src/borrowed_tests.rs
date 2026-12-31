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
/// tests, the rest of the crate is one file, which names the type in its introduction and passes it on.
/// The test counts words in the whole text, comments included, so a comment hides nothing from it.
#[test]
fn the_rest_of_the_crate_only_passes_it_on() {
    let text = include_str!("lib.rs");
    let count = |name: &str| {
        text.split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|word| *word == name)
            .count()
    };
    assert_eq!(text.matches("\nmod borrowed;\n").count(), 1);
    assert_eq!(
        text.matches("\npub use borrowed::BorrowedSecret;\n")
            .count(),
        1
    );
    assert_eq!((count("borrowed"), count("BorrowedSecret")), (2, 2));
    // Another file could name the type: a module besides this one and the two of tests, or text that
    // is brought in.
    assert_eq!((count("mod"), count("include"), count("path")), (3, 0, 0));
}
