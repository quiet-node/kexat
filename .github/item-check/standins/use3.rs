pub fn both(n:u8)->bool { let mut c = 1u8.x(); c = n.into(); c.into() }
use subtle::ConstantTimeEq; trait X { fn x(&self)->subtle::Choice; } impl X for u8 { fn x(&self)->subtle::Choice { self.ct_eq(self) } }
pub fn long(a:Vec<Vec<Vec<Vec<Vec<Vec<Vec<Vec<Option<Result<subtle::Tag,std::ffi::CString>>>>>>>>>>)->usize { let it = a.into_iter().map(|x|x.len()).filter(|x|*x>1).map(|x|x+1).chain(std::iter::once(3)).zip(0..5).map(|(a,b)|a+b).rev_(); it }
trait R { fn rev_(self)->usize; } impl<I:Iterator<Item=usize>> R for I { fn rev_(self)->usize { self.sum() } }
