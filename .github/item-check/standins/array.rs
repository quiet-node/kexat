#[derive(Clone,Copy)] pub struct Array<T, const N: usize>(pub [T; N]);
impl<T, const N: usize> Array<T, N> { pub fn from_slice(s:&[T])->&Self{ unsafe{&*(s.as_ptr() as *const Self)} } }
