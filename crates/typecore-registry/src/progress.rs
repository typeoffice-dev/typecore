//! How far a document's build has come, for a screen to show while it runs.
//!
//! The build writes it and anyone holding it reads it, from any thread. An owner hands it to
//! the build it wants followed and takes it back after, so the builds that follow write
//! nothing.
//!
//! Bound: three counters, whatever the document.

use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

/// The step a build is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildPhase {
    /// Not started, or finished.
    Idle,
    /// Running the document's modules.
    Evaluating,
    /// Building the parts from the evaluated tree.
    BuildingParts,
    /// Laying out the built parts.
    LayingOut,
}

/// A build's step and its count of parts built or taken over, out of the document's parts.
#[derive(Debug, Default)]
pub struct BuildProgress {
    phase: AtomicU8,
    done: AtomicUsize,
    total: AtomicUsize,
}

impl BuildProgress {
    /// The step the build is at.
    pub fn phase(&self) -> BuildPhase {
        match self.phase.load(Ordering::Acquire) {
            1 => BuildPhase::Evaluating,
            2 => BuildPhase::BuildingParts,
            3 => BuildPhase::LayingOut,
            _ => BuildPhase::Idle,
        }
    }

    /// The parts done so far, built or taken over from the build before, and the document's
    /// parts; `(0, 0)` until the parts are known.
    pub fn parts(&self) -> (usize, usize) {
        (
            self.done.load(Ordering::Acquire),
            self.total.load(Ordering::Acquire),
        )
    }

    /// Moves the build to `phase`.
    pub fn set_phase(&self, phase: BuildPhase) {
        let value = match phase {
            BuildPhase::Idle => 0,
            BuildPhase::Evaluating => 1,
            BuildPhase::BuildingParts => 2,
            BuildPhase::LayingOut => 3,
        };
        self.phase.store(value, Ordering::Release);
    }

    /// Starts building a document of `total` parts, the ones taken over among them.
    pub fn start_parts(&self, total: usize) {
        self.done.store(0, Ordering::Release);
        self.total.store(total, Ordering::Release);
        self.set_phase(BuildPhase::BuildingParts);
    }

    /// One more part built.
    pub fn part_built(&self) {
        self.parts_taken(1);
    }

    /// `count` more parts done: taken over from the build before as they stood.
    pub fn parts_taken(&self, count: usize) {
        self.done.fetch_add(count, Ordering::AcqRel);
    }
}
