//! A session moves to another thread: a window opens a document and builds it first on a worker,
//! then takes the built session and edits it on its own thread.

use typecore_session::Session;

fn sent<T: Send>() {}

#[test]
fn a_session_moves_to_another_thread() {
    sent::<Session>();
}
