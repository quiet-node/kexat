//! One function for each row of the list, named after the row. Where Rust has two ways to write one use, both stand here.
use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, KeyInit, Tag, XChaCha20Poly1305, XNonce};
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

pub(crate) struct Failed;

pub(crate) fn random_bytes(out: &mut [u8; 32]) -> Result<(), Failed> {
    fn with_the_error(out: &mut [u8; 32]) -> Result<(), getrandom::Error> { getrandom::fill(out) }
    with_the_error(out).map_err(|_| Failed)?;
    getrandom::fill(out).map_err(|_| Failed)
}

pub(crate) fn key_derivation(key: &[u8; 32], salt: &[u8; 32], info: &[u8], out: &mut [u8; 32]) -> Result<(), Failed> {
    hkdf::Hkdf::<sha2::Sha256>::new(Some(salt), key).expand(info, out).map_err(|_| Failed)
}

pub(crate) fn sha_256(data: &[u8], out: &mut [u8; 32]) {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    hash.update(data);
    hash.update(b"an array");
    data.chunks(8).for_each(|part| hash.update(part));
    let mut more = |part: &[u8]| hash.update(part);
    more(data);
    let mut other = sha2::Sha256::new();
    Digest::update(&mut other, data);
    Digest::finalize_into(other, From::from(&mut *out));
    drop(sha2::Sha256::new());
    hash.finalize_into(out.into());
}

pub(crate) fn hmac_sha256(key: &[u8; 32], data: &[u8], out: &mut [u8; 32]) -> Result<(), Failed> {
    use hmac::{Mac, digest::FixedOutput};
    let mut mac = <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(key).map_err(|_| Failed)?;
    mac.update(data);
    let mut other = <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(key).map_err(|_| Failed)?;
    other.update(data);
    other.finalize_into(From::from(&mut *out));
    mac.finalize_into(out.into());
    Ok(())
}

pub(crate) fn comparison(a: &[u8; 32], b: &[u8; 32]) -> bool {
    bool::from(a[..].ct_eq(&b[..])) && bool::from(ConstantTimeEq::ct_eq(&a[..], &b[..]))
}

pub(crate) fn seal(key: &[u8; 32], nonce: &[u8; 24], data: &[u8], buffer: &mut [u8]) -> Result<[u8; 16], Failed> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| Failed)?;
    let tag = cipher.encrypt_inout_detached(nonce.into(), data, InOutBuf::from(&mut *buffer)).map_err(|_| Failed)?;
    let _: [u8; 16] = From::from(tag);
    let _: XNonce = (*nonce).into();
    let inner = || -> Result<Tag, Failed> {
        let cipher = Some(XChaCha20Poly1305::new_from_slice(key)).map(|c| c.map_err(|_| Failed)).ok_or(Failed)??;
        Ok(cipher.encrypt_inout_detached(&XNonce::from(*nonce), data, (&mut [0u8; 4][..]).into()).map_err(|_| Failed)?)
    };
    let _: Option<Tag> = inner().map(Some)?;
    let tag: Tag = cipher.encrypt_inout_detached(<&XNonce>::from(nonce), data, buffer.into()).map_err(|_| Failed)?;
    Ok(tag.into())
}

pub(crate) fn open(key: &[u8; 32], nonce: &[u8; 24], data: &[u8], buffer: &mut [u8], tag: &[u8; 16]) -> Result<(), Failed> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| Failed)?;
    cipher.decrypt_inout_detached(<&XNonce>::from(nonce), data, InOutBuf::from(&mut *buffer), <&Tag>::from(tag)).map_err(|_| Failed)?;
    let (own_nonce, own_tag): (XNonce, Tag) = ((*nonce).into(), Tag::from(*tag));
    let _: (XNonce, Tag) = (XNonce::from(*nonce), (*tag).into());
    cipher.decrypt_inout_detached(&own_nonce, data, InOutBuf::from(&mut *buffer), &own_tag).map_err(|_| Failed)?;
    cipher.decrypt_inout_detached(nonce.into(), data, buffer.into(), tag.into()).map_err(|_| Failed)
}

pub(crate) fn key_from_the_master_password(password: &[u8], salt: &[u8; 16], out: &mut [u8; 32]) -> Result<(), Failed> {
    use argon2::{Algorithm, Argon2, Block, Params, Version};
    fn parameters() -> Result<Params, argon2::Error> { Params::new(65_536, 3, 4, Some(32)) }
    let mut blocks = Vec::new();
    blocks.try_reserve_exact(65_536).map_err(|_| Failed)?;
    blocks.resize(65_536, Block::new());
    let done = Argon2::new(Algorithm::Argon2id, Version::V0x13, parameters().map_err(|_| Failed)?).hash_password_into_with_memory(password, salt, out, &mut blocks);
    for block in &mut blocks {
        block.zeroize();
    }
    done.map_err(|_| Failed)
}

pub(crate) fn wipe_after_a_computation(bytes: &mut [u8]) {
    bytes.zeroize();
    Zeroize::zeroize(bytes);
    zeroize::zeroize_stack::<16384>();
}

pub(crate) fn wipe_of_a_buffer(bytes: &mut [u8]) {
    bytes.zeroize();
}

pub(crate) fn locked_memory(size: usize) -> bool {
    let (protection, flags) = (libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON);
    unsafe {
        let start = libc::mmap(core::ptr::null_mut(), size, protection, flags, -1, 0);
        start != libc::MAP_FAILED && libc::mlock(start, size) == 0 && libc::munmap(start, size) == 0
    }
}

pub(crate) fn no_core_dump() -> bool {
    let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none) == 0 }
}

pub(crate) fn user_id_of_a_peer(socket: i32) -> Option<u32> {
    let (mut user, mut group) = (0, 0);
    (unsafe { libc::getpeereid(socket, &mut user, &mut group) } == 0).then_some(user)
}

pub(crate) fn clock() -> bool {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, &mut time) == 0 && time.tv_sec >= 0 && time.tv_nsec >= 0 }
}

pub(crate) fn own_account() -> u32 {
    unsafe { libc::geteuid() }
}

pub(crate) fn open_a_private_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)
}

pub(crate) fn read_a_password_at_the_terminal(prompt: &core::ffi::CStr, buffer: &mut [u8]) -> Option<bool> {
    use core::ffi::{c_char, c_int};
    unsafe extern "C" {
        fn readpassphrase(prompt: *const c_char, buffer: *mut c_char, size: usize, flags: c_int) -> *mut c_char;
    }
    let answer = unsafe { readpassphrase(prompt.as_ptr(), buffer.as_mut_ptr().cast(), buffer.len(), 0x02) };
    answer.is_null().then(|| std::io::Error::last_os_error().raw_os_error() == Some(libc::ENOTTY))
}

pub(crate) fn access_control_list(file: i32) -> bool {
    use core::ffi::{c_int, c_uint, c_void};
    unsafe extern "C" {
        fn acl_get_fd_np(file: c_int, kind: c_uint) -> *mut c_void;
        fn acl_free(list: *mut c_void) -> c_int;
    }
    let list = unsafe { acl_get_fd_np(file, 0x100) };
    list.is_null() || unsafe { acl_free(list) } != 0
}

pub(crate) fn no_access_control_list(error: Option<i32>) -> bool {
    error == Some(libc::ENOENT)
}

pub(crate) fn start_of_sqlite() -> bool {
    unsafe { libsqlite3_sys::sqlite3_initialize() == libsqlite3_sys::SQLITE_OK }
}

// The package that the list opens apart from some calls.
pub(crate) fn open_rusqlite(c: &rusqlite::Connection, number: i64) -> Result<usize, ()> {
    let all: &[&dyn rusqlite::ToSql] = &[&number];
    c.execute("x", all)?;
    c.execute("x", [number])
}
