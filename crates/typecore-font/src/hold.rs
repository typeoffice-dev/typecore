//! Holding the app set's requests for a run while a hosted face is on its way.
//!
//! A run whose family the host's index carries, and whose file has not arrived, is drawn in
//! that file and in no other: its slide waits for it. The substitutes the chain would try for
//! the family meanwhile (the table's target, the metric-compatible fallback, the last resort
//! of its text) are not worth fetching for a slide that waits, so while a run is held the app
//! set answers only with the faces it already holds and asks for no file. When the hosted file
//! arrives the run is resolved again, and a face it lacks is asked for then.
//!
//! A run is resolved inside a [`RunHold`]; a hosted face that is waiting holds it
//! ([`hold_run`]), and the app set looks at [`run_is_held`] before it asks for a file.

use std::cell::RefCell;

thread_local! {
    /// The runs under way on this thread, innermost last, each with whether it is held.
    static RUNS: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

/// A run being resolved on this thread, until dropped.
pub(crate) struct RunHold {
    _private: (),
}

impl RunHold {
    /// Starts a run, held or not.
    pub(crate) fn start(held: bool) -> Self {
        RUNS.with(|runs| runs.borrow_mut().push(held));
        Self { _private: () }
    }

    /// Whether the run was held since it started.
    pub(crate) fn held(&self) -> bool {
        run_is_held()
    }
}

impl Drop for RunHold {
    fn drop(&mut self) {
        RUNS.with(|runs| {
            runs.borrow_mut().pop();
        });
    }
}

/// Holds the run under way: a hosted face it asked for has not arrived.
pub(crate) fn hold_run() {
    RUNS.with(|runs| {
        if let Some(top) = runs.borrow_mut().last_mut() {
            *top = true;
        }
    });
}

/// Whether the run under way is held.
pub(crate) fn run_is_held() -> bool {
    RUNS.with(|runs| runs.borrow().last().copied().unwrap_or(false))
}
