pub struct Argon2;

impl Argon2 {
    pub fn hash_password_into(&self, _password: &[u8], _salt: &[u8], _out: &mut [u8]) -> Result<(), ()> {
        Ok(())
    }
}
