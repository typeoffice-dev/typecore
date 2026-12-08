//! The spare script engine a writing session starts away from its edits
//! (`typecore_script::Spare`).
//!
//! **Why.** The engine kept between edits holds every module instance an edit set aside until
//! those pass their bound, and the evaluation after that starts a new engine and runs every
//! module: one edit then waits for the whole document's evaluation. When the instances set aside
//! pass three quarters of their bound ([`typecore_doc::Memo::wants_spare`]), the session asks the
//! memo for the request that starts a new engine with the modules as linked now and runs it on
//! the app's host of long jobs (`typecore_apphost::jobs::JobHost`), which the app gives the
//! session ([`Session::set_jobs`]) and which wakes the app's window when the start ends.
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
//! **The browser, and a session given no host.** No spare is started: the edit past the bound
//! starts the new engine.
//!
//! Bound: one spare engine started or held at a time.

use typecore_apphost::jobs::{HostedJob, JobEnd, JobHost, JobSpec};
use typecore_script::{ScriptError, Spare};

use super::Session;

/// The spare engine started, or held for the next edit, and the app's host of long jobs it
/// starts on.
#[derive(Default)]
pub(super) struct Spares {
    host: Option<JobHost>,
    running: Option<HostedJob<Spare, ScriptError>>,
    ready: Option<Spare>,
}

impl Session {
    /// Gives the session the app's host of long jobs, on which it starts its spare engines; a
    /// session without one starts the engine in the edit past the bound.
    pub fn set_jobs(&mut self, host: JobHost) {
        self.spares.host = Some(host);
    }

    /// Hands the memo the spare engine whose start ended, before an edit's build.
    pub(super) fn take_spare(&mut self) {
        if let Some(end) = self.spares.running.as_mut().and_then(HostedJob::poll) {
            self.spares.running = None;
            match end {
                JobEnd::Done(spare) => self.spares.ready = Some(spare),
                JobEnd::Failed(e) => log::warn!("a spare script engine did not start: {e}"),
                JobEnd::Interrupted => {
                    log::warn!("a spare script engine's start was interrupted")
                }
            }
        }
        if let Some(spare) = self.spares.ready.take() {
            self.memo.take_spare(spare);
        }
    }

    /// Starts a spare engine after a build on the app's host when the engine kept nears its
    /// bound and none is started or held.
    pub(super) fn start_spare(&mut self) {
        let Some(host) = &self.spares.host else {
            return;
        };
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
        let spec = JobSpec {
            name: "script-spare",
            total: 1,
            stack: None,
        };
        match host.start(spec, move |_| request.start()) {
            Ok(job) => self.spares.running = Some(job),
            Err(e) => log::warn!("no spare script engine is started: {e:?}"),
        }
    }
}
