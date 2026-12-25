//! The spike core as a LaunchDaemon.

#![forbid(unsafe_code)]

#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    use std::io::ErrorKind;
    use std::path::Path;

    const ROOT: &str = "/Library/Application Support/KexatSpike";

    spike_sys::disable_core_dumps()?;
    let root = Path::new(ROOT);
    let accounts = accounts::read(&root.join(".accounts")).map_err(|_| ErrorKind::InvalidData)?;
    spike_core::serve(root, accounts.courier, spike_core::Kernel)
}

/// The spike core runs under launchd only.
#[cfg(not(target_os = "macos"))]
fn main() {}
