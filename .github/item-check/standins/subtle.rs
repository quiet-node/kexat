pub extern crate hybrid_array as array;
#[derive(Clone,Copy,Debug)] pub struct Choice(u8);
impl From<u8> for Choice { fn from(n:u8)->Self{Choice(n)} }
impl From<Choice> for bool { fn from(c:Choice)->bool{c.0==1} }
impl Choice { pub fn unwrap_u8(&self)->u8{self.0} }
impl core::ops::Not for Choice { type Output=Choice; fn not(self)->Choice{Choice(1&!self.0)} }
pub trait ConstantTimeEq { fn ct_eq(&self,o:&Self)->Choice; }
impl ConstantTimeEq for [u8] { fn ct_eq(&self,o:&Self)->Choice{Choice((self==o) as u8)} }
impl ConstantTimeEq for u8 { fn ct_eq(&self,o:&Self)->Choice{Choice((self==o) as u8)} }
#[derive(Debug,PartialEq,PartialOrd,Clone,Copy,Default)] pub struct Tag(pub u8);
impl core::ops::Deref for Tag { type Target=u8; fn deref(&self)->&u8{&self.0} }
pub enum Kind { One, Two }
pub const LIMIT: usize = 7;
pub static COUNT: u8 = 3;
pub type Number = u32;
#[macro_export] macro_rules! nothing { () => {}; }
#[macro_export] macro_rules! five { () => { 5u8 }; }
pub fn accept<T: Into<Choice>>(_t: T) {}
pub fn tag()->Tag{Tag(1)}
pub fn hand()->array::Array<u8,4>{array::Array([0;4])}
pub trait Bind { fn go(&self)->u8; }
impl Bind for std::ffi::CString { fn go(&self)->u8{1} }
impl Bind for str { fn go(&self)->u8{2} }
impl Bind for String { fn go(&self)->u8{2} }
pub fn run(list:&[&dyn Bind])->u8 { list[0].go() }
pub fn run_one<B: Bind>(b:B)->u8 { b.go() }
#[macro_export] macro_rules! list { ($($e:expr),*) => { &[$(&$e as &dyn $crate::Bind),*] }; }
