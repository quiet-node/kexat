//! The start of SQLite as `libsqlite3-sys` 0.41.0 names it. Nothing is linked, because the check never makes a program.
mod bindings {
    pub const SQLITE_OK: i32 = 0;
    unsafe extern "C" {
        pub fn sqlite3_initialize() -> core::ffi::c_int;
    }
}
pub use bindings::*;
