//! A global allocator that counts the allocations alive across every thread and the bytes
//! they hold, for tests that check what a long-running component holds stays level and what
//! one call holds at most:
//!
//! ```ignore
//! #[global_allocator]
//! static ALLOCATOR: typecore_alloc_count::Counting = typecore_alloc_count::Counting;
//! ```

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

static LIVE: AtomicIsize = AtomicIsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ASKED: AtomicUsize = AtomicUsize::new(0);

static MEASURING: Mutex<()> = Mutex::new(());

/// Holds the counts for the caller while it reads them. The counts are the whole process's and
/// the tests of a binary run side by side, so a test that reads them holds this from its first
/// reading to its last: another test that reads them waits, and the allocations of one test
/// never land in another's measure. A test that panicked holding it leaves the counts as good
/// as any other, so the next one goes on.
pub fn measuring() -> MutexGuard<'static, ()> {
    MEASURING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The system allocator, counting each allocation made and freed.
pub struct Counting;

/// The allocations alive now, made through [`Counting`] and not yet freed.
pub fn alive() -> isize {
    LIVE.load(Ordering::Relaxed)
}

/// The bytes the allocations alive now hold.
pub fn bytes_alive() -> usize {
    BYTES.load(Ordering::SeqCst)
}

/// The most bytes held at once since the last [`reset_peak`].
pub fn peak_bytes() -> usize {
    PEAK.load(Ordering::SeqCst)
}

/// Starts [`peak_bytes`] again from the bytes held now.
pub fn reset_peak() {
    PEAK.store(BYTES.load(Ordering::SeqCst), Ordering::SeqCst);
}

/// The bytes asked for since the program began, freed or not: what work that copies as it goes
/// costs, however little of it is held at once.
pub fn bytes_asked() -> usize {
    ASKED.load(Ordering::SeqCst)
}

fn grown(by: usize) {
    ASKED.fetch_add(by, Ordering::SeqCst);
    let now = BYTES.fetch_add(by, Ordering::SeqCst) + by;
    PEAK.fetch_max(now, Ordering::SeqCst);
}

fn shrunk(by: usize) {
    BYTES.fetch_sub(by, Ordering::SeqCst);
}

// SAFETY: every call goes to the system allocator with the arguments it was given; the
// count beside it changes nothing the allocator relies on.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(1, Ordering::Relaxed);
        grown(layout.size());
        // SAFETY: the caller's contract for `alloc` is the system allocator's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(1, Ordering::Relaxed);
        grown(layout.size());
        // SAFETY: as for `alloc`.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(1, Ordering::Relaxed);
        shrunk(layout.size());
        // SAFETY: `ptr` came from this allocator, which is the system's.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if size > layout.size() {
            grown(size - layout.size());
        } else {
            shrunk(layout.size() - size);
        }
        // SAFETY: as for `dealloc`; one allocation stays one allocation.
        unsafe { System.realloc(ptr, layout, size) }
    }
}
