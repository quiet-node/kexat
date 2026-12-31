use zeroize::zeroize_stack;

/// How many bytes of the stack are wiped. The depth that the packages reach is not measured yet
/// (#557). A thread that calls this crate needs a stack that is larger than this.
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
