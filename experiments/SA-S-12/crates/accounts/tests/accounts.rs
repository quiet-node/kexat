//! `.accounts`: the one valid shape, and what is refused.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use accounts::{AccountsError, decode, read};

const CORE: &str = "core _kxspike 01234567-89AB-CDEF-0123-456789ABCDEF 450\n";
const HELPER: &str = "helper _kxspike-parse 11234567-89AB-CDEF-0123-456789ABCDEF 451\n";
const COURIER: &str = "courier _kxspike-courier 21234567-89AB-CDEF-0123-456789ABCDEF 499\n";

fn uids(text: &str) -> Result<(u32, u32), AccountsError> {
    decode(text.as_bytes()).map(|found| (found.core.get(), found.courier.get()))
}

#[test]
fn the_helper_line_is_optional() {
    assert_eq!(uids(&format!("{CORE}{COURIER}")), Ok((450, 499)));
    assert_eq!(uids(&format!("{CORE}{HELPER}{COURIER}")), Ok((450, 499)));
}

#[test]
fn a_missing_repeated_unknown_or_misplaced_role_is_refused() {
    for text in [
        String::new(),
        "\n".into(),
        CORE.into(),
        COURIER.into(),
        format!("{COURIER}{CORE}"),
        format!("{CORE}{COURIER}{HELPER}"),
        format!("{CORE}{CORE}{COURIER}"),
        format!("{CORE}{COURIER}{}", COURIER.replace("499", "498")),
        format!("{CORE}{}{COURIER}", HELPER.replace("helper", "starter")),
        format!("{CORE}\n{COURIER}"),
        format!("{CORE}{COURIER}\n"),
    ] {
        assert_eq!(uids(&text), Err(AccountsError::Malformed), "{text:?}");
    }
}

#[test]
fn two_roles_never_share_a_field() {
    for (from, to) in [
        ("499", "450"),
        ("_kxspike-courier", "_kxspike"),
        ("21234567", "01234567"),
    ] {
        let text = format!("{CORE}{}", COURIER.replace(from, to));
        assert_eq!(uids(&text), Err(AccountsError::Malformed), "{text:?}");
    }
}

#[test]
fn a_bad_field_is_refused() {
    let long = format!("_k{}", "a".repeat(30));
    for (from, to) in [
        (" 499", "  499"),
        (" 499", "\t499"),
        ("499\n", "499 \n"),
        ("499\n", "499\r\n"),
        ("499\n", "499"),
        ("499", "500"),
        ("499", "449"),
        ("499", "0499"),
        ("499", "+99"),
        ("499", ""),
        ("499", "4294967746"),
        ("_kxspike-courier", "kxspike-courier"),
        ("_kxspike-courier", "_"),
        ("_kxspike-courier", "_-kx"),
        ("_kxspike-courier", "_kX"),
        ("_kxspike-courier", "_kx_courier"),
        ("_kxspike-courier", long.as_str()),
        ("89AB", "89ab"),
        ("89AB", "89AG"),
        ("89AB-", "89AB"),
        ("456789ABCDEF", "456789ABCDEF-"),
        ("courier _", "COURIER _"),
    ] {
        let text = format!("{CORE}{}", COURIER.replacen(from, to, 1));
        assert_eq!(uids(&text), Err(AccountsError::Malformed), "{text:?}");
    }
    assert!(decode(b"core _k\xff").is_err());
    let longest = COURIER.replace("_kxspike-courier", &format!("_k{}", "a".repeat(29)));
    assert_eq!(uids(&format!("{CORE}{longest}")), Ok((450, 499)));
}

#[test]
fn more_than_the_cap_is_refused() {
    assert_eq!(decode(&[b'a'; 1_025]), Err(AccountsError::Malformed));
}

#[test]
fn a_file_that_root_does_not_own_is_refused() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let file = folder.join("accounts");
    fs::write(&file, format!("{CORE}{COURIER}")).unwrap();
    assert_eq!(read(&file), Err(AccountsError::Unsafe));
}

/// `/usr/bin/env` belongs to root on Linux and on macOS, in folders that belong to root.
#[test]
fn a_file_of_root_is_read_and_decoded() {
    assert_eq!(
        read(Path::new("/usr/bin/env")),
        Err(AccountsError::Malformed)
    );
    assert_eq!(read(Path::new("/usr/bin")), Err(AccountsError::Unsafe));
}

#[test]
fn a_folder_that_others_can_write_is_refused() {
    let link = Path::new("/tmp").join(format!("sa-s-12-{}", std::process::id()));
    symlink("/usr/bin/env", &link).unwrap();
    let outcome = read(&link);
    fs::remove_file(&link).unwrap();
    assert_eq!(outcome, Err(AccountsError::Unsafe));
}
