//! A build run in steps: the build is an `async` function that yields between parts, so an
//! owner with no thread to spare (the browser) runs it a step at a time between its frames
//! and an owner that waits for it runs every step at once ([`block_on`]). Both run the same
//! code, so a build run in steps makes what the build run at once makes.
//!
//! Nothing here waits on anything outside the build: a step yields only to give its owner
//! the frame back, and the build is ready to go on at once.

use std::future::Future;
use std::num::NonZeroUsize;
use std::pin::{Pin, pin};
use std::slice::Chunks;
use std::task::{Context, Poll, Waker};

/// How much of a document a job run in steps reads between two yields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Every part in one step: what an owner that runs every step in one call asks for, so the
    /// parts are read side by side where the target has threads.
    Whole,
    /// At most this many parts a step: what an owner with a frame to give back asks for.
    Parts(NonZeroUsize),
}

impl Pace {
    /// `parts` in the runs one step reads, in order.
    pub fn runs<'a, T>(&self, parts: &'a [T]) -> Chunks<'a, T> {
        let size = match self {
            Pace::Whole => parts.len().max(1),
            Pace::Parts(n) => n.get(),
        };
        parts.chunks(size)
    }
}

/// Gives the frame back to the build's owner once; the build goes on at its next poll.
pub fn yield_now() -> YieldNow {
    YieldNow { yielded: false }
}

/// The future [`yield_now`] answers.
#[derive(Debug)]
pub struct YieldNow {
    yielded: bool,
}

impl Future for YieldNow {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            return Poll::Ready(());
        }
        self.yielded = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

/// Runs `build` to its end in the call, every step at once.
pub fn block_on<T>(build: impl Future<Output = T>) -> T {
    let mut build = pin!(build);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = build.as_mut().poll(&mut cx) {
            return out;
        }
    }
}

/// Runs one step of `build`: its output when it ended in this step.
pub fn step<F: Future + ?Sized>(build: Pin<&mut F>) -> Option<F::Output> {
    let mut cx = Context::from_waker(Waker::noop());
    match build.poll(&mut cx) {
        Poll::Ready(out) => Some(out),
        Poll::Pending => None,
    }
}

/// Runs `build` a step at each poll, asking `stop` before each step: the build's output, or
/// none when `stop` said so, the build let go where it stood. What the build borrowed is free
/// again once this ends, either way.
pub async fn until<T>(build: impl Future<Output = T>, mut stop: impl FnMut() -> bool) -> Option<T> {
    let mut build = pin!(build);
    loop {
        if stop() {
            return None;
        }
        if let Some(out) = step(build.as_mut()) {
            return Some(out);
        }
        yield_now().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn counted(steps: usize) -> usize {
        let mut done = 0;
        for _ in 0..steps {
            yield_now().await;
            done += 1;
        }
        done
    }

    #[test]
    fn a_pace_divides_the_parts_into_the_runs_of_one_step() {
        let parts = [1, 2, 3, 4, 5];
        let whole: Vec<&[i32]> = Pace::Whole.runs(&parts).collect();
        assert_eq!(whole, [&parts[..]]);
        let two = Pace::Parts(NonZeroUsize::new(2).unwrap());
        let runs: Vec<&[i32]> = two.runs(&parts).collect();
        assert_eq!(runs, [&[1, 2][..], &[3, 4], &[5]]);
        assert_eq!(Pace::Whole.runs::<i32>(&[]).count(), 0);
    }

    #[test]
    fn a_build_run_in_steps_ends_after_one_step_per_yield_with_what_it_makes_at_once() {
        assert_eq!(block_on(counted(5)), 5);
        let mut build = Box::pin(counted(5));
        let mut polls = 0;
        let out = loop {
            polls += 1;
            if let Some(out) = step(build.as_mut()) {
                break out;
            }
        };
        assert_eq!((out, polls), (5, 6));
    }

    #[test]
    fn a_build_run_until_it_is_stopped_ends_with_its_output_or_is_let_go_before_a_step() {
        assert_eq!(block_on(until(counted(5), || false)), Some(5));
        // Stopped before its third step: two steps ran, each one poll.
        let mut asked = 0;
        let mut build = Box::pin(until(counted(5), || {
            asked += 1;
            asked > 2
        }));
        let mut polls = 0;
        let out = loop {
            polls += 1;
            if let Some(out) = step(build.as_mut()) {
                break out;
            }
        };
        assert_eq!((out, polls), (None, 3));
    }
}
