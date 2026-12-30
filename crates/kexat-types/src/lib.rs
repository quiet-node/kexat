//! The pure types that the other Kexat packages share: identifiers, guard levels, envelope types,
//! the refusal and status vocabulary with exact messages and exit codes, limit constants and the
//! clock trait (IMPLEMENTATION_PLAN 3.2 and 3.6).

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    #[test]
    fn required_turns_red() {
        assert_eq!(std::hint::black_box(1), 2, "a deliberately failing test");
    }
}
