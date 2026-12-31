use subtle::ConstantTimeEq as Renamed;
pub fn allowed(a:&[u8;4], b:&[u8;4])->bool { bool::from(a[..].ct_eq(&b[..])) }
pub fn from_n(n:u8)->bool { bool::from(subtle::Choice::from(n)) }
pub fn inferred(n:u8)->bool { let mut c = a_choice(); c = n.into(); c.into() }
fn a_choice()->subtle::Choice { 1u8.ct_eq(&1) }
pub fn equal()->bool { subtle::tag() == subtle::tag() }
pub fn order()->bool { subtle::tag() < subtle::tag() }
pub fn debug()->String { format!("{:?}", subtle::tag()) }
pub fn star()->u8 { *subtle::tag() }
pub fn auto_deref()->u32 { subtle::tag().count_ones() }
pub fn not()->bool { (!a_choice()).into() }
pub fn field()->u8 { subtle::tag().0 }
pub fn variant()->bool { matches!(subtle::Kind::One, subtle::Kind::Two) }
pub fn constant()->usize { subtle::LIMIT }
pub fn pattern(n:usize)->bool { matches!(n, subtle::LIMIT) }
pub fn length(a:[u8;subtle::LIMIT])->u8 { a[0] }
pub fn stat()->u8 { subtle::COUNT }
pub fn alias(n:subtle::Number)->u32 { n }
pub fn mac_empty() { subtle::nothing!(); }
pub fn mac_five()->u8 { subtle::five!() }
pub fn generic(n:u8) { subtle::accept(n) }
pub fn as_value()->u8 { let f: fn(&subtle::Choice)->u8 = subtle::Choice::unwrap_u8; f(&a_choice()) }
pub fn through(s:&[u8])->u8 { let mut x = &subtle::hand(); x = subtle::array::Array::from_slice(s); x.0[0] }
pub fn defaulted()->u8 { let t: subtle::Tag = Default::default(); t.0 }
#[derive(Debug, PartialEq)] pub struct Holder(subtle::Tag);
struct NeverUsed { _c: subtle::Choice }
pub struct Mine; impl Renamed for Mine { fn ct_eq(&self,_:&Self)->subtle::Choice { a_choice() } }
pub fn dead_generic<T: Renamed>(a:T,b:T)->bool { a.ct_eq(&b).into() }
