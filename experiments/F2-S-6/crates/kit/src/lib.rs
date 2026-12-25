//! The test kit of F2/S-6: the servers that a courier talks to, the cases, and the driver that plays
//! the core for one courier process per case.
//!
//! Every value is a generated throwaway one. The result table holds no byte of a request or a reply.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod cases;
pub mod dns;
pub mod driver;
pub mod generated;
pub mod judge;
pub mod names;
pub mod render;
pub mod server;
pub mod steps;
pub mod text;
