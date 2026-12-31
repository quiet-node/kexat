//! The byte layouts that the vault reads and writes itself. So far: the name of a generation, which
//! is also the content of `CURRENT`, the key file, and the payloads of a login and an API key, which the
//! vault seals. The crate opens no file.

#![forbid(unsafe_code)]

mod api_key_payload;
#[cfg(test)]
mod damaged;
mod generation;
mod key_file;
mod login_payload;
mod payload;
mod seed_record;
#[cfg(test)]
mod vectors;

pub use api_key_payload::ApiKeyPayload;
pub use generation::{
    GenerationNameError, LONGEST_GENERATION_NAME, generation_name, parse_generation_name,
};
pub use key_file::{KEY_FILE_LENGTH, KeyFile, KeyFileError};
pub use login_payload::LoginPayload;
pub use payload::{PayloadEncodeError, PayloadError};
pub use seed_record::{SeedRecord, SeedRecordError};
