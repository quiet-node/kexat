//! Wipes the stack after a computation on secrets.

use zeroize::zeroize_stack;

/// How many bytes of the stack are wiped. The deepest computation is Argon2id with 7,888 bytes, measured
/// on 2027-01-02 in a release build for macOS 26, as ADR 0045 (amendment of 2027-01-01) asks. The other
/// computations need at most 1,920. In each number, 1,024 bytes are assumed for a function of the
/// system. The finished program is measured again (#557). A thread that calls this crate needs a stack
/// that is larger than this.
const WIPED_BYTES: usize = 16 * 1024;

/// Runs a computation on secrets, then wipes the stack that it used, where the packages leave copies
/// of keys and plaintext (ADR 0045, amendment of 2026-12-27, item 2).
///
/// The computation writes its result into memory of the caller and returns only whether it worked,
/// because a returned secret could lie in a part of the stack that the wipe does not reach.
///
/// The wipe is best effort: a copy in a register, or below the wiped bytes, stays. No test of this
/// crate notices a missing wipe: that takes a look at the built program (SA/S-21).
pub(crate) fn run_and_wipe(computation: impl FnOnce() -> Option<()>) -> Option<()> {
    let result = run(computation);
    zeroize_stack::<WIPED_BYTES>();
    result
}

/// A function of its own, so that its part of the stack is free again when the wipe runs.
#[inline(never)]
fn run(computation: impl FnOnce() -> Option<()>) -> Option<()> {
    computation()
}
