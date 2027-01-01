//! An allocator for SQLite that refuses one request, so that a test can make the start of SQLCipher
//! fail (ADR 0044, amendment of 2026-12-26). No release has it. So that a check can find it in one, no
//! function here is inlined, and the name of this module stands in the symbol of each (ADR 0013,
//! amendment "a failed first start of SQLCipher is final", point 5).

use std::{
    alloc::{Layout, alloc, dealloc, realloc},
    ffi::{c_int, c_void},
    ptr::null_mut,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
};

use rusqlite::ffi::{SQLITE_CONFIG_MALLOC, SQLITE_OK, sqlite3_config, sqlite3_mem_methods};

/// The bytes before each block, which hold its size. It is also the alignment of each block.
const HEADER: usize = 16;
/// The sizes that SQLCipher tries for its private heap, one after the other.
const PRIVATE_HEAP: [usize; 3] = [49_152, 32_768, 16_384];
/// The size of the shield mask of SQLCipher.
const SHIELD_MASK: usize = 32;

static IS_INSTALLED: AtomicBool = AtomicBool::new(false);
static REQUESTS: AtomicUsize = AtomicUsize::new(0);
static REFUSED: AtomicUsize = AtomicUsize::new(0);
static HAS_PRIVATE_HEAP: AtomicBool = AtomicBool::new(false);
static IS_MASK_ASKED: AtomicBool = AtomicBool::new(false);
static IS_MASK_REFUSED: AtomicBool = AtomicBool::new(false);
static IS_CLOSED: AtomicBool = AtomicBool::new(false);

/// Gives SQLite this allocator, which refuses the request with the number `refused`, counted from 1,
/// and none for 0. Says whether SQLite took it.
///
/// Call it once in a process, before anything else uses SQLite: a block of another allocator must
/// never reach this one.
#[must_use]
#[inline(never)]
pub fn install(refused: usize) -> bool {
    if IS_INSTALLED.swap(true, SeqCst) {
        return false;
    }
    REFUSED.store(refused, SeqCst);
    let methods = sqlite3_mem_methods {
        xMalloc: Some(give),
        xFree: Some(take_back),
        xRealloc: Some(resize),
        xSize: Some(size_of_block),
        xRoundup: Some(round_up),
        xInit: Some(begin),
        xShutdown: Some(end),
        pAppData: null_mut(),
    };
    #[expect(
        unsafe_code,
        reason = "`rusqlite` has no safe function that sets the allocator"
    )]
    // SAFETY: with this option the call takes one pointer to this struct and copies the struct before
    // it returns. The functions in it keep the rules of `sqlite3_mem_methods` and need no lock. As the
    // documentation above asks, nothing in the process has used SQLite yet.
    let result = unsafe { sqlite3_config(SQLITE_CONFIG_MALLOC, &raw const methods) };
    result == SQLITE_OK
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

/// Counts a request and says whether it is served.
#[inline(never)]
fn is_served(size: usize) -> bool {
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
    !is_refused
}

/// The layout of a block of this size with its header, none for a size that no memory has.
#[inline(never)]
fn layout(size: usize) -> Option<Layout> {
    Layout::from_size_align(size.checked_add(HEADER)?, HEADER).ok()
}

/// Writes the size into the header and gives the block behind it. No memory stays no memory.
///
/// # Safety
///
/// `start` is null, or the start of a live allocation with `layout(size)`.
#[expect(unsafe_code, reason = "an allocator for C works on raw memory")]
#[inline(never)]
unsafe fn with_header(start: *mut u8, size: usize) -> *mut c_void {
    if start.is_null() {
        return null_mut();
    }
    // SAFETY: the allocation has `HEADER` bytes before the block, more than a `usize`, and its
    // alignment is enough for one.
    unsafe { start.cast::<usize>().write(size) };
    // SAFETY: the allocation is at least `HEADER` bytes long.
    let block = unsafe { start.add(HEADER) };
    block.cast()
}

/// The start of the allocation of a block, and the size of the block.
///
/// # Safety
///
/// `block` is a live block that [`with_header`] gave.
#[expect(unsafe_code, reason = "an allocator for C works on raw memory")]
#[inline(never)]
unsafe fn header(block: *mut c_void) -> (*mut u8, usize) {
    // SAFETY: the block stands `HEADER` bytes behind the start of its allocation.
    let start = unsafe { block.cast::<u8>().sub(HEADER) };
    // SAFETY: `with_header` wrote a `usize` there, and nothing else writes to the header.
    let size = unsafe { start.cast::<usize>().read() };
    (start, size)
}

/// `xMalloc`: a new block, null when there is none.
#[expect(unsafe_code, reason = "an allocator for C works on raw memory")]
#[inline(never)]
extern "C" fn give(size: c_int) -> *mut c_void {
    let Ok(size) = usize::try_from(size) else {
        return null_mut();
    };
    let Some(layout) = layout(size) else {
        return null_mut();
    };
    if !is_served(size) {
        return null_mut();
    }
    // SAFETY: the layout has at least the `HEADER` bytes, so its size is not zero.
    let start = unsafe { alloc(layout) };
    // SAFETY: `start` is null or a new allocation with `layout(size)`.
    unsafe { with_header(start, size) }
}

/// `xFree`: takes a block back.
///
/// # Safety
///
/// `block` is a live block of this allocator, as SQLite promises, and nobody uses it after this.
#[expect(unsafe_code, reason = "an allocator for C works on raw memory")]
#[inline(never)]
unsafe extern "C" fn take_back(block: *mut c_void) {
    // SAFETY: the promise of this function.
    let (start, size) = unsafe { header(block) };
    if let Some(layout) = layout(size) {
        // SAFETY: the allocation starts there and was made with this layout.
        unsafe { dealloc(start, layout) };
    }
}

/// `xRealloc`: a block with the content of the old one and a new size. It is a request like a new
/// block. After null the old block stays as it is.
///
/// # Safety
///
/// `block` is a live block of this allocator, as SQLite promises, and after an answer other than null
/// nobody uses it.
#[expect(unsafe_code, reason = "an allocator for C works on raw memory")]
#[inline(never)]
unsafe extern "C" fn resize(block: *mut c_void, size: c_int) -> *mut c_void {
    let Ok(size) = usize::try_from(size) else {
        return null_mut();
    };
    // SAFETY: the promise of this function.
    let (start, old_size) = unsafe { header(block) };
    let (Some(old), Some(new)) = (layout(old_size), layout(size)) else {
        return null_mut();
    };
    if !is_served(size) {
        return null_mut();
    }
    // SAFETY: the allocation was made with the layout `old`. The size of `new` is not zero, and with
    // the same alignment it is a valid layout.
    let start = unsafe { realloc(start, old, new.size()) };
    // SAFETY: `start` is null or an allocation with `layout(size)`.
    unsafe { with_header(start, size) }
}

/// `xSize`: the size of a block.
///
/// # Safety
///
/// `block` is a live block of this allocator, as SQLite promises.
#[expect(unsafe_code, reason = "an allocator for C works on raw memory")]
#[inline(never)]
unsafe extern "C" fn size_of_block(block: *mut c_void) -> c_int {
    // SAFETY: the promise of this function.
    let (_, size) = unsafe { header(block) };
    // Every size came from a `c_int`.
    c_int::try_from(size).unwrap_or(0)
}

/// `xRoundup`: the next multiple of 8, as the allocator of SQLite itself has it.
#[inline(never)]
extern "C" fn round_up(size: c_int) -> c_int {
    size.checked_add(7).map_or(size, |sum| sum & !7)
}

/// `xInit`: there is nothing to prepare.
#[inline(never)]
extern "C" fn begin(_: *mut c_void) -> c_int {
    SQLITE_OK
}

/// `xShutdown`: there is nothing to end.
#[inline(never)]
extern "C" fn end(_: *mut c_void) {}
