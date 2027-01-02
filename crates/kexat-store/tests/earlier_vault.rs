//! A newer build opens the vault of an earlier one (ADR 0059, amendment of 2026-12-31, item 8).
//! The published programs of each version made its vault in `Fixtures/compat/`. Every value is made up.
#![cfg(test)]

use std::{env, fs, os::unix::fs::PermissionsExt, path::Path};

use kexat_store::{FoundLogin, OpenVault, StoreError};
use kexat_sys::SecretBuf;

const PASSWORD: &[u8] = b"made-up value for a test, not a secret";

fn open(folder: &Path) -> Result<OpenVault, StoreError> {
    let mut password = SecretBuf::new(PASSWORD.len()).unwrap();
    password.expose_mut().copy_from_slice(PASSWORD);
    kexat_store::open(folder, password, PASSWORD.len())
}

/// The vault of 0.0.1, made by `kexat setup` and `kexat add`, opens and shows its login.
#[test]
fn the_vault_of_0_0_1_opens() {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Fixtures/compat/0.0.1");
    let folder = env::temp_dir().join(format!("kexat-earlier-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    for name in ["vault.key", "vault.db"] {
        // Git does not keep the permissions that the vault asks for.
        let copy = folder.join(name);
        fs::copy(kept.join(name), &copy).unwrap();
        fs::set_permissions(&copy, fs::Permissions::from_mode(0o600)).unwrap();
    }

    let vault = open(&folder).unwrap();
    let (logins, _) = vault.list_logins(None, 2).unwrap();
    let names: Vec<_> = logins.iter().map(|login| login.name.as_str()).collect();
    assert_eq!(names, ["made-up-login"]);
    let FoundLogin::One { username, password } =
        vault.find_by_name(b"made-up-login", None, 1).unwrap()
    else {
        panic!("the login is there once");
    };
    assert_eq!(username, "made-up-user");
    assert!(password.expose() == b"made-up password of a test");

    drop(vault);
    fs::remove_dir_all(&folder).unwrap();
}
