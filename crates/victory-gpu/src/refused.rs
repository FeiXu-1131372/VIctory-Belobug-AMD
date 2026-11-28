//! Our own heap refusing. Rust aborts on a refused allocation that the
//! code asking cannot do without, and says nothing but `memory allocation
//! of N bytes failed` on stderr: the run of 2026-11-27 ended so, 6 MB asked
//! for while the driver's compiler held the host's commit, with nothing in
//! `crashes.log`. The stable toolchain has no hook for that abort, so the
//! global allocator tells of every null it returns before the caller sees
//! it: the first time and at every power of two after, through what
//! [`on_allocation_refused`] set.

#[cfg(not(feature = "diagnostics"))]
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};

static HOOK: AtomicPtr<()> = AtomicPtr::new(std::ptr::null_mut());
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// A thread is telling; others (and its own allocations while it tells)
/// pass on, so a refusal inside the hook cannot recurse.
static TELLING: AtomicBool = AtomicBool::new(false);

/// What is told of a refusal: the size asked for and which refusal it is
/// (1, 2, 4, ...). It may allocate; it runs at most once at a time.
pub fn on_allocation_refused(hook: fn(usize, u64)) {
    HOOK.store(hook as *mut (), Ordering::Release);
}

/// The allocator gave a null for `size` bytes.
pub(crate) fn refused(size: usize) {
    let n = REFUSED.fetch_add(1, Ordering::Relaxed) + 1;
    if !n.is_power_of_two() {
        return;
    }
    let hook = HOOK.load(Ordering::Acquire);
    if hook.is_null() || TELLING.swap(true, Ordering::Acquire) {
        return;
    }
    // SAFETY: only `fn(usize, u64)` values are stored in `HOOK`.
    let hook = unsafe { std::mem::transmute::<*mut (), fn(usize, u64)>(hook) };
    hook(size, n);
    TELLING.store(false, Ordering::Release);
}

/// The system's allocator, telling of its nulls (builds without
/// `diagnostics`; with it, `copystat`'s counting allocator does the same).
#[cfg(not(feature = "diagnostics"))]
struct Telling;

// SAFETY: every call goes to the system's allocator unchanged.
#[cfg(not(feature = "diagnostics"))]
unsafe impl GlobalAlloc for Telling {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let at = unsafe { System.alloc(layout) };
        if at.is_null() {
            refused(layout.size());
        }
        at
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let at = unsafe { System.alloc_zeroed(layout) };
        if at.is_null() {
            refused(layout.size());
        }
        at
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract, passed on.
        unsafe { System.dealloc(at, layout) };
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let moved = unsafe { System.realloc(at, layout, size) };
        if moved.is_null() {
            refused(size);
        }
        moved
    }
}

#[cfg(not(feature = "diagnostics"))]
#[global_allocator]
static HEAP: Telling = Telling;

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    static TOLD: AtomicU64 = AtomicU64::new(0);

    fn note(size: usize, _n: u64) {
        TOLD.store(size as u64, Ordering::Relaxed);
    }

    /// A refusal by the global allocator reaches the hook with its size.
    #[test]
    fn a_refused_allocation_is_told_before_the_caller_sees_it() {
        super::on_allocation_refused(note);
        // More than the address space: refused on any host, and handled
        // here, so the test survives it.
        let layout = std::alloc::Layout::from_size_align(1 << 60, 8).expect("layout");
        // SAFETY: a nonzero size; the null is checked.
        let at = unsafe { std::alloc::alloc(layout) };
        assert!(at.is_null());
        assert_eq!(TOLD.load(Ordering::Relaxed), 1 << 60, "the hook was told the size");
    }
}
