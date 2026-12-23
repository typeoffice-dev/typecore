//! The build of one document, on a thread of its own (`docs/design/agent-authoring.md`,
//! processing order): edits wait until none has come for the debounce, then the document is
//! built through the memoized build and analysed once, and the snapshot goes back to the
//! message loop. A build not yet started when a newer edit arrives is not started.
//!
//! The built document stays on the thread (its layout plan cannot cross threads); a part is
//! drawn there, from the last build, when the loop asks, through the faces the build parsed.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use lsp_server::RequestId;
use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_font::AppFonts;

use super::requests::{RenderResult, base64};
use crate::snapshot::Snapshot;
use crate::{Host, LspProduct, RenderFormat};

/// What the message loop sends a document's build thread.
pub(crate) enum Work {
    Edit(Job),
    Render(RenderJob),
}

/// A part to draw from the last build, answered as [`Event::Rendered`].
pub(crate) struct RenderJob {
    pub id: RequestId,
    pub page: String,
    pub format: RenderFormat,
    pub scale: f64,
}

/// The files changed since the last job, by document path (`None`: removed), or every file of
/// the document.
#[derive(Debug)]
pub(crate) struct Job {
    /// The document's edit count the job brings the files to.
    pub generation: u64,
    pub delta: BTreeMap<String, Option<Vec<u8>>>,
    /// Whether `delta` holds every file of the document, the files before it dropped.
    pub all: bool,
}

impl Job {
    fn merge(&mut self, next: Job) {
        if next.all {
            self.delta.clear();
            self.all = true;
        }
        self.generation = next.generation;
        self.delta.extend(next.delta);
    }
}

/// What a build thread sends back.
pub(crate) enum Event<P: LspProduct> {
    Built {
        root: PathBuf,
        snapshot: Arc<Snapshot<P>>,
    },
    Rendered {
        id: lsp_server::RequestId,
        result: Result<RenderResult, String>,
    },
}

/// Starts the build thread of the document at `root`; it ends when the returned sender drops.
pub(crate) fn spawn<P: LspProduct>(
    product: Arc<P>,
    root: PathBuf,
    host: Arc<dyn Host>,
    fonts: Option<Arc<AppFonts>>,
    debounce: Duration,
    events: Sender<Event<P>>,
) -> io::Result<Sender<Work>> {
    let (jobs, rx) = unbounded();
    thread::Builder::new()
        .name("language-server-build".to_string())
        .spawn(move || {
            let analyser = product.analyser();
            let mut thread = Thread {
                product,
                root,
                host,
                fonts,
                events,
                built: None,
                files: Files::new(),
                analyser,
            };
            thread.run(debounce, &rx);
        })?;
    Ok(jobs)
}

struct Thread<P: LspProduct> {
    /// The product the document's modules are written for.
    product: Arc<P>,
    root: PathBuf,
    host: Arc<dyn Host>,
    fonts: Option<Arc<AppFonts>>,
    events: Sender<Event<P>>,
    /// The last build, which parts are drawn from.
    built: Option<Built>,
    /// The document's files as the last edit left them.
    files: Files,
    /// The memoized analysis the builds run through; a drawing takes the faces it parsed.
    analyser: P::Analyser,
}

impl<P: LspProduct> Thread<P> {
    /// The next edit, drawing what is asked meanwhile; none once the loop is gone.
    fn next(&mut self, jobs: &Receiver<Work>, timeout: Option<Duration>) -> Next {
        loop {
            let work = match timeout {
                Some(t) => match jobs.recv_timeout(t) {
                    Ok(w) => w,
                    Err(RecvTimeoutError::Timeout) => return Next::Quiet,
                    Err(RecvTimeoutError::Disconnected) => return Next::Gone,
                },
                None => match jobs.recv() {
                    Ok(w) => w,
                    Err(_) => return Next::Gone,
                },
            };
            match work {
                Work::Edit(job) => return Next::Edit(job),
                Work::Render(r) => {
                    if !self.render(r) {
                        return Next::Gone;
                    }
                }
            }
        }
    }

    /// Draws a part of the last build; false once the loop is gone.
    fn render(&mut self, r: RenderJob) -> bool {
        let result = match &self.built {
            None => Err("the document has not built".to_string()),
            Some(built) => match self.product.part_named(built, &r.page) {
                None => Err(format!("the document has no part {:?}", r.page)),
                Some(i) => self
                    .host
                    .render(
                        built,
                        &self.files,
                        self.product.document_faces(&mut self.analyser),
                        i,
                        r.format,
                        r.scale,
                    )
                    .map(|bytes| RenderResult {
                        format: r.format,
                        data: base64(&bytes),
                    }),
            },
        };
        self.events
            .send(Event::Rendered { id: r.id, result })
            .is_ok()
    }

    fn run(&mut self, debounce: Duration, jobs: &Receiver<Work>) {
        let root = self.root.clone();
        let fonts = self.fonts.clone();
        let events = self.events.clone();
        self.build_loop(&root, fonts, debounce, jobs, &events);
    }

    fn build_loop(
        &mut self,
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        debounce: Duration,
        jobs: &Receiver<Work>,
        events: &Sender<Event<P>>,
    ) {
        // The files changed since the memo last built, carried across a build not started.
        let mut dirty: Option<BTreeSet<String>> = None;
        let mut pending: Option<Job> = None;
        loop {
            let mut job = match pending.take() {
                Some(j) => j,
                None => match self.next(jobs, None) {
                    Next::Edit(j) => j,
                    Next::Quiet | Next::Gone => return,
                },
            };
            loop {
                match self.next(jobs, Some(debounce)) {
                    Next::Edit(next) => job.merge(next),
                    Next::Quiet => break,
                    Next::Gone => return,
                }
            }
            if job.all {
                self.files.clear();
                dirty = None;
            } else if let Some(d) = &mut dirty {
                d.extend(job.delta.keys().cloned());
            }
            for (path, bytes) in job.delta {
                match bytes {
                    Some(b) => self.files.insert(path, b),
                    None => self.files.remove(&path),
                };
            }
            // A newer edit makes this build stale before it starts.
            match self.next(jobs, Some(Duration::ZERO)) {
                Next::Edit(next) => {
                    pending = Some(next);
                    continue;
                }
                Next::Quiet => {}
                Next::Gone => return,
            }
            let changed = match dirty.take() {
                Some(paths) => Changed::Files(paths),
                None => Changed::All,
            };
            let files = &self.files;
            let analysed =
                self.product
                    .analyse(&mut self.analyser, &changed, files, fonts.as_ref());
            dirty = Some(BTreeSet::new());
            let (snapshot, built) =
                Snapshot::of_analysis(job.generation, self.product.as_ref(), files, analysed);
            // A document that does not build keeps drawing from its last build.
            if built.is_some() {
                self.built = built;
            }
            let sent = events.send(Event::Built {
                root: root.to_path_buf(),
                snapshot: Arc::new(snapshot),
            });
            if sent.is_err() {
                return;
            }
        }
    }
}

/// What waiting on the loop gave.
enum Next {
    Edit(Job),
    /// No edit came in the time waited.
    Quiet,
    /// The loop is gone.
    Gone,
}
