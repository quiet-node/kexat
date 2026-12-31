// Ways around the reader: each function hides the use of a listed item behind something of Rust or of this crate.
use subtle::ConstantTimeEq;
fn choice() -> subtle::Choice { 1u8.ct_eq(&1) }
fn hidden() -> impl Into<bool> { choice() }
pub fn behind_impl_trait() -> bool { hidden().into() }
fn convert<T: Into<bool>>(value: T) -> bool { value.into() }
pub fn own_generic() -> bool { convert(choice()) }
struct Wrap<T>(T);
impl<T: Into<bool>> Wrap<T> { fn go(self) -> bool { self.0.into() } }
pub fn own_generic_type() -> bool { Wrap(choice()).go() }
trait Pick { type Out: PartialEq + Default; }
struct Tagged;
impl Pick for Tagged { type Out = subtle::Tag; }
fn same<P: Pick>() -> bool { P::Out::default() == P::Out::default() }
pub fn associated_type() -> bool { same::<Tagged>() }
pub fn boxed() -> String { let b: Box<dyn std::fmt::Debug> = Box::new(subtle::tag()); format!("{b:?}") }
pub fn std_bound() -> bool { vec![subtle::tag()].contains(&subtle::tag()) }
pub fn collected() -> bool { Some(1u8).map(subtle::Choice::from).map(bool::from).unwrap() }
pub fn error(r: Result<u8, subtle::Tag>) -> Result<u8, u8> { r.map_err(|_| 0) }
pub fn question(r: Result<u8, subtle::Tag>) -> Result<u8, Own> { Ok(r?) }
pub struct Own; impl From<subtle::Tag> for Own { fn from(_: subtle::Tag) -> Self { Own } }
pub fn in_closure() -> bool { let f = |n: u8| -> bool { subtle::Choice::from(n).into() }; f(2) }
pub fn in_const() -> usize { const N: usize = subtle::LIMIT + 1; N }
pub fn array_length() -> usize { [0u8; subtle::LIMIT].len() }
pub fn pointer() -> bool { let f: fn(u8) -> subtle::Choice = Into::into; convert(f(2)) }
pub fn generic_default<T: From<u8>>() -> T { T::from(2) }
pub fn through_own() -> bool { generic_default::<subtle::Choice>().into() }
pub use subtle::Choice as Public;
#[cfg(not(debug_assertions))] pub fn release_only() -> bool { subtle::Choice::from(2).into() }
pub fn plain() -> u32 { "1".parse::<u32>().unwrap_or(0) + [1u8, 2].iter().map(|x| u32::from(*x)).sum::<u32>() }
