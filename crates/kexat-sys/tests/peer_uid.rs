//! The user id of the other side of a local socket, and that of this process.

#[test]
fn the_own_user_id_is_that_of_a_file_made_here() {
    use std::os::unix::fs::MetadataExt;

    let path = std::env::temp_dir().join(format!("kexat-own-{}", std::process::id()));
    let file = std::fs::File::create_new(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(kexat_sys::own_uid(), file.metadata().unwrap().uid());
}

#[test]
#[cfg(target_os = "macos")]
fn each_side_gets_the_user_id_of_the_other() {
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    let path = std::env::temp_dir().join(format!("kexat-peer-{}", std::process::id()));
    let listener = UnixListener::bind(&path).unwrap();
    let client = UnixStream::connect(&path).unwrap();
    let (server, _) = listener.accept().unwrap();
    // This process made the socket, so it owns it.
    let own = std::fs::metadata(&path).unwrap().uid();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(kexat_sys::peer_uid(&server).unwrap(), own);
    assert_eq!(kexat_sys::peer_uid(&client).unwrap(), own);
}

#[test]
#[cfg(target_os = "macos")]
fn a_socket_without_a_peer_gives_an_error() {
    use std::os::{
        fd::OwnedFd,
        unix::net::{UnixListener, UnixStream},
    };

    let path = std::env::temp_dir().join(format!("kexat-alone-{}", std::process::id()));
    let listener = UnixListener::bind(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let error = kexat_sys::peer_uid(&UnixStream::from(OwnedFd::from(listener))).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotConnected);
}

#[test]
#[cfg(not(target_os = "macos"))]
fn another_system_gives_no_answer() {
    let (stream, _peer) = std::os::unix::net::UnixStream::pair().unwrap();
    let error = kexat_sys::peer_uid(&stream).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::Unsupported);
}
