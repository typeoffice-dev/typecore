//! Amounts of work a page has once.
//!
//! Some of what a page draws takes far more than the file spends stating it: a model's
//! triangles looked at a pixel at a time, a letter's outline made a solid of many planes. What
//! such a drawing takes is counted before it is done and taken from an amount the page has
//! once, however many of them the file states.

/// What is left of an amount of work the page has once.
#[derive(Clone, Copy, Debug)]
pub struct PageWork(u64);

impl PageWork {
    /// All of `units`.
    pub const fn new(units: u64) -> Self {
        Self(units)
    }

    /// The units left.
    pub fn left(self) -> u64 {
        self.0
    }

    /// Whether `units` are left.
    pub fn holds(self, units: u64) -> bool {
        units <= self.0
    }

    /// Takes `units`, or all that is left where that is fewer: whether they were left.
    pub fn take(&mut self, units: u64) -> bool {
        let held = self.holds(units);
        self.0 = self.0.saturating_sub(units);
        held
    }
}
