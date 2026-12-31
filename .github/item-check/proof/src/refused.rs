//! Each module makes one use that the check has to refuse. The line above it names the row of the list that the module pretends to be, and what the refusal has to name.

// comparison | Choice as core::convert::From<u8>
mod choice_from_number {
    pub fn f(n: u8) -> bool { subtle::Choice::from(n).into() }
}

// comparison | u8 as core::convert::Into<subtle::Choice>
mod choice_inferred {
    pub fn f(n: u8) -> bool { let mut c = subtle::ConstantTimeEq::ct_eq(&n, &n); c = n.into(); c.into() }
}

// comparison | Choice as core::convert::From<u8>
mod choice_function_value {
    pub fn f(n: Option<u8>) -> bool { n.map(subtle::Choice::from).map(bool::from).unwrap_or(false) }
}

// comparison | unwrap_u8
mod choice_unwrap {
    pub fn f(a: &[u8]) -> u8 { subtle::ConstantTimeEq::ct_eq(a, a).unwrap_u8() }
}

// comparison | ops::bit::Not
mod choice_not {
    pub fn f(a: &[u8]) -> bool { (!subtle::ConstantTimeEq::ct_eq(a, a)).into() }
}

// comparison | ops::bit::BitAnd
mod choice_and {
    pub fn f(a: &[u8]) -> bool { let c = subtle::ConstantTimeEq::ct_eq(a, a); (c & c).into() }
}

// comparison | CtOption
mod ct_option {
    pub fn f(a: &[u8]) -> Option<u8> { subtle::CtOption::new(1u8, subtle::ConstantTimeEq::ct_eq(a, a)).into() }
}

// comparison | BlackBox
mod black_box {
    pub fn f(a: &[u8]) -> u8 { subtle::BlackBox::new(a[0]).get() }
}

// comparison | conditional_swap
mod conditional_swap {
    pub fn f(a: &mut u8, b: &mut u8) { let c = subtle::ConstantTimeEq::ct_eq(a, b); subtle::ConditionallySelectable::conditional_swap(a, b, c) }
}

// comparison | u8 as subtle::ConstantTimeEq
mod ct_eq_other_type {
    pub fn f(a: u8, b: u8) -> bool { subtle::ConstantTimeEq::ct_eq(&a, &b).into() }
}

// seal and open | Aead::encrypt|Aead>::encrypt
mod aead_encrypt {
    use chacha20poly1305::{KeyInit, aead::Aead}; pub fn f(k: &[u8; 32], n: &[u8; 24]) -> Option<Vec<u8>> { chacha20poly1305::XChaCha20Poly1305::new_from_slice(k).ok()?.encrypt(n.into(), &b""[..]).ok() }
}

// seal and open | Aead>::decrypt
mod aead_decrypt {
    use chacha20poly1305::{KeyInit, aead::Aead}; pub fn f(k: &[u8; 32], n: &[u8; 24]) -> Option<Vec<u8>> { chacha20poly1305::XChaCha20Poly1305::new_from_slice(k).ok()?.decrypt(n.into(), &b""[..]).ok() }
}

// seal and open | encrypt_in_place
mod aead_in_place {
    use chacha20poly1305::{AeadInOut, KeyInit}; pub fn f(k: &[u8; 32], n: &[u8; 24], v: &mut Vec<u8>) -> bool { chacha20poly1305::XChaCha20Poly1305::new_from_slice(k).unwrap().encrypt_in_place(n.into(), b"", v).is_ok() }
}

// seal and open | AeadInPlace
mod aead_old_trait {
    pub fn f<T: chacha20poly1305::aead::AeadInPlace>(_: T) {}
}

// seal and open | ChaChaPoly1305
mod other_cipher {
    use chacha20poly1305::KeyInit; pub fn f(k: &[u8]) -> bool { chacha20poly1305::ChaChaPoly1305::<poly1305::Poly1305>::new_from_slice(k).is_ok() }
}

// key derivation | SimpleHkdf
mod simple_hkdf {
    pub fn f(k: &[u8]) { let _ = hkdf::SimpleHkdf::<sha2::Sha256>::new(None, k); }
}

// key derivation | from_prk
mod hkdf_from_prk {
    pub fn f(k: &[u8]) -> bool { hkdf::Hkdf::<sha2::Sha256>::from_prk(k).is_ok() }
}

// key derivation | expand_multi_info
mod hkdf_multi {
    pub fn f(k: &[u8], o: &mut [u8]) -> bool { hkdf::Hkdf::<sha2::Sha256>::new(None, k).expand_multi_info(&[], o).is_ok() }
}

// key derivation | Sha512
mod hkdf_other_hash {
    pub fn f(k: &[u8]) { let _ = hkdf::Hkdf::<sha2::Sha512>::new(None, k); }
}

// hmac-sha256 | SimpleHmac
mod simple_hmac {
    pub fn f(k: &[u8]) -> bool { <hmac::SimpleHmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(k).is_ok() }
}

// hmac-sha256 | SimpleHmacReset
mod simple_hmac_reset {
    pub fn f(k: &[u8]) -> bool { <hmac::SimpleHmacReset<sha2::Sha256> as hmac::KeyInit>::new_from_slice(k).is_ok() }
}

// hmac-sha256 | block_api
mod hmac_block_api {
    use hmac::block_api; pub fn f() {}
}

// hmac-sha256 | verify_slice
mod mac_verify_slice {
    use hmac::{KeyInit, Mac}; pub fn f(k: &[u8]) -> bool { hmac::Hmac::<sha2::Sha256>::new_from_slice(k).unwrap().verify_slice(k).is_ok() }
}

// hmac-sha256 | verify_truncated_left
mod mac_verify_left {
    use hmac::{KeyInit, Mac}; pub fn f(k: &[u8]) -> bool { hmac::Hmac::<sha2::Sha256>::new_from_slice(k).unwrap().verify_truncated_left(k).is_ok() }
}

// hmac-sha256 | verify_truncated_right
mod mac_verify_right {
    use hmac::{KeyInit, Mac}; pub fn f(k: &[u8]) -> bool { hmac::Hmac::<sha2::Sha256>::new_from_slice(k).unwrap().verify_truncated_right(k).is_ok() }
}

// hmac-sha256 | into_bytes
mod mac_into_bytes {
    use hmac::{KeyInit, Mac}; pub fn f(k: &[u8]) { let _ = hmac::Hmac::<sha2::Sha256>::new_from_slice(k).unwrap().finalize().into_bytes(); }
}

// sha-256 | block_api
mod sha2_block_api {
    use sha2::block_api; pub fn f() {}
}

// sha-256 | SerializableState
mod sha2_state {
    use sha2::digest::common::hazmat::SerializableState; pub fn f() { let _ = sha2::Sha256::default().serialize(); }
}

// sha-256 | Sha512
mod sha2_other_size {
    pub fn f(d: &[u8]) { let _ = <sha2::Sha512 as sha2::Digest>::digest(d); }
}

// random bytes | getrandom::u32
mod random_u32 {
    pub fn f() -> bool { getrandom::u32().is_ok() }
}

// random bytes | getrandom::u64
mod random_u64 {
    pub fn f() -> bool { getrandom::u64().is_ok() }
}

// wipe after a computation | Zeroizing
mod zeroizing {
    pub fn f() -> u8 { *zeroize::Zeroizing::new(1u8) }
}

// wipe after a computation | zeroize_flat_type
mod zeroize_flat {
    pub fn f(n: &mut u32) { unsafe { zeroize::zeroize_flat_type(n) } }
}

// wipe after a computation | u32 as zeroize::Zeroize
mod zeroize_other_type {
    pub fn f(n: &mut u32) { zeroize::Zeroize::zeroize(n) }
}

// seal and open | from_slice
mod array_from_slice {
    pub fn f(b: &[u8]) -> u8 { chacha20poly1305::Nonce::from_slice(b)[0] }
}

// seal and open | from_mut_slice
mod array_from_mut_slice {
    pub fn f(b: &mut [u8]) { chacha20poly1305::Nonce::from_mut_slice(b)[0] = 1 }
}

// seal and open | clone_from_slice
mod array_clone_from_slice {
    pub fn f(b: &[u8]) -> u8 { chacha20poly1305::Nonce::clone_from_slice(b)[0] }
}

// seal and open | from_slice
mod array_from_slice_inferred {
    pub fn f(b: &[u8], n: &[u8; 12]) -> u8 { let mut a: &chacha20poly1305::Nonce = n.into(); a = chacha20poly1305::aead::array::Array::from_slice(b); a[0] }
}

// none | CMSG_NXTHDR
mod cmsg_nxthdr {
    pub unsafe fn f(a: *const libc::msghdr, b: *const libc::cmsghdr) { unsafe { libc::CMSG_NXTHDR(a, b); } }
}

// none | FD_SET
mod fd_set {
    pub unsafe fn f(a: *mut libc::fd_set) { unsafe { libc::FD_SET(1, a) } }
}

// none | FD_CLR
mod fd_clr {
    pub unsafe fn f(a: *mut libc::fd_set) { unsafe { libc::FD_CLR(1, a) } }
}

// none | FD_ISSET
mod fd_isset {
    pub unsafe fn f(a: *const libc::fd_set) -> bool { unsafe { libc::FD_ISSET(1, a) } }
}

// seal and open | poly1305
mod poly1305_any {
    use poly1305::universal_hash::KeyInit; pub fn f(k: &[u8]) -> bool { poly1305::Poly1305::new_from_slice(k).is_ok() }
}

// seal and open | cipher
mod cipher_any {
    pub fn f(_: cipher::StreamCipherError) {}
}

// key derivation | InvalidLength as core::cmp::PartialEq
mod error_equal {
    pub fn f() -> bool { hkdf::InvalidLength == hkdf::InvalidLength }
}

// key derivation | core::fmt::Debug
mod error_debug {
    pub fn f() -> String { format!("{:?}", hkdf::InvalidLength) }
}

// key derivation | dyn core::error::Error
mod error_boxed {
    pub fn f() -> Box<dyn std::error::Error> { Box::new(hkdf::InvalidLength) }
}

// seal and open | PartialOrd
mod array_order {
    pub fn f(a: &chacha20poly1305::Tag, b: &chacha20poly1305::Tag) -> bool { a < b }
}

// seal and open | Deref>::deref|AsRef
mod array_deref {
    pub fn f(a: &chacha20poly1305::Tag) -> usize { a.len() }
}

// seal and open | PartialEq
mod derived_equal {
    #[derive(PartialEq)] pub struct F(chacha20poly1305::Tag);
}

// seal and open | Debug
mod derived_debug {
    #[derive(Debug)] pub struct F(chacha20poly1305::Tag);
}

// comparison | impl of subtle::ConstantTimeEq
mod own_implementation {
    pub struct F; impl subtle::ConstantTimeEq for F { fn ct_eq(&self, _: &Self) -> subtle::Choice { subtle::ConstantTimeEq::ct_eq(&1u8, &1u8) } }
}

// none | libc::AF_UNIX
mod constant {
    pub fn f() -> i32 { libc::AF_UNIX }
}

// none | libc::AF_UNIX
mod constant_in_pattern {
    pub fn f(n: i32) -> bool { matches!(n, libc::AF_UNIX) }
}

// none | field libc
mod field {
    pub fn f(t: &libc::timespec) -> i64 { t.tv_sec as i64 }
}

// none | built libc
mod built {
    pub fn f() { let _ = libc::timespec { tv_sec: 0, tv_nsec: 0 }; }
}

// none | libc::c_int|libc::pid_t
mod type_alias {
    pub type F = libc::pid_t;
}

// none | libc::environ|libc::vm_page_size
mod static_item {
    pub fn f() -> bool { unsafe { libc::vm_page_size == 0 } }
}

// comparison | name subtle
mod module {
    use subtle as other; pub fn f() {}
}

// comparison | public name subtle::Choice
mod exported {
    pub use subtle::Choice;
}

// comparison | public type subtle::Choice
mod public_signature {
    pub fn f(_: subtle::Choice) {}
}

// comparison | Into<bool>
mod hidden_type {
    fn g(a: &[u8]) -> impl Into<bool> { subtle::ConstantTimeEq::ct_eq(a, a) } fn h(v: impl Into<bool>) -> bool { v.into() } pub fn f(a: &[u8]) -> bool { h(g(a)) }
}

// none | extern block
mod own_foreign_block {
    unsafe extern "C" { fn getentropy(b: *mut u8, n: usize) -> i32; }
}

// comparison | u8 as core::convert::Into<subtle::Choice>|Choice as core::convert::From<u8>
mod release_only {
    #[cfg(not(debug_assertions))] pub fn f(n: u8) -> bool { subtle::Choice::from(n).into() }
}
