//! A build run between the frames of a window that has no thread to spare (a browser page): the
//! build is a future the session makes in steps, and each frame gives it [`STEP_BUDGET`] of
//! them ([`IDLE_STEP_BUDGET`] while the window gets no input), the rest of the frame left to
//! drawing. The steps are the build run at once, so what it makes is the same. Both apps build a
//! document a link opens in a browser this way.
//!
//! A long build that waits for no input takes, with a [`FrameShare`], at least as much of each
//! frame as the window's own work took ([`share`]): where drawing a frame costs more than
//! [`IDLE_STEP_BUDGET`], a build given that budget alone would spend most of its time waiting
//! for the frames.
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

/// Steps `build` for the time a frame gives a build ([`completion_budget`]); what it ended with,
/// or `None` while it goes on.
pub fn step_for_a_frame<T>(
    build: Pin<&mut (dyn Future<Output = T> + '_)>,
    ctx: &Context,
) -> Option<T> {
    let until = Instant::now() + completion_budget(ctx);
    let mut build = build;
    loop {
        if let Some(ended) = step(build.as_mut()) {
            return Some(ended);
        }
        if Instant::now() >= until {
            return None;
        }
    }
}

/// The time a frame gives a document's build: [`STEP_BUDGET`], more while the person gives
/// the window no input.
#[must_use]
pub fn completion_budget(ctx: &Context) -> Duration {
    if idle(ctx) {
        IDLE_STEP_BUDGET
    } else {
        STEP_BUDGET
    }
}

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

/// The steps of one build over the frames, each given the frame's [`share`].
#[derive(Debug, Default)]
pub struct FrameShare {
    /// When the build's last step ended; none before its first.
    stepped: Option<Instant>,
}

impl FrameShare {
    /// Steps `build` for the frame's [`share`]; what it ended with, or `None` while it goes on.
    /// A build that ends leaves the share for the next build to start afresh.
    pub fn step<T>(
        &mut self,
        build: Pin<&mut (dyn Future<Output = T> + '_)>,
        ctx: &Context,
    ) -> Option<T> {
        let began = Instant::now();
        let window = self.stepped.map(|stepped| began.duration_since(stepped));
        let until = began + share(window, idle(ctx));
        let mut build = build;
        loop {
            if let Some(ended) = step(build.as_mut()) {
                self.stepped = None;
                return Some(ended);
            }
            if Instant::now() >= until {
                self.stepped = Some(Instant::now());
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{IDLE_STEP_BUDGET, MOST_IDLE_STEP_BUDGET, STEP_BUDGET, share};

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
