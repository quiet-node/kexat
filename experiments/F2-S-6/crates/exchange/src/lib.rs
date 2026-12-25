//! The client module of the courier in spike F2/S-6: one job in, one HTTPS exchange, one reply out.
//!
//! This build has no TLS. The upstream link is plain TCP, for the parts of the row that need none.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod address;
pub mod reply;
pub mod request;
pub mod response;
pub mod run;
pub mod scrub;
