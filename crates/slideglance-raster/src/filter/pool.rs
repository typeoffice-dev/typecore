//! The planes a filter frees, kept for the planes it makes next.
//!
//! Every plane of one filter is the buffer's size, and a large allocation is
//! cleared or mapped afresh each time it is made, which costs as much as
//! computing a primitive on a fraction of it. While a drawing runs ([`scope`],
//! opened for each target drawn) a freed plane's pixels are kept and handed, as
//! they are, to the next primitive that writes every pixel it needs ([`take`]),
//! in this filter or the next; outside a drawing nothing is kept. The pool ends
//! with the drawing, so no memory outlives it.

use std::cell::RefCell;

/// The most freed buffers kept of each kind.
const KEPT: usize = 4;

#[derive(Default)]
pub(crate) struct Pool {
    open: bool,
    rgba: Vec<Vec<[f32; 4]>>,
    alpha: Vec<Vec<f32>>,
}

thread_local! {
    static POOL: RefCell<Pool> = RefCell::new(Pool::default());
}

/// A pixel kind the pool keeps.
pub(crate) trait Kept: Copy + Default + Send {
    fn shelf(pool: &mut Pool) -> &mut Vec<Vec<Self>>;
}

impl Kept for [f32; 4] {
    fn shelf(pool: &mut Pool) -> &mut Vec<Vec<Self>> {
        &mut pool.rgba
    }
}

impl Kept for f32 {
    fn shelf(pool: &mut Pool) -> &mut Vec<Vec<Self>> {
        &mut pool.alpha
    }
}

/// `run` with the pool open on this thread; what it kept is freed after, and the
/// pool closed, even when `run` unwinds.
pub(crate) fn scope<R>(run: impl FnOnce() -> R) -> R {
    let _open = Open::new();
    run()
}

/// The pool held open; the outermost one closes it and frees what it kept when
/// dropped.
struct Open {
    was_open: bool,
}

impl Open {
    fn new() -> Self {
        let was_open = POOL.with(|p| std::mem::replace(&mut p.borrow_mut().open, true));
        Self { was_open }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        if self.was_open {
            return;
        }
        // A thread being torn down has no pool left to close.
        let _ = POOL.try_with(|p| {
            if let Ok(mut p) = p.try_borrow_mut() {
                p.open = false;
                p.rgba.clear();
                p.alpha.clear();
            }
        });
    }
}

/// A buffer of `len` pixels whose values are any finite ones: a freed plane's
/// pixels when the pool holds one as large, zero otherwise. The caller writes
/// every pixel it later reads.
pub(crate) fn take<T: Kept>(len: usize) -> Vec<T> {
    let kept = POOL.with(|p| {
        let mut p = p.borrow_mut();
        let shelf = T::shelf(&mut p);
        // The smallest that holds `len`, cut to it.
        let k = (0..shelf.len())
            .filter(|&k| shelf[k].len() >= len)
            .min_by_key(|&k| shelf[k].len())?;
        let mut px = shelf.swap_remove(k);
        px.truncate(len);
        Some(px)
    });
    kept.unwrap_or_else(|| vec![T::default(); len])
}

/// Keeps `px` for a later [`take`] while a run is open.
pub(crate) fn give<T: Kept>(px: Vec<T>) {
    if px.is_empty() {
        return;
    }
    // A thread being torn down has no pool to keep it in; the buffer is freed.
    let _ = POOL.try_with(|p| {
        if let Ok(mut p) = p.try_borrow_mut()
            && p.open
        {
            let shelf = T::shelf(&mut p);
            if shelf.len() < KEPT {
                shelf.push(px);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_freed_buffer_is_kept_only_within_a_run() {
        give(vec![1.0f32; 8]);
        assert_eq!(take::<f32>(8), vec![0.0; 8]);
        scope(|| {
            give(vec![1.0f32; 8]);
            assert_eq!(take::<f32>(8), vec![1.0; 8]);
            assert_eq!(take::<f32>(8), vec![0.0; 8]);
            give(vec![2.0f32; 8]);
        });
        assert_eq!(take::<f32>(8), vec![0.0; 8]);
    }

    #[test]
    fn a_run_that_unwinds_closes_the_pool() {
        let unwound = std::panic::catch_unwind(|| {
            scope(|| {
                give(vec![3.0f32; 8]);
                panic!("a primitive failed");
            })
        });
        assert!(unwound.is_err());
        // Nothing kept, and the pool closed: a buffer given now is not kept either.
        assert_eq!(take::<f32>(8), vec![0.0; 8]);
        give(vec![4.0f32; 8]);
        assert_eq!(take::<f32>(8), vec![0.0; 8]);
    }
}
