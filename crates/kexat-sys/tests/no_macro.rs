//! The compiler does not report `unsafe` code that a macro of this crate puts into another crate,
//! and clippy does not check a block that a macro writes. So this crate defines no macro.

/// Searches each file directly in `src/` for the word, which is part of every way to define one.
#[test]
fn the_crate_defines_no_macro() {
    for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let path = file.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("macro"), "{}", path.display());
    }
}
