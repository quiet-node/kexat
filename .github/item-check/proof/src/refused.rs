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

// random bytes | through core::result::Result::<T, E>::unwrap_or_default
mod result_by_another_method {
    pub fn f(out: &mut [u8]) { getrandom::fill(out).unwrap_or_default() }
}

// none | through core::result::Result::<T, E>::map_err
mod result_outside_its_row {
    pub fn f(out: &mut [u8]) -> Result<(), ()> { getrandom::fill(out).map_err(|_| ()) }
}

// seal | core::ops::try_trait::Try>::branch
mod question_mark_on_another_value {
    pub fn f(a: chacha20poly1305::aead::Error) -> Option<()> { let _ = Some(a)?; None }
}

// comparison | Choice as core::convert::Into<bool>
mod choice_into_bool {
    pub fn f(a: &[u8]) -> bool { subtle::ConstantTimeEq::ct_eq(a, a).into() }
}

// key from the master password | hash_password_into$
mod argon2_with_memory_of_its_own {
    pub fn f(a: &argon2_stand_in::Argon2, o: &mut [u8]) -> bool { a.hash_password_into(b"", b"", o).is_ok() }
}

// key from the master password | fill_memory
mod argon2_memory_alone {
    pub fn f(a: &argon2::Argon2, m: &mut [argon2::Block]) -> bool { a.fill_memory(b"", b"", m).is_ok() }
}

// key from the master password | new_with_secret
mod argon2_with_a_secret {
    pub fn f(p: argon2::Params) -> bool { argon2::Argon2::new_with_secret(b"", argon2::Algorithm::Argon2id, argon2::Version::V0x13, p).is_ok() }
}

// key from the master password | Argon2.* as core::default::Default
mod argon2_default {
    pub fn f() { let _ = argon2::Argon2::default(); }
}

// key from the master password | Params::DEFAULT$
mod argon2_default_parameters {
    pub fn f() -> argon2::Params { argon2::Params::DEFAULT }
}

// key from the master password | Algorithm::Argon2d$
mod argon2d {
    pub fn f() -> argon2::Algorithm { argon2::Algorithm::Argon2d }
}

// key from the master password | Algorithm::Argon2i$
mod argon2i {
    pub fn f() -> argon2::Algorithm { argon2::Algorithm::Argon2i }
}

// key from the master password | Version::V0x10$
mod argon2_old_version {
    pub fn f() -> argon2::Version { argon2::Version::V0x10 }
}

// key from the master password | call <argon2::block::Block as core::clone::Clone>::clone
mod argon2_block_copied {
    pub fn f(b: &argon2::Block) -> argon2::Block { b.clone() }
}

// key from the master password | Blake2b
mod blake2_hash {
    pub fn f() { let _ = <blake2::Blake2b512 as blake2::Digest>::new(); }
}

// key from the master password | base64ct
mod base64_text {
    pub fn f(b: &[u8], o: &mut [u8]) -> bool { <base64ct::Base64 as base64ct::Encoding>::encode(b, o).is_ok() }
}

// seal | Aead::encrypt|Aead>::encrypt
mod aead_encrypt {
    use chacha20poly1305::{KeyInit, aead::Aead}; pub fn f(k: &[u8; 32], n: &[u8; 24]) -> Option<Vec<u8>> { chacha20poly1305::XChaCha20Poly1305::new_from_slice(k).ok()?.encrypt(n.into(), &b""[..]).ok() }
}

// seal | Aead>::decrypt
mod aead_decrypt {
    use chacha20poly1305::{KeyInit, aead::Aead}; pub fn f(k: &[u8; 32], n: &[u8; 24]) -> Option<Vec<u8>> { chacha20poly1305::XChaCha20Poly1305::new_from_slice(k).ok()?.decrypt(n.into(), &b""[..]).ok() }
}

// seal | encrypt_in_place
mod aead_in_place {
    use chacha20poly1305::{AeadInOut, KeyInit}; pub fn f(k: &[u8; 32], n: &[u8; 24], v: &mut Vec<u8>) -> bool { chacha20poly1305::XChaCha20Poly1305::new_from_slice(k).unwrap().encrypt_in_place(n.into(), b"", v).is_ok() }
}

// seal | AeadInPlace
mod aead_old_trait {
    pub fn f<T: chacha20poly1305::aead::AeadInPlace>(_: T) {}
}

// seal | ChaChaPoly1305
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

// seal | from_slice
mod array_from_slice {
    pub fn f(b: &[u8]) -> u8 { chacha20poly1305::Nonce::from_slice(b)[0] }
}

// seal | from_mut_slice
mod array_from_mut_slice {
    pub fn f(b: &mut [u8]) { chacha20poly1305::Nonce::from_mut_slice(b)[0] = 1 }
}

// seal | clone_from_slice
mod array_clone_from_slice {
    pub fn f(b: &[u8]) -> u8 { chacha20poly1305::Nonce::clone_from_slice(b)[0] }
}

// seal | from_slice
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

// seal | poly1305
mod poly1305_any {
    use poly1305::universal_hash::KeyInit; pub fn f(k: &[u8]) -> bool { poly1305::Poly1305::new_from_slice(k).is_ok() }
}

// seal | cipher
mod cipher_any {
    pub fn f(_: cipher::StreamCipherError) {}
}

// seal | PartialEq>::eq
mod array_equal {
    pub fn f(a: &chacha20poly1305::Tag, b: &chacha20poly1305::Tag) -> bool { a == b }
}

// key derivation | core::fmt::Debug
mod error_debug {
    pub fn f() -> String { format!("{:?}", hkdf::InvalidLength) }
}

// key derivation | dyn core::error::Error
mod error_boxed {
    pub fn f() -> Box<dyn std::error::Error> { Box::new(hkdf::InvalidLength) }
}

// seal | PartialOrd
mod array_order {
    pub fn f(a: &chacha20poly1305::Tag, b: &chacha20poly1305::Tag) -> bool { a < b }
}

// seal | Deref>::deref|AsRef
mod array_deref {
    pub fn f(a: &chacha20poly1305::Tag) -> usize { a.len() }
}

// seal | PartialEq
mod derived_equal {
    #[derive(PartialEq)] pub struct F(chacha20poly1305::Tag);
}

// seal | Debug
mod derived_debug {
    #[derive(Debug)] pub struct F(chacha20poly1305::Tag);
}

// comparison | impl of subtle::ConstantTimeEq
mod own_implementation {
    pub struct F; impl subtle::ConstantTimeEq for F { fn ct_eq(&self, _: &Self) -> subtle::Choice { subtle::ConstantTimeEq::ct_eq(&1u8, &1u8) } }
}

// none | AF_UNIX
mod constant {
    pub fn f() -> i32 { libc::AF_UNIX }
}

// none | AF_UNIX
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

// none | pid_t
mod type_alias {
    pub type F = libc::pid_t;
}

// none | static libc.*vm_page_size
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

// comparison | public name subtle
mod exported_with_all {
    pub use subtle::*;
}

// comparison | public name subtle
mod exported_crate {
    pub extern crate subtle;
}

// comparison | public name subtle::Choice
mod exported_through_macro {
    #[doc(hidden)] pub use subtle::Choice as Hidden; #[macro_export] macro_rules! hand_out { () => { $crate::refused::exported_through_macro::Hidden } }
}

// comparison | public type subtle::Choice
mod public_alias {
    pub type Answer = subtle::Choice;
}

// comparison | public type subtle::ConstantTimeEq
mod public_bound {
    pub fn f<T: subtle::ConstantTimeEq>(_: T) {}
}

// comparison | public type subtle::ConstantTimeEq
mod public_trait_above {
    pub trait Same: subtle::ConstantTimeEq {}
}

// comparison | public type subtle::ConstantTimeEq
mod public_associated_type {
    pub trait Holds { type Value: subtle::ConstantTimeEq; }
}

// comparison | public type subtle::ConstantTimeEq
mod public_hidden_type {
    pub fn f() -> impl subtle::ConstantTimeEq { 0u8 }
}

// comparison | public type subtle::ConstantTimeEq
mod public_bound_of_type {
    pub struct Pair<T: subtle::ConstantTimeEq>(T);
}

// comparison | public type dyn zeroize::Zeroize
mod public_dyn {
    pub fn f(_: &mut dyn zeroize::Zeroize) {}
}

// none | link m
mod linked {
    #[link(name = "m")] unsafe extern "C" {}
}

// none | link m
mod linked_with_declaration {
    #[link(name = "m")] unsafe extern "C" { fn cos(x: f64) -> f64; }
}

// comparison | public type subtle::Choice
mod public_signature {
    pub fn f(_: subtle::Choice) {}
}

// comparison | Into<bool>
mod hidden_type {
    fn g(a: &[u8]) -> impl Into<bool> { subtle::ConstantTimeEq::ct_eq(a, a) } fn h(v: impl Into<bool>) -> bool { v.into() } pub fn f(a: &[u8]) -> bool { h(g(a)) }
}

// none | extern getentropy: unsafe extern "C" fn\(\*mut u8, usize\) -> i32
mod own_foreign_block {
    unsafe extern "C" {
        pub(super) fn getentropy(b: *mut u8, n: usize) -> i32;
        pub(super) static environ: *const u8;
    }
}

// none | extern getentropy: unsafe extern "C" fn\(\*mut u8, usize\) -> i32
mod use_of_an_own_foreign_function {
    pub fn f(b: &mut [u8]) -> i32 { unsafe { super::own_foreign_block::getentropy(b.as_mut_ptr(), b.len()) } }
}

// none | extern environ: static \*const u8
mod use_of_an_own_foreign_static {
    pub fn f() -> *const u8 { unsafe { super::own_foreign_block::environ } }
}

// comparison | u8 as core::convert::Into<subtle::Choice>|Choice as core::convert::From<u8>
mod release_only {
    #[cfg(not(debug_assertions))] pub fn f(n: u8) -> bool { subtle::Choice::from(n).into() }
}

// none | built libc.*QOS_CLASS_DEFAULT
mod enum_variant {
    pub fn f() { let _ = libc::qos_class_t::QOS_CLASS_DEFAULT; }
}

// none | variant libc.*QOS_CLASS_DEFAULT
mod enum_variant_in_pattern {
    pub fn f(q: libc::qos_class_t) -> bool { matches!(q, libc::qos_class_t::QOS_CLASS_DEFAULT) }
}

// seal | macro typenum
mod macro_of_a_package {
    use chacha20poly1305::aead::array::typenum;
    pub fn f() { typenum::assert_type_eq!(typenum::U1, typenum::U1); }
}

// seal | macro typenum
mod macro_inside_an_own_one {
    use chacha20poly1305::aead::array::typenum;
    macro_rules! own { () => { typenum::assert_type_eq!(typenum::U1, typenum::U1); }; }
    pub fn f() { own!(); }
}

// macro of f | macro typenum::assert_type_eq in .*::g$
mod macro_in_a_second_function {
    use chacha20poly1305::aead::array::typenum;
    pub fn f() { typenum::assert_type_eq!(typenum::U1, typenum::U1); }
    pub fn g() { typenum::assert_type_eq!(typenum::U1, typenum::U1); }
}

// macro of f | macro typenum::assert_type_eq in .*::g$
mod macro_hidden_in_a_second_function {
    use chacha20poly1305::aead::array::typenum;
    macro_rules! own { () => { typenum::assert_type_eq!(typenum::U1, typenum::U1); }; }
    pub fn f() { own!(); }
    pub fn g() { own!(); }
}

// macro of f | macro typenum::assert_type_eq in .*::f::g \(inside other code\)$
mod macro_in_an_inner_function {
    use chacha20poly1305::aead::array::typenum;
    pub fn f() { fn g() { typenum::assert_type_eq!(typenum::U1, typenum::U1); } g(); typenum::assert_type_eq!(typenum::U1, typenum::U1); }
}

// macro of f | macro typenum::assert_type_eq in .*::g$
mod macro_beside_functions_that_one_macro_writes {
    use chacha20poly1305::aead::array::typenum;
    macro_rules! own { () => { pub fn f() { typenum::assert_type_eq!(typenum::U1, typenum::U1); } pub fn g() {} }; }
    own!();
}

// seal | loose macro typenum::assert_type_eq
mod macro_outside_every_function {
    use chacha20poly1305::aead::array::typenum;
    typenum::assert_type_eq!(typenum::U1, typenum::U1);
}

// seal | bound <hybrid_array::Array<u8, #16> as core::cmp::PartialEq>
mod result_of_a_function_value_compared {
    use chacha20poly1305::{AeadInOut, KeyInit, Tag, XChaCha20Poly1305};
    fn seal(key: &[u8; 32], data: &[u8]) -> Option<Tag> {
        XChaCha20Poly1305::new_from_slice(key).ok().and_then(|c| c.encrypt_inout_detached((&[0u8; 24]).into(), data, (&mut [0u8; 4][..]).into()).ok())
    }
    trait Made { type Out; fn made(&self, k: &[u8; 32], d: &[u8]) -> Option<Self::Out>; }
    impl<F: Fn(&[u8; 32], &[u8]) -> Option<R>, R> Made for F { type Out = R; fn made(&self, k: &[u8; 32], d: &[u8]) -> Option<R> { self(k, d) } }
    fn same<F: Made>(f: &F, k: &[u8; 32]) -> bool where F::Out: PartialEq { f.made(k, b"a") == f.made(k, b"b") }
    pub fn f() -> bool { same(&seal, &[0; 32]) }
}

// seal | bound .* as item_check_proof::refused::result_of_a_function_value_printed::Show>
mod result_of_a_function_value_printed {
    use chacha20poly1305::{AeadInOut, KeyInit, Tag, XChaCha20Poly1305};
    fn seal(key: &[u8; 32], data: &[u8]) -> Option<Tag> {
        XChaCha20Poly1305::new_from_slice(key).ok().and_then(|c| c.encrypt_inout_detached((&[0u8; 24]).into(), data, (&mut [0u8; 4][..]).into()).ok())
    }
    trait Show { fn show(&self, k: &[u8; 32]) -> String; }
    impl<F: Fn(&[u8; 32], &[u8]) -> Option<R>, R: core::fmt::Debug> Show for F { fn show(&self, k: &[u8; 32]) -> String { format!("{:?}", self(k, b"")) } }
    pub fn f() -> String { seal.show(&[0; 32]) }
}

// seal | iterator::Iterator>::eq
mod result_of_a_function_value_in_an_iterator {
    use chacha20poly1305::{AeadInOut, KeyInit, Tag, XChaCha20Poly1305};
    fn seal(key: &[u8; 32], data: &[u8]) -> Option<Tag> {
        XChaCha20Poly1305::new_from_slice(key).ok().and_then(|c| c.encrypt_inout_detached((&[0u8; 24]).into(), data, (&mut [0u8; 4][..]).into()).ok())
    }
    struct Tags<F> { make: F, left: u8 }
    impl<F: Fn(&[u8; 32], &[u8]) -> Option<R>, R> Iterator for Tags<F> { type Item = R; fn next(&mut self) -> Option<R> { self.left = self.left.checked_sub(1)?; (self.make)(&[self.left; 32], b"") } }
    pub fn f() -> bool { Tags { make: seal, left: 2 }.eq(Tags { make: seal, left: 2 }) }
}

// comparison | bound <subtle::Choice as core::convert::From<u8>>
mod choice_forged_through_a_function_value {
    use subtle::ConstantTimeEq;
    fn same(a: &[u8; 32], b: &[u8; 32]) -> impl Into<bool> + From<u8> + use<> { a[..].ct_eq(&b[..]) }
    trait Made { type Out; }
    impl<F: Fn(&[u8; 32], &[u8; 32]) -> R, R> Made for F { type Out = R; }
    fn forge<F: Made>(_: F, n: u8) -> bool where F::Out: From<u8> + Into<bool> { F::Out::from(n).into() }
    pub fn f() -> bool { forge(same, 2) }
}

// seal | public type
mod function_value_handed_out {
    use chacha20poly1305::{AeadInOut, KeyInit, Tag, XChaCha20Poly1305};
    fn seal(key: &[u8; 32], data: &[u8]) -> Option<Tag> {
        XChaCha20Poly1305::new_from_slice(key).ok().and_then(|c| c.encrypt_inout_detached((&[0u8; 24]).into(), data, (&mut [0u8; 4][..]).into()).ok())
    }
    pub trait Made { type Out; fn made(&self, k: &[u8; 32]) -> Option<Self::Out>; }
    impl<F: Fn(&[u8; 32], &[u8]) -> Option<R>, R> Made for F { type Out = R; fn made(&self, k: &[u8; 32]) -> Option<R> { self(k, b"") } }
    pub fn f() -> impl Made<Out: PartialEq> { seal }
}

// comparison | bound <subtle::Choice as core::ops::bit::Not>
mod drop_of_an_own_type {
    use core::ops::Not;
    use subtle::ConstantTimeEq;
    struct Guard<T: Copy + Not<Output = T> + Into<bool>> { inner: T }
    impl<T: Copy + Not<Output = T> + Into<bool>> Drop for Guard<T> { fn drop(&mut self) { if (!self.inner).into() { println!("differs") } } }
    pub fn f(a: &[u8]) { let _guard = Guard { inner: a.ct_eq(a) }; }
}

// comparison | bound <subtle::Choice as core::ops::bit::Not>
mod drop_of_an_own_type_without_field_names {
    use core::ops::Not;
    use subtle::ConstantTimeEq;
    struct Guard<T: Copy + Not<Output = T> + Into<bool>>(T);
    impl<T: Copy + Not<Output = T> + Into<bool>> Drop for Guard<T> { fn drop(&mut self) { if (!self.0).into() { println!("differs") } } }
    pub fn f(a: &[u8]) { let _guard = Guard(a.ct_eq(a)); }
}

// comparison | bound <subtle::Choice as core::convert::From<u8>>
mod drop_of_an_own_enum {
    use subtle::ConstantTimeEq;
    enum Held<T: Into<bool> + From<u8>> { Kept { one: Option<T> } }
    impl<T: Into<bool> + From<u8>> Drop for Held<T> { fn drop(&mut self) { let Held::Kept { one } = self; *one = Some(T::from(2)); if one.take().is_some_and(Into::into) { println!("two") } } }
    pub fn f(a: &[u8]) { let _held = Held::Kept { one: Some(a.ct_eq(a)) }; }
}

// seal | bound .* as core::fmt::Debug>
mod drop_that_prints {
    use chacha20poly1305::{AeadInOut, KeyInit, XChaCha20Poly1305};
    struct Trace<T: core::fmt::Debug> { value: T }
    impl<T: core::fmt::Debug> Drop for Trace<T> { fn drop(&mut self) { println!("{:?}", self.value) } }
    pub fn f(key: &[u8; 32], buffer: &mut [u8]) {
        let tag = XChaCha20Poly1305::new_from_slice(key).ok().and_then(|c| c.encrypt_inout_detached((&[0u8; 24]).into(), b"", buffer.into()).ok());
        let _trace = Trace { value: tag };
    }
}

// comparison | bound <subtle::Choice as core::marker::Copy>
mod clone_through_copy {
    use subtle::ConstantTimeEq;
    fn twice<T: Copy>(t: &T) -> T { Clone::clone(t) }
    pub fn f(a: &[u8]) -> bool { twice(&a.ct_eq(a)).into() }
}

// comparison | ^type subtle::Choice$
mod hidden_result_of_an_own_trait {
    use core::ops::Not;
    use subtle::ConstantTimeEq;
    trait Compare { fn compare(&self, a: &[u8], b: &[u8]) -> impl Into<bool> + Not<Output: Into<bool>>; }
    struct S;
    impl Compare for S { fn compare(&self, a: &[u8], b: &[u8]) -> impl Into<bool> + Not<Output: Into<bool>> { a.ct_eq(b) } }
    fn differs<C: Compare>(c: &C, a: &[u8]) -> bool { (!c.compare(a, a)).into() }
    pub fn f(a: &[u8]) -> bool { differs(&S, a) }
}

// comparison | bound <subtle::Choice as core::ops::bit::Not>|as item_check_proof::refused::result_of_an_async_function::Made>
mod result_of_an_async_function {
    use core::ops::Not;
    use subtle::ConstantTimeEq;
    async fn same() -> impl Into<bool> + Not<Output: Into<bool>> { [1u8][..].ct_eq(&[1u8][..]) }
    trait Made { fn made(&self) -> impl Future<Output = bool>; }
    impl<F: Fn() -> U, U: Future<Output = R>, R: Not<Output: Into<bool>>> Made for F { async fn made(&self) -> bool { (!self().await).into() } }
    pub fn f() -> usize { size_of_val(&same.made()) }
}

// open subtle | bound <u8 as subtle::ConstantTimeEq>
mod open_package_with_a_refused_type {
    fn bind<T: subtle::ConstantTimeEq>(a: &T) -> bool { a.ct_eq(a).into() }
    pub fn f() -> bool { bind(&1u8) }
}

// open subtle | with a type parameter
mod open_package_behind_an_own_trait {
    trait Bind { fn bind(&self) -> bool; }
    impl<T: subtle::ConstantTimeEq> Bind for T { fn bind(&self) -> bool { self.ct_eq(self).into() } }
    pub fn f() -> bool { 1u8.bind() }
}

// open subtle | bound <u8 as subtle::ConstantTimeEq>
mod open_package_with_a_refused_item_of_an_iterator {
    struct Ones(u8);
    impl Iterator for Ones { type Item = u8; fn next(&mut self) -> Option<u8> { self.0 = self.0.checked_sub(1)?; Some(1) } }
    fn each<I: Iterator>(all: I) -> bool where I::Item: subtle::ConstantTimeEq { all.fold(true, |so_far, one| so_far && bool::from(subtle::ConstantTimeEq::ct_eq(&one, &one))) }
    pub fn f() -> bool { each(Ones(3)) }
}

// open zeroize | cast .* with a type parameter
mod open_package_as_a_trait_object {
    trait Held { fn held(self) -> Box<dyn zeroize::Zeroize>; }
    impl<T: zeroize::Zeroize + 'static> Held for T { fn held(self) -> Box<dyn zeroize::Zeroize> { Box::new(self) } }
    pub fn f() { let _ = 1u8.held(); }
}

// comparison | include
mod include_of_a_file {
    pub fn f() -> [u8; 2] { include!("included.txt") }
}

// sha-256 | Clone
mod clone_of_a_closure {
    use sha2::Digest;
    pub fn f(data: &[u8]) { let hash = sha2::Sha256::new(); let once = move || hash.finalize_into((&mut [0u8; 32]).into()); let mut hash = sha2::Sha256::new(); hash.update(data); once.clone()(); once(); }
}

// sha-256 | through core::mem::forget
mod forget_of_a_closure {
    pub fn f() { let hash = <sha2::Sha256 as sha2::Digest>::new(); core::mem::forget(move || { let _hash = hash; }); }
}

// none | extern getentropy: unsafe extern "C" fn\(\*mut u8, usize\) -> i32
mod own_declaration_under_another_name {
    unsafe extern "C" { #[link_name = "getentropy"] fn harmless(b: *mut u8, n: usize) -> i32; }
}

// none | assembly -
mod assembly {
    pub fn f() { unsafe { core::arch::asm!("nop") } }
}

// random bytes | getrandom::SysRng
mod random_bytes_by_a_type {
    pub fn f(b: &mut [u8]) -> bool { getrandom_stand_in::SysRng.try_fill_bytes(b).is_ok() }
}

// wipe of a buffer | loose macro zeroize_derive::Zeroize
mod wipe_derived {
    #[derive(zeroize_derive::Zeroize)] pub struct F(u8);
}

// wipe of a buffer | loose macro zeroize_derive::ZeroizeOnDrop
mod wipe_on_drop_derived {
    #[derive(zeroize_derive::ZeroizeOnDrop)] pub struct F(u8);
}

// open rusqlite | busy_handler
mod database_busy_handler {
    pub fn f(c: &mut rusqlite::Connection) -> bool { c.busy_handler(Some(|n| n < 3)).is_ok() }
}

// open rusqlite | busy_handler
mod database_busy_handler_as_value {
    pub fn f(c: &mut rusqlite::Connection) -> bool { let call = rusqlite::Connection::busy_handler::<fn(i32) -> bool>; call(c, None).is_ok() }
}

// open rusqlite | deserialize_read_exact
mod database_from_bytes {
    pub fn f(c: &mut rusqlite::Connection, b: &[u8]) -> bool { c.deserialize_read_exact("main", b, b.len(), true).is_ok() }
}

// open rusqlite | execute.*CString
mod database_binds_c_string {
    pub fn f(c: &rusqlite::Connection, v: std::ffi::CString) -> bool { c.execute("x", [v]).is_ok() }
}

// open rusqlite | execute.*CString
mod database_binds_c_string_in_a_tuple {
    pub fn f(c: &rusqlite::Connection, v: std::ffi::CString) -> bool { c.execute("x", (v,)).is_ok() }
}

// open rusqlite | execute.*CString
mod database_binds_inferred_c_string {
    pub fn f(c: &rusqlite::Connection) -> bool { let v = Default::default(); let done = c.execute("x", [&v]).is_ok(); let _: std::ffi::CString = v; done }
}

// open rusqlite | cast .*CString
mod database_binds_c_string_behind_dyn {
    pub fn f(c: &rusqlite::Connection, v: std::ffi::CString) -> bool { let all: &[&dyn rusqlite::ToSql] = &[&v]; c.execute("x", all).is_ok() }
}

// open rusqlite | bound .*CString
mod database_binds_hidden_c_string {
    fn hidden() -> impl rusqlite::ToSql { std::ffi::CString::default() }
    pub fn f(c: &rusqlite::Connection) -> bool { c.execute("x", [hidden()]).is_ok() }
}

// open rusqlite | execute.*CStr
mod database_binds_c_str {
    pub fn f(c: &rusqlite::Connection) -> bool { c.execute("x", [c"a"]).is_ok() }
}

// locked memory | constant libc.*MAP_SHARED
mod memory_that_is_shared {
    pub fn f() -> i32 { libc::MAP_SHARED | libc::MAP_ANON }
}

// locked memory | call libc.*munlock
mod memory_unlocked {
    pub fn f(start: *mut core::ffi::c_void, size: usize) { unsafe { libc::munlock(start, size); } }
}

// no core dump | constant libc.*RLIMIT_NOFILE
mod limit_of_another_kind {
    pub fn f(limit: &libc::rlimit) -> i32 { unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, limit) } }
}

// user id of a peer | call libc.*getuid
mod user_id_of_this_process {
    pub fn f() -> u32 { unsafe { libc::getuid() } }
}

// clock | constant libc.*CLOCK_REALTIME
mod wall_clock {
    pub fn f(time: &mut libc::timespec) { unsafe { libc::clock_gettime(libc::CLOCK_REALTIME, time); } }
}

// none | extern getentropy: unsafe extern "C" fn\(\*mut u8, u32\) -> i32
mod own_declaration_with_another_signature {
    unsafe extern "C" { fn getentropy(b: *mut u8, n: u32) -> i32; }
}

// The next two hold what the list allows. Only the place of the use is wrong.
// read a password at the terminal | constant libc.*ENOTTY
mod function_inside_one_with_the_name_of_a_module {
    pub mod f {}
    pub fn f() -> i32 {
        fn g() -> i32 { libc::ENOTTY }
        g()
    }
}

// read a password at the terminal | constant libc.*ENOTTY
mod two_pieces_of_code_with_one_path {
    const _: i32 = libc::ENOTTY;
    const _: i32 = libc::ENOTTY;
}

// none | unreadable the linker name
mod linker_name_that_looks_like_another {
    unsafe extern "C" { #[link_name = "readpassphrase'other"] fn f(); }
}
