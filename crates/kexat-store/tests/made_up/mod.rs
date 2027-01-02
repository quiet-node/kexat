//! `create` and `open` with one master password, for the test programs in this folder. It is made up.

use std::path::Path;

use kexat_store::{OpenVault, StoreError};
use kexat_sys::SecretBuf;

const PASSWORD: &[u8] = b"made-up master password";

fn password() -> SecretBuf {
    let mut password = SecretBuf::new(PASSWORD.len()).unwrap();
    password.expose_mut().copy_from_slice(PASSWORD);
    password
}

pub fn create(folder: &Path) -> Result<(), StoreError> {
    kexat_store::create(folder, password(), PASSWORD.len())
}

pub fn open(folder: &Path) -> Result<OpenVault, StoreError> {
    kexat_store::open(folder, password(), PASSWORD.len())
}
