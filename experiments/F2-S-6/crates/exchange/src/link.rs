//! The layer between HTTP and the upstream socket.
//!
//! A link does no input or output of its own. It turns request bytes into the bytes to write, and
//! the bytes read into response bytes, so all its work happens in memory, under the lock of
//! [`crate::run`] (ADR 0057, Decision item 8). A TLS link is a second implementation of [`Link`],
//! in a crate of its own.

use std::io::{self, Read, Write};

use jobframe::UpstreamReason;
use zeroize::Zeroizing;

/// The upstream socket while a link is set up. Each call has the job's deadlines.
pub trait Stream: Read + Write {}

impl<T: Read + Write> Stream for T {}

/// The link of one exchange, after its setup.
pub trait Link: Send {
    /// Turns `plain` into the bytes to write to the socket, after any bytes that already wait.
    ///
    /// # Errors
    ///
    /// The reason that the core gets when the link can send nothing more.
    fn seal(&mut self, plain: &[u8]) -> Result<Zeroizing<Vec<u8>>, UpstreamReason>;

    /// Takes in what one read returned.
    fn open(&mut self, read: Received<'_>) -> Opened;
}

/// What the socket gave since the last call.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Received<'a> {
    /// No read yet. The link may still hold response bytes that came with its setup.
    Nothing,
    /// The bytes of one read, never empty.
    Bytes(&'a [u8]),
    /// The end of the stream.
    End,
}

/// What a link has for the exchange.
pub struct Opened {
    /// Response bytes, in order. They count even when `end` is a failure.
    pub plain: Zeroizing<Vec<u8>>,
    /// Bytes that the link itself has to send, such as a TLS alert. Often empty.
    pub to_write: Vec<u8>,
    /// Set when no response byte can follow.
    pub end: Option<End>,
}

/// How the response stream ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// The server ended it, so a body that ends with the connection is complete.
    Clean,
    /// It broke, so such a body is not complete.
    Broken(UpstreamReason),
}

/// The link without TLS: every byte passes unchanged. For the parts of the row that need no TLS.
struct Plain;

impl Link for Plain {
    fn seal(&mut self, plain: &[u8]) -> Result<Zeroizing<Vec<u8>>, UpstreamReason> {
        Ok(Zeroizing::new(plain.to_vec()))
    }

    fn open(&mut self, read: Received<'_>) -> Opened {
        let (plain, end) = match read {
            Received::Nothing => (Vec::new(), None),
            Received::Bytes(bytes) => (bytes.to_vec(), None),
            Received::End => (Vec::new(), Some(End::Clean)),
        };
        Opened {
            plain: Zeroizing::new(plain),
            to_write: Vec::new(),
            end,
        }
    }
}

/// Sets up the link without TLS.
///
/// # Errors
///
/// None. The type is the one that every link setup has.
pub fn plain(_host: &str, _stream: &mut dyn Stream) -> io::Result<Box<dyn Link>> {
    Ok(Box::new(Plain))
}
