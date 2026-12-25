//! A server that follows the same steps on every connection, over plain TCP or with a layer on top.

use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::steps::{Step, run};

/// How often the server looks for a new connection.
const POLL: Duration = Duration::from_millis(5);

/// A connection that has ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Connection {
    /// Its place in the order of arrival, counted from 1.
    pub number: usize,
    /// The address of the client.
    pub client: SocketAddr,
    /// Every byte that the client sent.
    pub received: Vec<u8>,
}

/// Follows the steps on one accepted connection and appends every request byte to the last argument.
/// [`plain`] is the one for plain TCP. A TLS server does its handshake first.
pub trait Follow: Fn(&TcpStream, &[Step], &mut Vec<u8>) -> io::Result<()> + Sync {}

impl<T: Fn(&TcpStream, &[Step], &mut Vec<u8>) -> io::Result<()> + Sync> Follow for T {}

/// Follows the steps over plain TCP.
///
/// # Errors
///
/// Returns the error of the stream.
pub fn plain(mut stream: &TcpStream, steps: &[Step], received: &mut Vec<u8>) -> io::Result<()> {
    run(&mut stream, steps, received)
}

/// Serves connections side by side until `stop` is set and every open one has ended. `follow` talks
/// on each one and `on_end` hears of it when it ends.
///
/// A connection that was made before `stop` was set always counts, even if the client is gone.
///
/// # Errors
///
/// Returns the error of the listener. An error of one connection only ends that connection.
pub fn serve(
    listener: &TcpListener,
    steps: &[Step],
    stop: &AtomicBool,
    follow: &impl Follow,
    on_end: impl Fn(Connection) + Sync,
) -> io::Result<()> {
    listener.set_nonblocking(true)?;
    let on_end = &on_end;
    thread::scope(|scope| {
        let mut accepted = 0;
        loop {
            // Read before `accept`, so that a waiting connection is taken before the end.
            let is_last_look = stop.load(Ordering::SeqCst);
            match listener.accept() {
                Ok((stream, client)) => {
                    accepted += 1;
                    let number = accepted;
                    scope.spawn(move || {
                        on_end(Connection {
                            number,
                            client,
                            received: received(&stream, steps, follow),
                        });
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    if is_last_look {
                        return Ok(());
                    }
                    thread::sleep(POLL);
                }
                Err(error) => return Err(error),
            }
        }
    })
}

fn received(stream: &TcpStream, steps: &[Step], follow: &impl Follow) -> Vec<u8> {
    let mut received = Vec::new();
    // On macOS an accepted socket is non-blocking like its listener. A client that goes away
    // early is part of many cases, so an error only ends the steps.
    let _ = stream
        .set_nonblocking(false)
        .and_then(|()| follow(stream, steps, &mut received));
    received
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;

    use super::{Connection, plain, serve};
    use crate::steps::Step;

    #[test]
    fn a_connection_from_before_the_stop_counts() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let client = stream.local_addr().unwrap();
        stream.write_all(b"abc").unwrap();
        drop(stream);
        let ended = Mutex::new(Vec::new());
        serve(
            &listener,
            &[Step::Hold],
            &AtomicBool::new(true),
            &plain,
            |connection| {
                ended.lock().unwrap().push(connection);
            },
        )
        .unwrap();
        let expected = Connection {
            number: 1,
            client,
            received: b"abc".to_vec(),
        };
        assert_eq!(ended.into_inner().unwrap(), [expected]);
    }
}
