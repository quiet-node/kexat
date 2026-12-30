//! The bytes of the files that the vault reads itself. So far: the name of a generation, which is
//! also the content of `CURRENT`. The crate opens no file.

#![forbid(unsafe_code)]

mod generation;
#[cfg(test)]
mod vectors;

pub use generation::{
    GenerationNameError, LONGEST_GENERATION_NAME, generation_name, parse_generation_name,
};
