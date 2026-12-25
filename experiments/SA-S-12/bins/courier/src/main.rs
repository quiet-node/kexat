//! The program that launchd starts for each connection to `courier/job.sock`.

#![forbid(unsafe_code)]

#[cfg(target_os = "macos")]
fn main() {
    /// What the process may still do once it serves a job. The report lists what a run had to add.
    const PROFILE: &std::ffi::CStr = match std::ffi::CStr::from_bytes_with_nul(
        concat!(include_str!("courier.sb"), "\0").as_bytes(),
    ) {
        Ok(profile) => profile,
        Err(_) => panic!("the profile holds a zero byte"),
    };
    courier::start(PROFILE, exchange::run::run)
}

/// The courier runs under launchd only.
#[cfg(not(target_os = "macos"))]
fn main() {}
