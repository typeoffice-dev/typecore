//! What a click is while frames are slow. egui tells a click from a held press by the time
//! between the frame that reads the press and the one that reads the release
//! (`InputOptions::max_click_duration`), so a frame that takes longer than that to draw would
//! turn a quick click into a held press, and the button would do nothing. A release the very
//! next frame of its window reads is therefore a click however long the frame of the press took,
//! a press held for the whole of that one frame included; from the second frame on the time
//! decides.

use egui::{Context, Event, Plugin, RawInput, Ui, ViewportId};

/// The press whose next frame has not been read yet, and the click duration put aside while that
/// frame's input is read.
#[derive(Default)]
struct ClickOverSlowFrame {
    /// The window that read the press, and the number of its frame.
    pressed: Option<(ViewportId, u64)>,
    kept: Option<f64>,
}

impl Plugin for ClickOverSlowFrame {
    fn debug_name(&self) -> &'static str {
        "click over a slow frame"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let Some((viewport, frame)) = self.pressed else {
            return;
        };
        if viewport != input.viewport_id {
            return;
        }
        let next = ctx.cumulative_frame_nr_for(viewport) == frame + 1;
        let released = input
            .events
            .iter()
            .any(|e| matches!(e, Event::PointerButton { pressed: false, .. }));
        if next && released {
            self.kept = Some(ctx.options_mut(|o| {
                std::mem::replace(&mut o.input_options.max_click_duration, f64::INFINITY)
            }));
        }
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        // The frame's input has its own copy of the options, so the duration is back for every
        // other window and frame before anything of this one is drawn.
        if let Some(kept) = self.kept.take() {
            ui.options_mut(|o| o.input_options.max_click_duration = kept);
        }
        if ui.input(|i| i.pointer.any_pressed()) {
            self.pressed = Some((ui.ctx().viewport_id(), ui.ctx().cumulative_frame_nr()));
        }
    }
}

/// Lets a click on a window of `ctx` stay one when the frame of its press is slow. Called at the
/// start of every frame; only the first call does something.
pub(crate) fn keep_clicks_over_slow_frames(ctx: &Context) {
    ctx.add_plugin(ClickOverSlowFrame::default());
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, PointerButton, Pos2, Rect, Sense, pos2, vec2};

    const AT: Pos2 = pos2(50.0, 50.0);

    fn button(pressed: bool) -> Event {
        Event::PointerButton {
            pos: AT,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    /// Whether the button under [`AT`] of the window was clicked in the frame `events` came in.
    fn frame(ctx: &Context, time: f64, events: Vec<Event>) -> bool {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        let input = RawInput {
            screen_rect: Some(rect),
            time: Some(time),
            events,
            ..RawInput::default()
        };
        let mut clicked = false;
        let mut output = ctx.run_ui(input, |ui| {
            keep_clicks_over_slow_frames(ui.ctx());
            clicked = ui
                .interact(rect, ui.scope_id().with("button"), Sense::click())
                .clicked();
        });
        output.textures_delta.clear();
        clicked
    }

    /// Whether a press is a click that each of `frames` (its time after the press) follows, the
    /// last of them reading the release.
    fn clicks(frames: &[f64]) -> bool {
        let ctx = Context::default();
        frame(&ctx, 0.0, Vec::new());
        frame(&ctx, 0.1, vec![Event::PointerMoved(AT)]);
        assert!(!frame(&ctx, 1.0, vec![button(true)]));
        let (last, held) = frames.split_last().expect("a frame that reads the release");
        for time in held {
            assert!(!frame(&ctx, 1.0 + time, Vec::new()));
        }
        let clicked = frame(&ctx, 1.0 + last, vec![button(false)]);
        let limit = ctx.options(|o| o.input_options.max_click_duration);
        assert!(
            (limit - 0.8).abs() < f64::EPSILON,
            "the duration is {limit}"
        );
        clicked
    }

    #[test]
    fn a_release_in_the_frame_after_the_press_is_a_click_however_long_that_took() {
        for gap in [0.1, 0.79, 0.81, 1.0, 5.0] {
            assert!(clicks(&[gap]), "{gap} s between the two frames");
        }
    }

    #[test]
    fn a_second_click_over_slow_frames_is_a_double_click_within_its_time() {
        let ctx = Context::default();
        let twice =
            |ctx: &Context| ctx.input(|i| i.pointer.button_double_clicked(PointerButton::Primary));
        frame(&ctx, 0.0, vec![Event::PointerMoved(AT)]);
        frame(&ctx, 1.0, vec![button(true)]);
        assert!(frame(&ctx, 2.0, vec![button(false)]));
        assert!(!twice(&ctx));
        // The second press comes in the frame of the first release's successor and is let go in
        // the same frame, as two quick clicks that one slow frame gathers.
        assert!(frame(&ctx, 2.1, vec![button(true), button(false)]));
        assert!(twice(&ctx));
    }

    #[test]
    fn a_press_that_moves_away_over_a_slow_frame_is_a_drag() {
        let ctx = Context::default();
        frame(&ctx, 0.0, vec![Event::PointerMoved(AT)]);
        frame(&ctx, 1.0, vec![button(true)]);
        let away = pos2(90.0, 50.0);
        assert!(!frame(
            &ctx,
            2.0,
            vec![Event::PointerMoved(away), button(false)]
        ));
    }

    #[test]
    fn a_press_held_over_several_frames_is_a_click_up_to_the_duration() {
        assert!(clicks(&[0.1, 0.2, 0.7]));
        assert!(!clicks(&[0.1, 0.9]));
        assert!(!clicks(&[0.9, 1.0]));
        assert!(!clicks(&[0.1, 0.5, 1.0, 2.0]));
    }
}
