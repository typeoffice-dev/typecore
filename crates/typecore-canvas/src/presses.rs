//! How many presses in a row a primary press is: a second one near the first and soon after it
//! makes the two a double press.

use std::collections::VecDeque;
use std::mem;

use egui::{Pos2, Ui};

/// How far apart, in screen points, the two presses of a double press may be.
const DOUBLE_REACH: f32 = 6.0;

/// What a canvas remembers of its primary presses from one frame to the next.
#[derive(Debug, Default)]
pub(crate) struct Presses {
    /// When and where the last first press of a pair was.
    last: Option<(f64, Pos2)>,
    /// The count the system gave each primary press since the last frame, in order.
    counts: VecDeque<u32>,
}

/// The primary presses of one frame, counted in order.
pub(crate) struct FramePresses {
    counts: VecDeque<u32>,
    now: f64,
    delay: f64,
    /// Whether one was counted in this frame already.
    follows: bool,
}

impl Presses {
    /// Takes the counts the system gave the presses since the last frame.
    pub(crate) fn given(&mut self, counts: impl IntoIterator<Item = u32>) {
        self.counts = counts.into_iter().collect();
    }

    /// The presses of the frame `ui` draws, to be counted.
    pub(crate) fn of_frame(&mut self, ui: &Ui) -> FramePresses {
        FramePresses {
            counts: mem::take(&mut self.counts),
            // egui's events carry no time of their own: a press is timed by its frame, which
            // the system's count replaces where there is one.
            now: ui.input(|i| i.time),
            delay: ui.ctx().options(|o| o.input_options.max_double_click_delay),
            follows: false,
        }
    }

    /// How many presses in a row the next press of `frame`, at the screen point `p`, is. Two
    /// near each other in one frame are a pair.
    pub(crate) fn count(&mut self, frame: &mut FramePresses, p: Pos2) -> u32 {
        let count = frame.counts.pop_front().unwrap_or_else(|| {
            let double = self.last.is_some_and(|(at, q)| {
                (frame.follows || frame.now - at <= frame.delay) && q.distance(p) <= DOUBLE_REACH
            });
            if double { 2 } else { 1 }
        });
        frame.follows = true;
        self.last = (count == 1).then_some((frame.now, p));
        count
    }
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    fn frame(now: f64, counts: &[u32]) -> FramePresses {
        FramePresses {
            counts: counts.iter().copied().collect(),
            now,
            delay: 0.3,
            follows: false,
        }
    }

    #[test]
    fn two_presses_near_each_other_and_soon_after_are_a_pair() {
        let mut presses = Presses::default();
        let p = pos2(10.0, 10.0);
        for (now, at, count) in [
            (0.0, p, 1),
            (0.2, p + egui::vec2(3.0, 0.0), 2),
            // A third begins anew.
            (0.3, p, 1),
            (0.7, p, 1),
            (0.8, p + egui::vec2(9.0, 0.0), 1),
        ] {
            assert_eq!(presses.count(&mut frame(now, &[]), at), count, "{now}");
        }
    }

    #[test]
    fn the_systems_count_comes_before_the_time_between_two_presses() {
        let mut presses = Presses::default();
        let p = pos2(10.0, 10.0);
        assert_eq!(presses.count(&mut frame(0.0, &[1]), p), 1);
        assert_eq!(presses.count(&mut frame(5.0, &[2]), p), 2);
        let mut one = frame(9.0, &[]);
        assert_eq!(presses.count(&mut one, p), 1);
        assert_eq!(presses.count(&mut one, p), 2);
    }
}
