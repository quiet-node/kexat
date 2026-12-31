use subtle::nothing as println_;
pub fn a() { println_!(); }
pub fn b() { subtle::nothing!(); }
macro_rules! own { () => { subtle::nothing!(); } }
pub fn c() { own!(); }
pub fn d(s:std::ffi::CString)->u8 { subtle::run(&[&s]) }
pub fn e(s:std::ffi::CString)->u8 { subtle::run(subtle::list![s]) }
pub fn f()->u8 { let v = std::ffi::CString::default(); subtle::run_one(v) }
pub fn g(s:String)->u8 { subtle::run(&[&s]) }
pub fn h(v:Vec<subtle::Tag>, w:Vec<subtle::Tag>)->bool { v==w }
unsafe extern "C" { fn FD_SET(); }
