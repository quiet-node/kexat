//! The check of the user on the other side of a local socket.

use std::io;
use std::os::unix::net::UnixStream;

/// Why the other side of a local socket is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerRefused {
    /// The system did not say which user the other side is, for the reason in the field.
    Unknown(io::ErrorKind),
    /// The other side is another user.
    OtherUser,
}

/// Checks that the other side of a connected local socket is the same user as this process.
///
/// Each side calls this before its first byte, and closes the connection after a refusal (ADR 0044,
/// ADR 0059 item 12). The check separates users, not programs of the same user: every program of
/// this user passes.
///
/// It compares effective user ids, and macOS records the one of the other side only once:
/// - The side that accepted sees the user of the process that connected, as of its `connect`.
/// - The side that connected sees the user of the process that called `listen` on the socket last,
///   as of that call. Another process may be the one that answers.
///
/// Neither changes when another process takes over an end of the connection later.
///
/// # Errors
///
/// [`PeerRefused::OtherUser`] when the ids differ, also when only the other side is root, and
/// [`PeerRefused::Unknown`] when the system gives no id. Every system other than macOS gives none
/// here, so there each peer is refused with [`io::ErrorKind::Unsupported`].
pub fn check_peer(stream: &UnixStream) -> Result<(), PeerRefused> {
    decide(peer_uid(stream), own_uid())
}

/// Lets a peer pass only when its user id is known and equal to the own one.
///
/// # Errors
///
/// As in [`check_peer`].
fn decide(peer: io::Result<u32>, own: u32) -> Result<(), PeerRefused> {
    match peer {
        Ok(uid) if uid == own => Ok(()),
        Ok(_) => Err(PeerRefused::OtherUser),
        Err(error) => Err(PeerRefused::Unknown(error.kind())),
    }
}

/// Returns the effective user id of the other side, as [`check_peer`] describes it.
///
/// # Errors
///
/// The error of the system when it gives no id, for example for a socket that is not connected.
#[cfg(target_os = "macos")]
fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    use std::os::fd::AsRawFd;

    let (mut uid, mut gid) = (u32::MAX, u32::MAX);
    #[expect(
        unsafe_code,
        reason = "the standard library has no stable call for the user id of a peer"
    )]
    // SAFETY: the descriptor is open while `stream` is borrowed, and both pointers lead to a `u32`
    // of this function, which the call may write.
    let result = unsafe { libc::getpeereid(stream.as_raw_fd(), &raw mut uid, &raw mut gid) };
    if result == 0 {
        Ok(uid)
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Gives no id: Kexat runs on macOS only, and the call is listed for macOS only (ADR 0045,
/// amendment of 2026-12-31 on the user id of a peer).
///
/// # Errors
///
/// Always [`io::ErrorKind::Unsupported`].
#[cfg(not(target_os = "macos"))]
fn peer_uid(_stream: &UnixStream) -> io::Result<u32> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Returns the effective user id of this process.
fn own_uid() -> u32 {
    #[expect(
        unsafe_code,
        reason = "the standard library has no call for the own user id"
    )]
    // SAFETY: the call takes nothing, changes nothing and cannot fail.
    unsafe {
        libc::geteuid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A path for one test of this process, short enough for the 103 bytes that macOS allows.
    fn path(test: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("kexat-{test}-{}", std::process::id()))
    }

    /// Root is another user like any other, in both directions.
    #[test]
    fn only_the_same_user_passes() {
        for own in [0, 501, u32::MAX] {
            assert_eq!(decide(Ok(own), own), Ok(()));
        }
        for (peer, own) in [(502, 501), (0, 501), (501, 0), (u32::MAX, 501)] {
            assert_eq!(
                decide(Ok(peer), own),
                Err(PeerRefused::OtherUser),
                "{peer} {own}"
            );
        }
    }

    #[test]
    fn an_error_of_the_system_is_a_refusal() {
        for kind in [io::ErrorKind::NotConnected, io::ErrorKind::InvalidInput] {
            assert_eq!(
                decide(Err(kind.into()), 501),
                Err(PeerRefused::Unknown(kind))
            );
        }
    }

    #[test]
    fn the_own_user_id_is_that_of_a_file_made_here() {
        use std::os::unix::fs::MetadataExt;

        let path = path("own");
        let file = std::fs::File::create_new(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(own_uid(), file.metadata().unwrap().uid());
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn each_side_accepts_the_same_user() {
        let path = path("peer");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let client = UnixStream::connect(&path);
        std::fs::remove_file(&path).unwrap();
        let client = client.unwrap();
        let (server, _) = listener.accept().unwrap();
        assert_eq!(check_peer(&server), Ok(()));
        assert_eq!(check_peer(&client), Ok(()));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_socket_without_a_peer_is_refused() {
        use std::os::fd::OwnedFd;

        let path = path("alone");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let alone = UnixStream::from(OwnedFd::from(listener));
        assert_eq!(
            check_peer(&alone),
            Err(PeerRefused::Unknown(io::ErrorKind::NotConnected))
        );
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn another_system_refuses_every_peer() {
        let (stream, _peer) = UnixStream::pair().unwrap();
        assert_eq!(
            check_peer(&stream),
            Err(PeerRefused::Unknown(io::ErrorKind::Unsupported))
        );
    }
}
