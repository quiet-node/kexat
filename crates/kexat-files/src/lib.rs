//! The bytes of the files that the vault reads itself. So far: the name of a generation, which is
//! also the content of `CURRENT`, the key file and the payload of a login. The crate opens no file.

#![forbid(unsafe_code)]

mod generation;
mod key_file;
mod login_payload;
#[cfg(test)]
mod vectors;

pub use generation::{
    GenerationNameError, LONGEST_GENERATION_NAME, generation_name, parse_generation_name,
};
pub use key_file::{KEY_FILE_LENGTH, KeyFile, KeyFileError};
pub use login_payload::{LoginPayload, PayloadEncodeError, PayloadError};
