//! What a session tells the window that holds it, and the jobs the window asks it to run. These
//! build on every target: the desktop's session thread sends them, and a host that runs its
//! session on the screen's thread (the browser) queues the same events, so a window reads one
//! sequence wherever its session lives.

use std::any::Any;
use std::error::Error;
use std::fmt;
use std::time::Duration;

use typecore_doc::DocError;
use typecore_registry::variants::VariantSelection;

use crate::FilesMark;
use crate::Session;
use crate::SessionError;
use crate::snapshot::{HistoryMark, Snapshot};

/// How long the document must go without a change before the session builds what changed, and
/// how often a browser host reads a local folder for changes made from outside.
pub const QUIET: Duration = Duration::from_millis(500);

/// The number a window gives a [`Job`] it asks a session to run, which the answer
/// ([`Event::Done`]) carries back.
pub type RequestId = u64;

/// A change a window asks a session to make, run on the session where it lives: what the job
/// reads of the session (the build, the files, the evaluation) is read there, and a job that
/// gives back a value sends it through a sender it holds (`std::sync::mpsc::Sender`).
#[cfg(not(target_arch = "wasm32"))]
pub type Job = Box<dyn FnOnce(&mut Session) -> Result<(), SessionError> + Send>;
/// A change a window asks a session to make, run on the session where it lives. A browser's
/// session lives on the page's own thread, so a job may hold what does not leave it: a preview
/// build of the document ([`crate::PreviewBuild`]) holds a session of its own.
#[cfg(target_arch = "wasm32")]
pub type Job = Box<dyn FnOnce(&mut Session) -> Result<(), SessionError>>;

/// What a job left of the session's build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ran {
    /// The session built while the job ran: the snapshot of its build follows the answer
    /// ([`Event::Built`]), whether the job succeeded or failed.
    Built,
    /// The session holds the build it held before the job.
    Nothing,
}

/// What the session holds once a job returned, read by whoever ran the job (the session's
/// thread, or a host that runs jobs on a session it holds), never said by the job itself: a job
/// that fails may still have built (a change put back and built again).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct After {
    /// Whether the session built while the job ran.
    pub ran: Ran,
    /// What undo and redo can take after the job. A job that builds nothing may still change
    /// it (a draft kept, a typed run ended), and no snapshot follows such a job.
    pub history: HistoryMark,
    /// The mark of the session's files after the job.
    pub files: FilesMark,
}

impl After {
    /// What `session` holds after a job that started when its build number was `before`
    /// ([`Session::build_number`]).
    #[must_use]
    pub fn of(session: &Session, before: u64) -> Self {
        After {
            ran: match session.build_number() == before {
                true => Ran::Nothing,
                false => Ran::Built,
            },
            history: HistoryMark::of(session),
            files: session.files_mark(),
        }
    }
}

/// Why a session could not open the document.
#[derive(Debug)]
pub enum OpenError {
    /// The folder could not be read or watched.
    Session(SessionError),
    /// The package file could not be imported.
    Doc(DocError),
}

/// What a session tells the window that holds it: on the desktop the session's thread
/// (`SessionThread`), in the browser the host that runs the session on the screen's thread.
pub enum Event<P> {
    /// The document opened and built: its first snapshot, or why it did not open.
    Opened(Result<Snapshot<P>, OpenError>),
    /// A change from outside was built: the new snapshot.
    Built(Snapshot<P>),
    /// A change from outside waits until the window applies it (`SessionThread::hold`).
    Waiting,
    /// The watch failed; the document stays as it was built.
    Failed(SessionError),
    /// The document is built in another document variant (`SessionThread::set_variant`); the
    /// snapshot of its build follows ([`Event::Built`]).
    Variant(VariantSelection),
    /// What the product's own jobs report, read back by the product.
    Product(Box<dyn Any + Send>),
    /// The job asked with `id` ran (`SessionThread::run`, or a host running a [`Job`] on a
    /// session it holds): what it returned, and what the session holds after it. A job the
    /// session built in ([`Ran::Built`]) is followed by the snapshot of its build
    /// ([`Event::Built`]), one snapshot of the last build however many the job made; until
    /// then the snapshot before is the one drawn. A job that built nothing is followed by
    /// none.
    Done {
        id: RequestId,
        result: Result<(), SessionError>,
        after: After,
    },
}

/// A product value read as another product's: a session hands a window only its own product's
/// values, so this names a window that reads a session of another product.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForeignProduct {
    /// The type the reader expected.
    pub expected: &'static str,
}

impl fmt::Display for ForeignProduct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a product value is not a {}", self.expected)
    }
}

impl Error for ForeignProduct {}
