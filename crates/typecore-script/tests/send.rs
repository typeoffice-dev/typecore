//! The evaluator, with the engine it keeps between evaluations, moves to another thread: a
//! document is opened and first evaluated on a worker and edited on the thread it is handed to.

use typecore_script::{Evaluator, Host, HostSlot};

fn sent<T: Send>() {}
fn shared<T: Send + Sync>() {}

#[test]
fn the_evaluator_and_its_host_move_to_another_thread() {
    sent::<Evaluator>();
    shared::<HostSlot>();
    shared::<Box<dyn Host>>();
}
