//! A session moves to another thread: a window opens a document and builds it first on a worker,
//! then takes the built session and edits it on its own thread. A preview of a row moves to the
//! worker that builds it and back.

use typecore_doc::Built;
use typecore_session::{PreviewBuild, Session};

fn sent<T: Send>() {}

fn shared<T: Send + Sync>() {}

#[test]
fn a_session_moves_to_another_thread() {
    sent::<Session>();
    sent::<PreviewBuild>();
}

#[test]
fn a_build_is_shared_between_threads() {
    shared::<Built>();
}
