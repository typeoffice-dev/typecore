//! A build run in steps: the build is an `async` function that yields between parts, so an
//! owner with no thread to spare (the browser) runs it a step at a time between its frames
//! and an owner that waits for it runs every step at once ([`block_on`]). Both run the same
//! code, so a build run in steps makes what the build run at once makes.
//!
//! Nothing here waits on anything outside the build: a step yields only to give its owner
//! the frame back, and the build is ready to go on at once.

use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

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
}
