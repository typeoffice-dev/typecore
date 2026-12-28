//! The entry of a message: Return sends what it holds and writes nothing, with the composition
//! that stood in it, and ⇧Return is a new line.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{Event, FontId, Id, ImeEvent, Key, Modifiers, Rect, Role, WidgetInfo, pos2, vec2};
use egui_kittest::Harness;
use typecore_font::AppFonts;
use typecore_l10n::Language;
use typecore_look::Look;
use typecore_look::widgets::TextEntry;

struct State {
    look: Look,
    app: Arc<AppFonts>,
    ready: bool,
    value: String,
    /// What was sent, in order.
    sent: Vec<String>,
}

const ENTRY: &str = "message";

/// An entry with the keyboard that holds `value`, its caret at the end.
fn harness(value: &str) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        app: common::app_fonts(),
        ready: false,
        value: value.to_owned(),
        sent: Vec::new(),
    };
    let mut h = Harness::builder()
        .with_size(vec2(300.0, 120.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                    s.look.apply(ui.ctx());
                    s.ready = true;
                    return;
                }
                let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(240.0, 60.0));
                let entered =
                    TextEntry::new(Id::unique(ENTRY), &s.value, FontId::proportional(12.0))
                        .multiline(3)
                        .sends()
                        .show(ui, rect);
                // The owner of an entry names it.
                let info = || WidgetInfo::labeled(Role::MultilineTextInput, true, ENTRY);
                entered.response.widget_info(info);
                s.value = entered.value;
                if entered.returned {
                    s.sent.push(s.value.clone());
                }
            },
            state,
        );
    h.ctx.memory_mut(|m| m.request_focus(Id::unique(ENTRY)));
    let end = value.chars().count();
    TextEntry::set_cursor(&h.ctx, Id::unique(ENTRY), Some((end, end)), false);
    h.run();
    h
}

fn frame(h: &mut Harness<'static, State>, events: impl IntoIterator<Item = Event>) {
    h.input_mut().events.extend(events);
    h.run();
}

fn enter(modifiers: Modifiers) -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn return_sends_and_shift_return_is_a_new_line() {
    let mut h = harness("한 줄");
    frame(&mut h, [enter(Modifiers::SHIFT)]);
    assert_eq!(h.state().value, "한 줄\n");
    assert!(h.state().sent.is_empty());
    frame(&mut h, [Event::Text("둘째".into())]);
    frame(&mut h, [enter(Modifiers::NONE)]);
    assert_eq!(h.state().sent, ["한 줄\n둘째"]);
    assert_eq!(h.state().value, "한 줄\n둘째", "Return writes nothing");
}

#[test]
fn return_sends_the_syllable_it_ends() {
    let mut h = harness("");
    let preedit = |text: &str| {
        Event::Ime(ImeEvent::Preedit {
            text: text.into(),
            active_range_chars: None,
        })
    };
    frame(&mut h, [preedit("한")]);
    assert_eq!(h.state().value, "");
    frame(&mut h, [enter(Modifiers::NONE)]);
    assert_eq!(h.state().sent, ["한"]);
}

#[test]
fn return_pressed_elsewhere_sends_nothing() {
    let mut h = harness("글");
    h.ctx.memory_mut(|m| m.surrender_focus(Id::unique(ENTRY)));
    h.run();
    frame(&mut h, [enter(Modifiers::NONE)]);
    assert!(h.state().sent.is_empty());
}
