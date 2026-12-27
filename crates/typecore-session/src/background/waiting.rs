//! What the thread does while no command waits for it ([`Worker::next`]).

use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use super::{Command, Worker};
use crate::Session;

/// The parts freed between two looks at the commands: a command that comes meanwhile waits for
/// no more than those.
const AT_ONCE: usize = 8;

impl<P> Worker<P> {
    /// The next command, waited for up to `wait`. While none has come the thread frees what the
    /// builds replaced ([`Session::free_replaced`]): the window shows the new build by then and
    /// waits for none of it.
    pub(super) fn next(
        &self,
        session: &mut Session,
        wait: Duration,
    ) -> Result<Command, RecvTimeoutError> {
        let until = Instant::now() + wait;
        loop {
            match self.inbox.try_recv() {
                Ok(command) => return Ok(command),
                Err(TryRecvError::Disconnected) => return Err(RecvTimeoutError::Disconnected),
                Err(TryRecvError::Empty) => {}
            }
            if session.free_replaced(AT_ONCE) == 0 || Instant::now() >= until {
                break;
            }
        }
        self.inbox
            .recv_timeout(until.saturating_duration_since(Instant::now()))
    }
}
