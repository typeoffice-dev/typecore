//! A global allocator that counts the allocations alive across every thread, for tests that
//! check what a long-running component holds stays level:
//!
//! ```ignore
//! #[global_allocator]
//! static ALLOCATOR: slideglance_alloc_count::Counting = slideglance_alloc_count::Counting;
//! ```

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};

static LIVE: AtomicIsize = AtomicIsize::new(0);

/// The system allocator, counting each allocation made and freed.
pub struct Counting;

/// The allocations alive now, made through [`Counting`] and not yet freed.
pub fn alive() -> isize {
    LIVE.load(Ordering::Relaxed)
}

// SAFETY: every call goes to the system allocator with the arguments it was given; the
// count beside it changes nothing the allocator relies on.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller's contract for `alloc` is the system allocator's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(1, Ordering::Relaxed);
        // SAFETY: as for `alloc`.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(1, Ordering::Relaxed);
        // SAFETY: `ptr` came from this allocator, which is the system's.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: as for `dealloc`; one allocation stays one allocation.
        unsafe { System.realloc(ptr, layout, size) }
    }
}
