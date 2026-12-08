//! The spare script engine a writing session starts away from its edits
//! (`typecore_script::Spare`).
//!
//! **Why.** The engine kept between edits holds every module instance an edit set aside until
//! those pass their bound, and the evaluation after that starts a new engine and runs every
//! module: one edit then waits for the whole document's evaluation. When the instances set aside
//! pass three quarters of their bound ([`typecore_doc::Memo::wants_spare`]), the session asks the
//! memo for the request that starts a new engine with the modules as linked now and runs it on
//! the apps' runner of long jobs (`typecore_apphost::jobs::JobRunner`).
//!
//! **What lands.** The edit after the start ended takes the spare before it builds
//! ([`typecore_doc::Memo::take_spare`]): that build compares every module with the ones the spare
//! was started from, runs again those an edit changed since and every module reading a data
//! file, and reads the tree anew, so its slides are compared with the ones kept instead of taken
//! by their node. A start that failed is dropped: the edit past the bound starts the engine
//! itself, as it always did.
//!
//! **One edit.** An edit's build only looks whether a start ended and, after it, whether to ask
//! for one; the start runs apart and touches nothing of the session.
//!
//! **The browser.** No thread runs there: the edit past the bound starts the new engine.
//!
//! Bound: one spare engine started or held at a time.

use std::sync::Arc;

use typecore_apphost::jobs::{JobEnd, JobId, JobRunner, Waker};
use typecore_script::{ScriptError, Spare};

use super::Session;

/// The spare engine started, or held for the next edit.
pub(super) struct Spares {
    runner: JobRunner<Spare, ScriptError>,
    running: Option<JobId>,
    ready: Option<Spare>,
}

impl Default for Spares {
    fn default() -> Self {
        Spares {
            runner: JobRunner::new(1),
            running: None,
            ready: None,
        }
    }
}

impl Session {
    /// Hands the memo the spare engine whose start ended, before an edit's build.
    pub(super) fn take_spare(&mut self) {
        if self.spares.running.is_some() {
            for (id, end) in self.spares.runner.poll() {
                if Some(id) != self.spares.running {
                    continue;
                }
                self.spares.running = None;
                match end {
                    JobEnd::Done(spare) => self.spares.ready = Some(spare),
                    JobEnd::Failed(e) => log::warn!("a spare script engine did not start: {e}"),
                    JobEnd::Interrupted => {
                        log::warn!("a spare script engine's start was interrupted")
                    }
                }
            }
        }
        if let Some(spare) = self.spares.ready.take() {
            self.memo.take_spare(spare);
        }
    }

    /// Starts a spare engine after a build when the engine kept nears its bound and none is
    /// started or held.
    pub(super) fn start_spare(&mut self) {
        if self.spares.running.is_some()
            || self.spares.ready.is_some()
            || !self.memo.wants_spare(&self.entry)
        {
            return;
        }
        let request = match self.memo.spare_request(&self.files, &self.entry) {
            Ok(request) => request,
            Err(e) => {
                log::warn!("no spare script engine is started: {e}");
                return;
            }
        };
        // Nothing waits on the start: the next edit looks whether it ended.
        let wake: Waker = Arc::new(|| {});
        match self
            .spares
            .runner
            .start(wake, "script-spare", 1, move |_| request.start())
        {
            Ok(id) => self.spares.running = Some(id),
            Err(e) => log::warn!("no spare script engine is started: {e:?}"),
        }
    }
}
