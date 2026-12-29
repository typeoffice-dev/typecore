//! The window's form (viewer.md 「너비 등급과 터치 배치」), read in one place each frame: the
//! input kind the host reports ([`FormState::set_touch_input`]), the width of the window (on the
//! web the visible viewport) and the size orientation and the phone class are read from (on the
//! web the layout viewport, [`FormState::set_layout_size`]), and the status bar height the
//! settings chose. The look's widgets read their sizes from it and the screens their layout
//! variant; nothing else asks about touch. The window is the whole viewport, the safe-area
//! insets in it too: they move the bars' content, not the window's class.
//!
//! Live editing: the form depends on the window alone, so an edit of the document changes
//! nothing of it; a change of the form redraws the frame and rebuilds no page.

use crate::App;
use crate::hooks::AppHooks;
use egui::{Context, Event, InputOptions, Vec2};
use typecore_look::form::{Form, InputKind, StatusBarSize};
use typecore_look::style::{scroll_style, set_scroll_style, touch_scroll_style};
use typecore_look::tokens::touch::{LONG_PRESS, LONG_PRESS_REACH};

/// How much shorter than the layout viewport the window must stand for the on-screen keyboard
/// to be up: more than a browser's bars take.
const KEYBOARD: f32 = 120.0;

/// What a window keeps of its form between frames.
#[derive(Debug)]
pub struct FormState {
    /// Whether the main input is touch (viewer.md 「너비 등급과 터치 배치」 입력 종류).
    touch_input: bool,
    /// The size the orientation and the phone class are read from, where it is not the
    /// window's ([`FormState::set_layout_size`]).
    layout_size: Option<Vec2>,
    /// The window's height this frame, which the keyboard shortens.
    window_height: f32,
    /// The window's form this frame ([`FormState::form`]), read once it was read
    /// (`form_read`), and the click duration egui had for a pointer.
    form: Form,
    form_read: bool,
    pointer_click_duration: f64,
    /// Whether the last press on a touch screen pushed what it was on ([`FormState::follow_pushes`]).
    pushed: bool,
}

impl Default for FormState {
    fn default() -> Self {
        FormState {
            touch_input: false,
            layout_size: None,
            window_height: 0.0,
            form: Form::default(),
            form_read: false,
            pointer_click_duration: InputOptions::default().max_click_duration,
            pushed: false,
        }
    }
}

impl FormState {
    /// Sets the size the orientation and the phone class are read from where it differs from
    /// the window's (the web's layout viewport, which the on-screen keyboard does not shorten);
    /// `None` reads them from the window.
    pub fn set_layout_size(&mut self, size: Option<Vec2>) {
        self.layout_size = size;
    }

    /// Whether the main input is touch, as the app reads it (web: `pointer: coarse`): the
    /// widgets that have touch sizes take them.
    pub fn set_touch_input(&mut self, touch: bool) {
        self.touch_input = touch;
    }

    /// Whether the main input is touch.
    #[must_use]
    pub fn touch_input(&self) -> bool {
        self.touch_input
    }

    /// Follows the touch screen of a desktop window from the events of the frame `ctx` last ran:
    /// a finger on the window (winit reports one wherever the operating system has a touch
    /// screen for the window: Windows, X11 and Wayland) makes the main input touch, and a pointer
    /// that moves or presses with no finger in the same frame (a mouse or a trackpad, whose
    /// events the touch screen's own emulated pointer events never come without) makes it the
    /// pointer again. A frame with neither leaves the input as it was. The web reads its input
    /// from the page instead ([`FormState::set_touch_input`]).
    pub fn follow_touch_events(&mut self, ctx: &Context) {
        let (finger, pointer) = ctx.input(|i| {
            let finger = i.events.iter().any(|e| matches!(e, Event::Touch { .. }));
            let pointer = i
                .events
                .iter()
                .any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }));
            (finger, pointer)
        });
        match (finger, pointer) {
            (true, _) => self.set_touch_input(true),
            (false, true) => self.set_touch_input(false),
            (false, false) => {}
        }
    }

    /// The window's form this frame.
    #[must_use]
    pub fn form(&self) -> Form {
        self.form
    }

    /// Whether the on-screen keyboard is up: the window stands well shorter than the layout
    /// viewport it was read against.
    #[must_use]
    pub fn keyboard_up(&self) -> bool {
        self.layout_size
            .is_some_and(|layout| layout.y - self.window_height > KEYBOARD)
    }

    /// Notes whether the content moves under the finger: pushed further than a press may move, or
    /// turned by a wheel. The next press ends it.
    fn follow_pushes(&mut self, ctx: &Context) {
        self.pushed = ctx.input(|i| {
            let ends = i.pointer.press_origin().zip(i.pointer.latest_pos());
            let pushed = ends.is_some_and(|(from, to)| from.distance(to) > LONG_PRESS_REACH);
            let turned = i.smooth_scroll_delta() != Vec2::ZERO;
            pushed || turned || (self.pushed && !i.pointer.any_pressed())
        });
    }

    /// Reads the form from `ctx`'s window with the status bar height `status` and hands it to
    /// the look's widgets.
    pub fn read(&mut self, ctx: &Context, status: StatusBarSize) {
        let window = ctx.viewport_rect().size();
        self.window_height = window.y;
        let input = match self.touch_input {
            true => InputKind::Touch,
            false => InputKind::Pointer,
        };
        let form =
            Form::of(input, window.x, self.layout_size.unwrap_or(window)).with_status(status);
        // A press held as long as a long press is no click on a touch screen: it shows the
        // name of what it holds (the tooltip) and runs nothing (viewer.md 「터치 제스처」).
        if form.touch() != self.form.touch() || !self.form_read {
            ctx.options_mut(|o| {
                o.input_options.max_click_duration = match form.touch() {
                    true => LONG_PRESS,
                    false => self.pointer_click_duration,
                };
            });
        }
        // The windows of a context share its styles, so each frame begins with the scroll bars of
        // its own window's input.
        if form.touch() {
            self.follow_pushes(ctx);
            set_scroll_style(ctx, |theme| touch_scroll_style(theme, self.pushed));
        } else {
            set_scroll_style(ctx, scroll_style);
        }
        self.form = form;
        self.form_read = true;
        form.store(ctx);
    }
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub trait FormCore: AppHooks {
    /// Reads the form from `ctx`'s window and hands it to the look's widgets.
    fn read_form(&mut self, ctx: &Context) {
        let status_bar = self.app_settings().status_bar();
        self.app_mut().window_form.read(ctx, status_bar);
    }
}

impl<H: AppHooks + ?Sized> FormCore for H {}

impl App {
    /// Sets the size the orientation and the phone class are read from where it differs from
    /// the window's (the web's layout viewport, which the on-screen keyboard does not shorten);
    /// `None` reads them from the window.
    pub fn set_layout_size(&mut self, size: Option<Vec2>) {
        self.window_form.set_layout_size(size);
    }

    /// Follows the touch screen of a desktop window from the events of the frame `ctx` last ran
    /// ([`crate::form::FormState::follow_touch_events`]).
    pub fn follow_touch_events(&mut self, ctx: &Context) {
        self.window_form.follow_touch_events(ctx);
    }

    /// The window's form this frame.
    #[must_use]
    pub fn form(&self) -> Form {
        self.window_form.form()
    }

    /// Whether the on-screen keyboard is up.
    pub(crate) fn keyboard_up(&self) -> bool {
        self.window_form.keyboard_up()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::style::ScrollStyle;
    use egui::{
        Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Theme,
        TouchPhase, pos2, vec2,
    };
    use typecore_look::Look;

    const AT: Pos2 = pos2(200.0, 400.0);

    /// The windows of one context, each with the form it reads, and the clock their frames share.
    struct Windows {
        ctx: Context,
        forms: Vec<FormState>,
        time: f64,
    }

    impl Windows {
        fn new(touch: &[bool]) -> Self {
            let ctx = Context::default();
            Look::new().apply(&ctx);
            let forms = touch.iter().map(|touch| {
                let mut form = FormState::default();
                form.set_touch_input(*touch);
                form
            });
            Windows {
                ctx,
                forms: forms.collect(),
                time: 0.0,
            }
        }

        /// The scroll bars the window `n` draws with in the frame `events` come in, `later`
        /// seconds after the last one.
        fn frame(&mut self, n: usize, later: f64, events: Vec<Event>) -> ScrollStyle {
            self.time += later;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(390.0, 660.0))),
                time: Some(self.time),
                events,
                ..RawInput::default()
            };
            let form = &mut self.forms[n];
            let mut output = self.ctx.run_ui(input, |ui| {
                form.read(ui.ctx(), StatusBarSize::default());
            });
            output.textures_delta.clear();
            let [light, dark] =
                [Theme::Light, Theme::Dark].map(|theme| self.ctx.style_of(theme).spacing.scroll);
            assert_eq!(light.bar_width, dark.bar_width);
            assert_eq!(
                light.dormant_handle_opacity == 0.0,
                dark.dormant_handle_opacity == 0.0
            );
            light
        }
    }

    fn button(at: Pos2, pressed: bool) -> Vec<Event> {
        let button = Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        match pressed {
            true => vec![Event::PointerMoved(at), button],
            false => vec![button, Event::PointerGone],
        }
    }

    #[test]
    fn a_touch_windows_bars_show_from_a_push_to_the_next_press() {
        let mut w = Windows::new(&[true]);
        let bars = |pushed| touch_scroll_style(Theme::Light, pushed);
        assert_eq!(w.frame(0, 0.0, Vec::new()), bars(false), "at rest");
        // A press, held as long as it may be, shows none; nor does a finger that trembles.
        assert_eq!(w.frame(0, 0.1, button(AT, true)), bars(false));
        let near = vec![Event::PointerMoved(AT + vec2(0.0, 9.0))];
        assert_eq!(w.frame(0, 0.1, near), bars(false));
        assert_eq!(w.frame(0, 1.0, Vec::new()), bars(false));
        // Further than that the finger pushes, and still does where it began.
        let far = vec![Event::PointerMoved(AT + vec2(0.0, 11.0))];
        assert_eq!(w.frame(0, 0.1, far), bars(true));
        let back = vec![Event::PointerMoved(AT)];
        assert_eq!(w.frame(0, 0.1, back), bars(true));
        // The bar fades after the finger is lifted, and the next press shows none.
        assert_eq!(w.frame(0, 0.1, button(AT, false)), bars(true));
        assert_eq!(w.frame(0, 1.0, Vec::new()), bars(true));
        assert_eq!(w.frame(0, 0.1, button(AT, true)), bars(false));
        assert_eq!(w.frame(0, 0.1, button(AT, false)), bars(false));
        // A wheel or a trackpad moves the content as well.
        let turned = vec![
            Event::PointerMoved(AT),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, -40.0),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Trackpad,
                modifiers: Modifiers::NONE,
            },
        ];
        assert_eq!(w.frame(0, 0.1, turned), bars(true));
    }

    /// Each window of a context draws with the bars of its own input, whichever drew before it.
    #[test]
    fn a_windows_bars_follow_its_own_input() {
        let mut w = Windows::new(&[true, false]);
        let (finger, pointer) = (
            touch_scroll_style(Theme::Light, false),
            scroll_style(Theme::Light),
        );
        for (n, wanted) in [(0, finger), (1, pointer), (1, pointer), (0, finger)] {
            assert_eq!(w.frame(n, 0.1, Vec::new()), wanted, "window {n}");
        }
        w.forms[0].set_touch_input(false);
        assert_eq!(w.frame(0, 0.1, Vec::new()), pointer);
        // A pointer's bars stay whatever it does.
        for events in [
            button(AT, true),
            vec![Event::PointerMoved(AT + vec2(0.0, 60.0))],
            button(AT + vec2(0.0, 60.0), false),
        ] {
            assert_eq!(w.frame(1, 0.1, events), pointer);
        }
    }
}
