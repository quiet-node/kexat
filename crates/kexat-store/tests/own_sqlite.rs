//! The program holds its own SQLite and takes none from the system (F5/SP-1).
#![cfg(target_os = "macos")]

use std::{env, fs, process::Command};

use kexat_types::MasterPassword;

#[test]
fn the_program_uses_no_sqlite_of_the_system() {
    // Made and opened, so that SQLite is linked into this program.
    let folder = fs::canonicalize(env::temp_dir()).unwrap();
    let folder = folder.join(format!("kexat-own-sqlite-{}", std::process::id()));
    // It is made up.
    let password = MasterPassword::new(b"made-up master password").unwrap();
    kexat_store::create(&folder, &password).unwrap();
    drop(kexat_store::open(&folder, &password).unwrap());
    fs::remove_dir_all(&folder).unwrap();

    let lines = |tool: &str, option: &str| -> Vec<String> {
        let mut command = Command::new(tool);
        let command = command.arg(option).arg(env::current_exe().unwrap());
        let output = command.output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        text.lines().map(str::to_owned).collect()
    };
    // `otool` begins the line of a library with a tab, and the line with the path of the program not.
    let mut libraries = lines("/usr/bin/otool", "-L");
    libraries.retain(|line| line.starts_with('\t'));
    assert!(libraries.iter().any(|line| line.contains("libSystem")));
    assert!(!libraries.iter().any(|line| line.contains("sqlite")));
    // With `-j`, a line is the name of a symbol and nothing else.
    let defined = lines("/usr/bin/nm", "-jU");
    assert!(defined.iter().any(|name| name == "_sqlite3_open_v2"));
    let undefined = lines("/usr/bin/nm", "-ju");
    assert!(undefined.iter().any(|name| name == "_malloc"));
    assert!(!undefined.iter().any(|name| name.starts_with("_sqlite3")));
}
