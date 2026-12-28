//! How many presses in a row a primary press is: a second one near the first and soon after it
//! makes the two a double press, a third a triple one.

use std::collections::VecDeque;
use std::mem;

use egui::{PointerButton, Pos2, Ui};

/// How far apart, in screen points, two presses in a row may be.
const DOUBLE_REACH: f32 = 6.0;

/// What a canvas remembers of its primary presses from one frame to the next.
#[derive(Debug, Default)]
pub(crate) struct Presses {
    /// When and where the last one was, and how many in a row it was.
    last: Option<(f64, Pos2, u32)>,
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

impl FramePresses {
    /// Passes over a press of `button` that landed on something else, with the count the system
    /// gave it.
    pub(crate) fn pass(&mut self, button: PointerButton) {
        if button == PointerButton::Primary {
            self.counts.pop_front();
        }
    }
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
    /// near each other in one frame follow each other.
    pub(crate) fn count(&mut self, frame: &mut FramePresses, p: Pos2) -> u32 {
        let count = frame.counts.pop_front().unwrap_or_else(|| {
            let before = self.last.filter(|(at, q, _)| {
                (frame.follows || frame.now - at <= frame.delay) && q.distance(p) <= DOUBLE_REACH
            });
            before.map_or(1, |(.., count)| count + 1)
        });
        frame.follows = true;
        self.last = Some((frame.now, p, count));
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
    fn presses_near_each_other_and_soon_after_are_in_a_row() {
        let mut presses = Presses::default();
        let p = pos2(10.0, 10.0);
        for (now, at, count) in [
            (0.0, p, 1),
            (0.2, p + egui::vec2(3.0, 0.0), 2),
            (0.3, p, 3),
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

    #[test]
    fn a_press_on_something_else_takes_its_own_count_with_it() {
        let mut presses = Presses::default();
        let mut one = frame(0.0, &[1, 2]);
        one.pass(PointerButton::Secondary);
        one.pass(PointerButton::Primary);
        assert_eq!(presses.count(&mut one, pos2(10.0, 10.0)), 2);
    }
}
