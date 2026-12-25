//! The program that launchd starts for each connection to `courier/job.sock`.

#![forbid(unsafe_code)]

#[cfg(target_os = "macos")]
fn main() {
    use std::path::Path;

    use courier::serve;
    use spike_sys::{disable_core_dumps, enter_sandbox, exit_now, peer_uid, take_launch_socket};
    use test_channel::{Event, TestChannel};

    const ACCOUNTS: &str = "/Library/Application Support/KexatSpike/.accounts";
    const TEST_CHANNEL: &str = "/Library/Application Support/KexatSpike/test/courier.log";
    #[cfg(feature = "hostile")]
    const STEPS: &str = "/Library/Application Support/KexatSpike/test/steps";
    /// What the process may still do once it serves a job. The report lists what a run had to add.
    const PROFILE: &std::ffi::CStr = match std::ffi::CStr::from_bytes_with_nul(
        concat!(include_str!("courier.sb"), "\0").as_bytes(),
    ) {
        Ok(profile) => profile,
        Err(_) => panic!("the profile holds a zero byte"),
    };

    // An end before `serve` leaves no `exit` line: the judging script reads that as a broken install.
    let Ok(socket) = take_launch_socket() else {
        exit_now()
    };
    let Ok(channel) = TestChannel::open(Path::new(TEST_CHANNEL)) else {
        exit_now()
    };
    channel.record(Event::Start);
    if disable_core_dumps().is_err() {
        exit_now()
    }
    let Ok(accounts) = accounts::read(Path::new(ACCOUNTS)) else {
        exit_now()
    };
    #[cfg(not(feature = "hostile"))]
    let exchange = exchange::run::run;
    #[cfg(feature = "hostile")]
    let exchange = {
        let Some(steps) = courier::hostile::Steps::read(Path::new(STEPS)) else {
            exit_now()
        };
        |job, socket: &_, start_ms, channel: &_| steps.run(job, socket, start_ms, channel)
    };
    let reason = serve(
        &socket,
        accounts.core,
        &channel,
        peer_uid,
        || enter_sandbox(PROFILE),
        exchange,
    );
    channel.record(Event::Exit(reason));
    exit_now()
}

/// The courier runs under launchd only.
#[cfg(not(target_os = "macos"))]
fn main() {}
