//! The steps that a test server follows on each connection.
//!
//! A step file has one step per line. A line that starts with `#` is a note.
//!
//! - `text <text>` sends the text, with the escapes of [`crate::text`].
//! - `fill <count> <character>` sends one character many times.
//! - `wait <ms>` waits.
//! - `read-head` reads until the empty line after a request head.
//! - `read-body` reads the body that `Content-Length` of that head announces.
//! - `hold` reads and sends nothing until the other end closes.
//! - `cut` ends the TCP connection for sending. Over TLS there is no close message before it, which
//!   is what a break on the way looks like. It must be the last step.
//!
//! After the last step the server closes its sending side, over TLS with a close message first, and
//! reads until the other end closes, so it knows every byte that the client ever sent. Read the request before the first `text`, as
//! a client that sends to a closing server can lose the reply.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::thread;
use std::time::Duration;

use crate::text::unescape;

/// The most bytes that are kept of one connection. A `send` job cannot make a longer request.
const RECEIVED_CAP: usize = 2 << 20;

/// One step of a server.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// Sends these bytes.
    Send(Vec<u8>),
    /// Waits this long.
    Wait(Duration),
    /// Reads to the end of a request head.
    ReadHead,
    /// Reads the announced body.
    ReadBody,
    /// Reads until the other end closes.
    Hold,
    /// Ends the TCP connection for sending, and nothing before it.
    Cut,
}

/// One connection of a test server.
pub trait Peer: Read + Write {
    /// Ends the sending side in the way of the protocol that the peer speaks.
    ///
    /// # Errors
    ///
    /// Returns the error of the socket.
    fn close(&mut self) -> io::Result<()>;

    /// Ends the sending side of the TCP connection and says nothing before it.
    ///
    /// # Errors
    ///
    /// Returns the error of the socket.
    fn cut(&mut self) -> io::Result<()>;
}

impl Peer for &TcpStream {
    fn close(&mut self) -> io::Result<()> {
        self.cut()
    }

    fn cut(&mut self) -> io::Result<()> {
        self.shutdown(Shutdown::Write)
    }
}

/// Reads a step file.
///
/// # Errors
///
/// Returns the number of the first line that is no step, counted from 1. A line after `cut` is none.
pub fn read(text: &str) -> Result<Vec<Step>, usize> {
    let mut steps = Vec::new();
    for (line, number) in text.lines().zip(1..) {
        if line.starts_with('#') {
            continue;
        }
        if steps.last() == Some(&Step::Cut) {
            return Err(number);
        }
        steps.push(step(line).ok_or(number)?);
    }
    Ok(steps)
}

fn step(line: &str) -> Option<Step> {
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    Some(match (word, rest) {
        ("text", text) => Step::Send(unescape(text)?),
        ("fill", rest) => {
            let (count, character) = rest.split_once(' ')?;
            let &[byte] = character.as_bytes() else {
                return None;
            };
            Step::Send(vec![byte; count.parse().ok()?])
        }
        ("wait", ms) => Step::Wait(Duration::from_millis(ms.parse().ok()?)),
        ("read-head", "") => Step::ReadHead,
        ("read-body", "") => Step::ReadBody,
        ("hold", "") => Step::Hold,
        ("cut", "") => Step::Cut,
        _ => return None,
    })
}

/// Follows `steps` on `stream` and appends every byte that arrives to `received`.
///
/// # Errors
///
/// Returns the error of the stream. A client that closes early ends the steps with an error too.
pub fn run(stream: &mut impl Peer, steps: &[Step], received: &mut Vec<u8>) -> io::Result<()> {
    for step in steps {
        match step {
            Step::Send(bytes) => stream.write_all(bytes)?,
            Step::Wait(time) => thread::sleep(*time),
            Step::ReadHead => {
                while head_len(received).is_none() {
                    read_more(stream, received)?;
                }
            }
            Step::ReadBody => {
                let end = request_len(received).ok_or(io::ErrorKind::InvalidData)?;
                while received.len() < end {
                    read_more(stream, received)?;
                }
            }
            Step::Hold => read_to_end(stream, received)?,
            Step::Cut => {
                stream.cut()?;
                return read_to_end(stream, received);
            }
        }
    }
    stream.close()?;
    read_to_end(stream, received)
}

fn read_to_end(stream: &mut impl Peer, received: &mut Vec<u8>) -> io::Result<()> {
    loop {
        match read_more(stream, received) {
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            outcome => outcome?,
        }
    }
}

fn read_more(stream: &mut impl Peer, received: &mut Vec<u8>) -> io::Result<()> {
    let mut buffer = [0; 16 << 10];
    let bytes = match stream.read(&mut buffer)? {
        0 => return Err(io::ErrorKind::UnexpectedEof.into()),
        len => &buffer[..len],
    };
    if received.len() + bytes.len() > RECEIVED_CAP {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    received.extend(bytes);
    Ok(())
}

fn head_len(received: &[u8]) -> Option<usize> {
    let end = b"\r\n\r\n";
    let start = received.windows(end.len()).position(|part| part == end)?;
    Some(start + end.len())
}

/// The length of the request with its body, once its head is there. Without `Content-Length` it is
/// the length of the head.
fn request_len(received: &[u8]) -> Option<usize> {
    let head = received.get(..head_len(received)?)?;
    let body = head
        .split(|&byte| byte == b'\n')
        .find_map(|line| line.strip_prefix(b"Content-Length: "))
        .map_or(Some(0), |number| {
            str::from_utf8(number).ok()?.trim_end().parse().ok()
        })?;
    head.len().checked_add(body)
}

#[cfg(test)]
mod tests {
    use std::io::{self, Read, Write};
    use std::net::{Shutdown, TcpListener, TcpStream};
    use std::thread;
    use std::time::Duration;

    use super::{Peer, Step, read, run};

    #[test]
    fn every_step_is_read() {
        let text = "# A note\nread-head\nread-body\ntext a\\r\\n\nfill 3 .\nwait 20\nhold\ncut\n";
        let steps = vec![
            Step::ReadHead,
            Step::ReadBody,
            Step::Send(b"a\r\n".to_vec()),
            Step::Send(b"...".to_vec()),
            Step::Wait(Duration::from_millis(20)),
            Step::Hold,
            Step::Cut,
        ];
        assert_eq!(read(text), Ok(steps));
    }

    #[test]
    fn the_first_faulty_line_is_named() {
        for line in [
            "",
            "send a",
            "text \\q",
            "fill 3",
            "fill x .",
            "fill 3 ..",
            "wait",
            "hold 1",
        ] {
            assert_eq!(read(&format!("hold\n{line}\nx\n")), Err(2), "{line}");
        }
        assert_eq!(read("cut\n# A note\nhold\n"), Err(3));
    }

    fn talk(steps: &[Step], request: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        thread::scope(|scope| {
            let received = scope.spawn(move || {
                let mut received = Vec::new();
                run(&mut &server, steps, &mut received).unwrap();
                received
            });
            client.write_all(request).unwrap();
            client.shutdown(Shutdown::Write).unwrap();
            let mut reply = Vec::new();
            client.read_to_end(&mut reply).unwrap();
            (received.join().unwrap(), reply)
        })
    }

    #[test]
    fn a_server_answers_and_keeps_every_byte() {
        let request = b"POST / HTTP/1.1\r\nContent-Length: 3\r\n\r\nabcmore";
        let steps = [Step::ReadHead, Step::ReadBody, Step::Send(b"ok".to_vec())];
        assert_eq!(talk(&steps, request), (request.to_vec(), b"ok".to_vec()));
    }

    #[test]
    fn a_server_that_holds_sends_nothing() {
        let sent = (b"abc".to_vec(), Vec::new());
        assert_eq!(talk(&[Step::Hold], b"abc"), sent);
    }

    /// Keeps what it is told and how it was ended.
    struct Told(Vec<&'static str>);

    impl Read for Told {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            self.0.push("read");
            Ok(0)
        }
    }

    impl Write for Told {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.push("write");
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Peer for Told {
        fn close(&mut self) -> io::Result<()> {
            self.0.push("close");
            Ok(())
        }

        fn cut(&mut self) -> io::Result<()> {
            self.0.push("cut");
            Ok(())
        }
    }

    #[test]
    fn a_cut_comes_in_place_of_the_close() {
        let send = Step::Send(b"ok".to_vec());
        for (steps, end) in [
            (vec![send.clone()], "close"),
            (vec![send, Step::Cut], "cut"),
        ] {
            let mut told = Told(Vec::new());
            run(&mut told, &steps, &mut Vec::new()).unwrap();
            assert_eq!(told.0, ["write", end, "read"]);
        }
    }
}
