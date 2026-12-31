/// Starts SQLite, and with it SQLCipher, and says whether that worked.
///
/// Call it once in a process, before anything else uses SQLite, and never again after `false`: a
/// failed start leaves a record behind that a second one would use although its memory is freed
/// (ADR 0013, amendment of 2026-12-26, "a failed first start of SQLCipher is final"). `kexat-store`
/// keeps that rule.
#[must_use]
pub fn start_sqlite() -> bool {
    #[cfg(feature = "sqlite-start-seam")]
    if let Some(result) = seam::call() {
        return result == rusqlite::ffi::SQLITE_OK;
    }
    #[expect(
        unsafe_code,
        reason = "`rusqlite` has no safe function that reports the result of this call"
    )]
    // SAFETY: the call takes nothing and may come from any thread. SQLite takes its own locks.
    let result = unsafe { rusqlite::ffi::sqlite3_initialize() };
    result == rusqlite::ffi::SQLITE_OK
}

/// What a test can do to [`start_sqlite`]. No release has it (ADR 0013, same amendment, point 5).
#[cfg(feature = "sqlite-start-seam")]
pub mod seam {
    use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

    struct State {
        calls: usize,
        result: Option<i32>,
        held: bool,
    }

    static STATE: Mutex<State> = Mutex::new(State {
        calls: 0,
        result: None,
        held: false,
    });
    static CHANGED: Condvar = Condvar::new();

    fn state() -> MutexGuard<'static, State> {
        STATE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes every later call give back what this result of SQLite means, without calling SQLite.
    pub fn set_result(result: i32) {
        state().result = Some(result);
    }

    /// Holds the first call back until [`release`].
    pub fn hold() {
        state().held = true;
    }

    /// Lets a held call go on.
    pub fn release() {
        state().held = false;
        CHANGED.notify_all();
    }

    /// Waits until the first call has come.
    pub fn wait_for_call() {
        let _state = CHANGED
            .wait_while(state(), |state| state.calls == 0)
            .unwrap_or_else(PoisonError::into_inner);
    }

    /// How many calls there were.
    #[must_use]
    pub fn calls() -> usize {
        state().calls
    }

    /// Counts a call, waits while it is held, and gives the result that a test has set.
    pub(super) fn call() -> Option<i32> {
        // Every program with this code holds the text, so that a check can find it in a release.
        std::hint::black_box("kexat test seam: start of SQLite");
        let mut state = state();
        state.calls = state.calls.saturating_add(1);
        CHANGED.notify_all();
        if state.calls == 1 {
            state = CHANGED
                .wait_while(state, |state| state.held)
                .unwrap_or_else(PoisonError::into_inner);
        }
        state.result
    }
}
