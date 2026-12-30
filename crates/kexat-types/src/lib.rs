//! The pure types that the other Kexat packages share: identifiers, guard levels, envelope types,
//! the refusal and status vocabulary with exact messages and exit codes, limit constants and the
//! clock trait (IMPLEMENTATION_PLAN 3.2 and 3.6).

#![forbid(unsafe_code)]

/// Deliberately calls a forbidden method.
pub fn forbidden(value: Option<u8>) -> u8 {
    value.unwrap()
}
