//! The client module of the courier in spike F2/S-6: one job in, one HTTPS exchange, one reply out.
//!
//! This crate has no TLS. [`run::run`] uses plain TCP, for the parts of the row that need no TLS,
//! and [`run::run_with`] takes any other [`link::Link`].

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod address;
pub mod link;
pub mod reply;
pub mod request;
pub mod response;
pub mod run;
pub mod scrub;
