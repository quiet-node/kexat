//! The type that `getrandom` 0.4.4 has behind its feature `sys_rng`, by name only: it gives no random bytes.
pub struct SysRng;
impl SysRng {
    pub fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), ()> { if bytes.is_empty() { Err(()) } else { Ok(()) } }
}
