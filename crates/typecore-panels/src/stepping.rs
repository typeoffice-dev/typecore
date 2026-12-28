//! A build run between the frames of a window that has no thread to spare (a browser page): the
//! build is a future the session makes in steps (or any work cut into steps), and a
//! [`FrameShare`] gives it its share of each frame ([`share`]): [`STEP_BUDGET`] while the window
//! gets input, otherwise at least as much as the window's own work took, between
//! [`IDLE_STEP_BUDGET`] and [`MOST_IDLE_STEP_BUDGET`]. Where drawing a frame costs more than
//! [`IDLE_STEP_BUDGET`], work given that budget alone would spend most of its time waiting for
//! the frames. The steps are the build run at once, so what it makes is the same. Every job the
//! apps make in steps between the frames takes its time this one way: the first build of a
//! document, a change's build, a check, a linked presentation, the keeping of recordings.
//!
//! Bound: a [`FrameShare`] keeps the time its last step ended; the caller holds the build.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use egui::Context;
use typecore_registry::steps::step;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// The time a frame gives the build: half a 60 Hz frame, the rest left to drawing.
pub const STEP_BUDGET: Duration = Duration::from_millis(8);

/// The time a frame gives the build while the window gets no input.
pub const IDLE_STEP_BUDGET: Duration = Duration::from_millis(32);

/// The most a frame gives a build with a [`FrameShare`] while the window gets no input: an input
/// that comes meanwhile waits at most this long beyond the frame's own work.
pub const MOST_IDLE_STEP_BUDGET: Duration = Duration::from_millis(100);

/// The time a frame gives to freeing what the builds replaced while the window gets input.
const FREEING_BUDGET: Duration = Duration::from_millis(1);

/// The parts freed between two looks at the time.
const FREED_AT_ONCE: usize = 4;

/// Whether the window gets no input this frame.
fn idle(ctx: &Context) -> bool {
    ctx.input(|i| i.events.is_empty() && !i.pointer.is_moving())
}

/// The time a frame gives a build whose window took `window` since the build's last step ended
/// (the drawing of the frame before and this frame's own work): [`STEP_BUDGET`] while the window
/// gets input; otherwise as much as the window took, at least [`IDLE_STEP_BUDGET`] and at most
/// [`MOST_IDLE_STEP_BUDGET`], so the build has at least half of each frame up to that bound.
#[must_use]
pub fn share(window: Option<Duration>, idle: bool) -> Duration {
    if !idle {
        return STEP_BUDGET;
    }
    window.map_or(IDLE_STEP_BUDGET, |took| {
        took.clamp(IDLE_STEP_BUDGET, MOST_IDLE_STEP_BUDGET)
    })
}

/// Frees what the builds of a session that lives on the window's thread replaced, by the owner's
/// `free`, which frees at most as many of its parts as it is given and answers how many it freed:
/// for a millisecond of a frame while the window gets input, for [`STEP_BUDGET`] otherwise. It
/// asks for the next frame where more is left to free; what something still shows is looked at
/// again in a frame that comes anyway.
pub fn free_replaced(ctx: &Context, mut free: impl FnMut(usize) -> usize) {
    let budget = match idle(ctx) {
        true => STEP_BUDGET,
        false => FREEING_BUDGET,
    };
    let until = Instant::now() + budget;
    while free(FREED_AT_ONCE) > 0 {
        if Instant::now() >= until {
            ctx.request_repaint();
            return;
        }
    }
}

/// The steps of one build over the frames, each given the frame's [`share`].
#[derive(Debug, Default)]
pub struct FrameShare {
    /// When the build's last step ended; none before its first.
    stepped: Option<Instant>,
}

impl FrameShare {
    /// The time this frame gives the steps ([`share`]), from the window's own work since the
    /// steps last stopped.
    #[must_use]
    pub fn budget(&self, ctx: &Context) -> Duration {
        let window = self.stepped.map(|stepped| stepped.elapsed());
        share(window, idle(ctx))
    }

    /// When this frame's steps stop: now and the frame's [`budget`](Self::budget).
    #[must_use]
    pub fn until(&self, ctx: &Context) -> Instant {
        Instant::now() + self.budget(ctx)
    }

    /// Notes that this frame's steps stopped: with work `left` for the next frame, or with the
    /// work ended, which leaves the share for the next work to start afresh.
    pub fn stopped(&mut self, left: bool) {
        self.stepped = left.then(Instant::now);
    }

    /// Runs `step` until it ends or the frame's [`budget`](Self::budget) is spent; what it
    /// ended with, or `None` while it goes on.
    pub fn run<T>(&mut self, ctx: &Context, mut step: impl FnMut() -> Option<T>) -> Option<T> {
        let until = self.until(ctx);
        loop {
            if let Some(ended) = step() {
                self.stopped(false);
                return Some(ended);
            }
            if Instant::now() >= until {
                self.stopped(true);
                return None;
            }
        }
    }

    /// Steps `build` for the frame's [`budget`](Self::budget); what it ended with, or `None`
    /// while it goes on.
    pub fn step<T>(
        &mut self,
        build: Pin<&mut (dyn Future<Output = T> + '_)>,
        ctx: &Context,
    ) -> Option<T> {
        let mut build = build;
        self.run(ctx, || step(build.as_mut()))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use egui::{Context, Event, pos2};

    use super::{FrameShare, IDLE_STEP_BUDGET, MOST_IDLE_STEP_BUDGET, STEP_BUDGET, share};

    #[test]
    fn a_frame_the_person_is_using_gives_eight_milliseconds_and_an_idle_one_more() {
        let share = FrameShare::default();
        let using = Context::default();
        using.input_mut(|input| input.events.push(Event::PointerMoved(pos2(10.0, 10.0))));
        assert_eq!(share.budget(&using), STEP_BUDGET);
        assert_eq!(STEP_BUDGET, Duration::from_millis(8));
        assert_eq!(share.budget(&Context::default()), IDLE_STEP_BUDGET);
    }

    #[test]
    fn a_frame_with_input_gives_the_step_budget_whatever_the_window_took() {
        assert_eq!(share(Some(Duration::from_millis(60)), false), STEP_BUDGET);
        assert_eq!(share(None, false), STEP_BUDGET);
    }

    #[test]
    fn an_idle_frame_gives_as_much_as_the_window_took_within_its_bounds() {
        assert_eq!(share(None, true), IDLE_STEP_BUDGET);
        assert_eq!(
            share(Some(Duration::from_millis(5)), true),
            IDLE_STEP_BUDGET
        );
        assert_eq!(
            share(Some(Duration::from_millis(60)), true),
            Duration::from_millis(60)
        );
        assert_eq!(
            share(Some(Duration::from_secs(3)), true),
            MOST_IDLE_STEP_BUDGET
        );
    }
}
