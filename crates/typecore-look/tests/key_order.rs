//! A Space or Enter is a widget's only when it had the keyboard focus as the frame began, also
//! when the frame holds the Tab that moves the focus there, as a slow frame does; no key of such
//! a frame is lost or taken twice.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use egui::{Event, Key, Modifiers, Theme, ViewportId, vec2};
use egui_kittest::Harness;
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typecore_look::widgets::{Button, TextField};

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    ready: bool,
    text: String,
    focus_field: bool,
    /// The clicks of the two buttons after the field.
    clicks: [usize; 2],
    /// Which of the field and the two buttons has the focus.
    focused: [bool; 3],
}

/// A field and two buttons in Tab order, the field with the focus.
fn harness() -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        ready: false,
        text: String::new(),
        focus_field: true,
        clicks: [0; 2],
        focused: [false; 3],
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(600.0, 160.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                    s.look.apply(ui.ctx());
                    s.ready = true;
                }
                let name = common::copy(&s.l10n, "w-find");
                let field = ui.add(TextField::new(&s.look, &mut s.text, name, 240.0));
                if std::mem::take(&mut s.focus_field) {
                    field.request_focus();
                }
                let cancel = common::copy(&s.l10n, "w-cancel");
                let first = ui.add(Button::secondary(&s.look, cancel));
                let password = common::copy(&s.l10n, "w-password");
                let second = ui.add(Button::secondary(&s.look, password));
                s.clicks[0] += usize::from(first.clicked());
                s.clicks[1] += usize::from(second.clicked());
                s.focused = [field.has_focus(), first.has_focus(), second.has_focus()];
            },
            state,
        );
    h.run();
    h
}

/// Delivers `events` as the events of one frame, and draws until none waits.
fn frame(h: &mut Harness<'static, State>, events: impl IntoIterator<Item = Event>) {
    h.input_mut().events.extend(events);
    h.run();
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn typed(k: Key, text: &str) -> [Event; 2] {
    [key(k), Event::Text(text.into())]
}

#[test]
fn a_space_typed_before_tab_does_not_click_where_tab_arrives() {
    let mut h = harness();
    let mut events = Vec::new();
    events.extend(typed(Key::Num5, "5"));
    events.extend(typed(Key::Space, " "));
    events.extend(typed(Key::Num3, "3"));
    events.push(key(Key::Tab));
    frame(&mut h, events);
    assert_eq!(h.state().text, "5 3");
    assert_eq!(h.state().focused, [false, true, false]);
    assert_eq!(h.state().clicks, [0, 0]);
}

#[test]
fn a_space_before_tab_is_the_focused_buttons_alone() {
    let mut h = harness();
    frame(&mut h, [key(Key::Tab)]);
    frame(&mut h, [key(Key::Space), key(Key::Tab)]);
    assert_eq!(h.state().focused, [false, false, true]);
    assert_eq!(h.state().clicks, [1, 0]);
}

#[test]
fn a_space_after_tab_is_the_widgets_tab_arrives_at() {
    let mut h = harness();
    frame(&mut h, [key(Key::Tab)]);
    frame(&mut h, [key(Key::Tab), key(Key::Enter)]);
    assert_eq!(h.state().focused, [false, false, true]);
    assert_eq!(h.state().clicks, [0, 1]);
}

/// One frame holding several cuts' worth of keys does what the same keys do one a frame.
#[test]
fn a_frame_cut_several_times_loses_no_key_and_takes_none_twice() {
    let mut h = harness();
    let mut events = Vec::new();
    events.extend(typed(Key::Space, " "));
    events.push(key(Key::Tab));
    // The first button: clicked, left, the second: clicked twice.
    events.push(key(Key::Space));
    events.push(key(Key::Tab));
    events.push(key(Key::Enter));
    events.push(key(Key::Space));
    h.input_mut().events.extend(events);
    // One frame a cut, more than a run waits for.
    h.run_steps(8);
    assert_eq!(h.state().text, " ");
    assert_eq!(h.state().focused, [false, false, true]);
    // Enter and Space of one frame are one click of a button, as egui reads them.
    assert_eq!(h.state().clicks, [1, 1]);
}

/// Every cut frame asks for the next at once: a frame that nothing else repaints for would
/// leave its keys waiting until the next input.
#[test]
fn a_cut_frame_asks_for_the_next_one_at_once() {
    let mut h = harness();
    let keys = [Key::Space, Key::Tab, Key::Space, Key::Tab, Key::Enter];
    h.input_mut().events.extend(keys.map(key));
    for cut in 0..4 {
        h.step();
        let delay = h.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        assert_eq!(delay, Duration::ZERO, "cut {cut}");
    }
}
