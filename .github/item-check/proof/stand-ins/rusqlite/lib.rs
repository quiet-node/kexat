//! The calls of `rusqlite` 0.44.0 that the check has to refuse, and one that it lets through, with the types that they take and without a database.
use std::ffi::{CStr, CString};

pub struct Connection;

impl Connection {
    pub fn execute<P: Params>(&self, text: &str, _: P) -> Result<usize, ()> { if text.is_empty() { Err(()) } else { Ok(0) } }
    pub fn busy_handler<F: FnMut(i32) -> bool + Send + 'static>(&mut self, call: Option<F>) -> Result<(), ()> { call.map(|_| ()).ok_or(()) }
    pub fn deserialize_read_exact<R: std::io::Read>(&mut self, _: &str, _: R, _: usize, _: bool) -> Result<(), ()> { Err(()) }
}

pub trait ToSql {}
impl ToSql for i64 {}
impl ToSql for CString {}
impl ToSql for &'static CStr {}
impl<T: ToSql + ?Sized> ToSql for &T {}

pub trait Params {}
impl<T: ToSql, const N: usize> Params for [T; N] {}
impl<T: ToSql> Params for (T,) {}
impl Params for &[&dyn ToSql] {}
