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
/// tests, the rest of the crate is one file. The test compares every line of it that names the type,
/// its module or a further file, comments included, so a comment hides nothing and makes room for
/// nothing.
#[test]
fn the_rest_of_the_crate_only_passes_it_on() {
    const WORDS: [&str; 5] = ["BorrowedSecret", "borrowed", "mod", "include", "path"];
    let text = include_str!("lib.rs");
    let lines = text.lines().filter(|line| {
        line.split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| WORDS.contains(&word))
    });
    assert_eq!(
        lines.collect::<Vec<_>>(),
        [
            "//! [`BorrowedSecret`] checks nothing: it is a view of secret bytes without `Debug` and `Display`.",
            "mod borrowed;",
            "mod borrowed_tests;",
            "pub use borrowed::BorrowedSecret;",
            "mod tests {",
        ]
    );
    for tests in ["mod borrowed_tests;", "mod tests {"] {
        assert!(text.contains(&format!("\n#[cfg(test)]\n{tests}\n")));
    }
}
