//! Entry into the macOS sandbox (macOS only).

use std::ffi::{CStr, c_char, c_int};
use std::io;

unsafe extern "C" {
    fn sandbox_init(profile: *const c_char, flags: u64, error: *mut *mut c_char) -> c_int;
    fn sandbox_free_error(error: *mut c_char);
}

/// Puts this process into the sandbox that the text `profile` describes. There is no way back out.
///
/// Apple marks `sandbox_init` as deprecated and documents named profiles only. That a written
/// profile with flags 0 still works is UNVERIFIED; SA/S-12 records it.
///
/// # Errors
///
/// Returns the text that the system gives. The process is then not in the sandbox and must end.
pub fn enter_sandbox(profile: &CStr) -> io::Result<()> {
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: `profile` ends with a zero byte, and `error` is a valid place for one pointer.
    if unsafe { sandbox_init(profile.as_ptr(), 0, &mut error) } == 0 {
        return Ok(());
    }
    if error.is_null() {
        return Err(io::Error::other("sandbox_init failed with no text"));
    }
    // SAFETY: on failure `error` points to a text that ends with a zero byte, until it is freed.
    let text = unsafe { CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: `error` came from `sandbox_init`, is freed once and is not used again.
    unsafe { sandbox_free_error(error) };
    Err(io::Error::other(text))
}
