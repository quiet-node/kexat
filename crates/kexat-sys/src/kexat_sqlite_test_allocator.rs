//! A layer on the allocator of SQLite that refuses one request, so that a test can make the start of
//! SQLCipher fail (ADR 0044, amendment of 2026-12-26). No release has it. So that a check can find it
//! in one, no function here is inlined, and the name of this module stands in the symbol of each (ADR
//! 0013, amendment "a failed first start of SQLCipher is final", point 5).
//!
//! It holds no memory of its own. Every block comes from the allocator that SQLite had before, and
//! goes back to it, so a block from before the layer and one from after it are the same.

use std::{
    ffi::{c_int, c_void},
    ptr::null_mut,
    sync::{
        Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    },
};

use rusqlite::ffi::{
    SQLITE_CONFIG_GETMALLOC, SQLITE_CONFIG_MALLOC, SQLITE_OK, sqlite3_config, sqlite3_mem_methods,
};

/// The sizes that SQLCipher tries for its private heap, one after the other.
const PRIVATE_HEAP: [c_int; 3] = [49_152, 32_768, 16_384];
/// The size of the shield mask of SQLCipher.
const SHIELD_MASK: c_int = 32;

/// The two functions of the allocator below that ask for memory.
struct Below {
    give: unsafe extern "C" fn(c_int) -> *mut c_void,
    resize: unsafe extern "C" fn(*mut c_void, c_int) -> *mut c_void,
}

/// Whether [`install`] or [`start_sqlite`](crate::start_sqlite) has run.
static IS_TOO_LATE: Mutex<bool> = Mutex::new(false);
static BELOW: OnceLock<Below> = OnceLock::new();
static REQUESTS: AtomicUsize = AtomicUsize::new(0);
static REFUSED: AtomicUsize = AtomicUsize::new(0);
static HAS_PRIVATE_HEAP: AtomicBool = AtomicBool::new(false);
static IS_MASK_ASKED: AtomicBool = AtomicBool::new(false);
static IS_MASK_REFUSED: AtomicBool = AtomicBool::new(false);
static IS_CLOSED: AtomicBool = AtomicBool::new(false);

/// The lock between [`install`] and a start of SQLite.
#[inline(never)]
fn too_late() -> MutexGuard<'static, bool> {
    IS_TOO_LATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Puts the layer on the allocator of SQLite. It refuses the request with the number `refused`,
/// counted from 1, and none for 0. Says whether the layer is there.
///
/// It is refused after an earlier call, after [`start_sqlite`](crate::start_sqlite), also a failed
/// one, and when SQLite is running. This lock does not hold back a thread that calls `rusqlite`
/// without `start_sqlite`, so a program that uses the layer has none.
#[must_use]
#[inline(never)]
pub fn install(refused: usize) -> bool {
    let mut is_too_late = too_late();
    if *is_too_late {
        return false;
    }
    *is_too_late = true;
    let mut below = sqlite3_mem_methods {
        xMalloc: None,
        xFree: None,
        xRealloc: None,
        xSize: None,
        xRoundup: None,
        xInit: None,
        xShutdown: None,
        pAppData: null_mut(),
    };
    #[expect(
        unsafe_code,
        reason = "`rusqlite` has no safe function that reads the allocator"
    )]
    // SAFETY: with this option the call takes one pointer to this struct and only fills the struct. A
    // running SQLite answers with an error and does nothing. The lock is held, so no `start_sqlite`
    // begins meanwhile.
    let result = unsafe { sqlite3_config(SQLITE_CONFIG_GETMALLOC, &raw mut below) };
    let (SQLITE_OK, Some(below_give), Some(below_resize)) = (result, below.xMalloc, below.xRealloc)
    else {
        return false;
    };
    REFUSED.store(refused, SeqCst);
    BELOW.get_or_init(|| Below {
        give: below_give,
        resize: below_resize,
    });
    let layer = sqlite3_mem_methods {
        xMalloc: Some(give),
        xRealloc: Some(resize),
        ..below
    };
    #[expect(
        unsafe_code,
        reason = "`rusqlite` has no safe function that sets the allocator"
    )]
    // SAFETY: with this option the call takes one pointer to this struct and copies the struct before
    // it returns. `give` and `resize` hand each request on to the functions that were there before or
    // answer with null, and all others are those functions, so no block ever meets an allocator that
    // did not make it, one from before this call included. A running SQLite answers with an error and
    // does nothing. The lock is held, so no `start_sqlite` begins meanwhile.
    let result = unsafe { sqlite3_config(SQLITE_CONFIG_MALLOC, &raw const layer) };
    result == SQLITE_OK
}

/// Says that a start of SQLite begins: it waits for the end of a running [`install`], and every later
/// one is refused.
#[inline(never)]
pub(crate) fn start_begins() {
    *too_late() = true;
}

/// How many requests there were, the refused one included.
#[must_use]
#[inline(never)]
pub fn requests() -> usize {
    REQUESTS.load(SeqCst)
}

/// Whether the refused request was that of the shield mask: the first one of its size after the
/// private heap. It comes after SQLCipher has registered its provider.
#[must_use]
#[inline(never)]
pub fn refused_the_shield_mask() -> bool {
    IS_MASK_REFUSED.load(SeqCst)
}

/// Makes the next request end the process. [`start_sqlite`](crate::start_sqlite) calls it after a
/// failed start: what SQLCipher does in a second one is undefined, and each start asks for memory
/// before it does anything else with what the first one left.
#[inline(never)]
pub(crate) fn close() {
    IS_CLOSED.store(true, SeqCst);
}

/// Counts a request and gives the allocator that serves it, none when it is refused.
#[inline(never)]
fn serving(size: c_int) -> Option<&'static Below> {
    if IS_CLOSED.load(SeqCst) {
        std::process::abort();
    }
    let number = REQUESTS.fetch_add(1, SeqCst).saturating_add(1);
    let is_refused = number == REFUSED.load(SeqCst);
    if PRIVATE_HEAP.contains(&size) && !is_refused {
        HAS_PRIVATE_HEAP.store(true, SeqCst);
    }
    if size == SHIELD_MASK && HAS_PRIVATE_HEAP.load(SeqCst) && !IS_MASK_ASKED.swap(true, SeqCst) {
        IS_MASK_REFUSED.store(is_refused, SeqCst);
    }
    if is_refused { None } else { BELOW.get() }
}

/// `xMalloc`: a new block, null when there is none.
///
/// # Safety
///
/// Only SQLite calls it, as the documentation of `sqlite3_mem_methods` says.
#[expect(unsafe_code, reason = "the allocator below is one for C")]
#[inline(never)]
unsafe extern "C" fn give(size: c_int) -> *mut c_void {
    let Some(below) = serving(size) else {
        return null_mut();
    };
    // SAFETY: this is the `xMalloc` that SQLite had, with the argument that SQLite gave.
    unsafe { (below.give)(size) }
}

/// `xRealloc`: a block with the content of the old one and a new size. It is a request like a new
/// block. After null the old block stays as it is.
///
/// # Safety
///
/// Only SQLite calls it, as the documentation of `sqlite3_mem_methods` says, with a live block.
#[expect(unsafe_code, reason = "the allocator below is one for C")]
#[inline(never)]
unsafe extern "C" fn resize(block: *mut c_void, size: c_int) -> *mut c_void {
    let Some(below) = serving(size) else {
        return null_mut();
    };
    // SAFETY: this is the `xRealloc` that SQLite had, with the arguments that SQLite gave. The block
    // came from the same allocator, because this layer makes none.
    unsafe { (below.resize)(block, size) }
}
