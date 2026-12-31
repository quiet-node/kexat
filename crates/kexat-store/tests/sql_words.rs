//! `kexat-store` uses no JSON function, attaches no database and never runs `VACUUM`: known flaws of
//! the compiled SQLite are in code that only these reach (`third_party/sqlcipher/AUDIT.md`).
#![cfg(test)]

use std::{fs, path::Path};

/// Every `.rs` file below `folder`.
fn sources(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else {
            found.push(fs::read_to_string(&path).unwrap());
        }
    }
    found
}

/// It does not see a word that the code puts together from parts.
#[test]
fn no_source_file_holds_a_word_of_the_unused_parts() {
    let files = sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    assert!(files.iter().any(|text| text.contains("CREATE TABLE")));
    for text in files {
        let text = text.to_lowercase();
        for word in ["attach", "vacuum", "json"] {
            assert!(!text.contains(word), "{word}");
        }
    }
}
