//! A field drawn at the height its place sets (the animation pane's fields, mockup
//! `.vae-field`: 28 high) against the usual one-line field, and fields as high as a touch
//! target.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{Rect, Theme, vec2};
use egui_kittest::Harness;
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typecore_look::form::{Form, InputKind};
use typecore_look::tokens::field::HEIGHT;
use typecore_look::tokens::touch::TARGET;
use typecore_look::widgets::TextField;

use common::copy;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    text: String,
    /// The usual field, a dialog's and the one its place sets higher: the box and its text edit.
    boxes: Vec<Rect>,
    texts: Vec<Rect>,
}

/// The three fields in a window whose input is `input`.
fn drawn(input: InputKind) -> Harness<'static, State> {
    let size = vec2(400.0, 200.0);
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        text: "0.5".to_string(),
        boxes: Vec::new(),
        texts: Vec::new(),
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(size)
        .build_ui_state(
            move |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                Form::of(input, size.x, size).store(ui.ctx());
                s.boxes.clear();
                s.texts.clear();
                let name = copy(&s.l10n, "w-language-row");
                for kind in ["usual", "dialog", "tall"] {
                    let field = TextField::new(&s.look, &mut s.text, name.clone(), 200.0);
                    let field = match kind {
                        "dialog" => field.dialog(),
                        "tall" => field.box_height(28.0),
                        _ => field,
                    };
                    let (text, at) = field.id_salt(kind).show(ui);
                    s.texts.push(text.rect);
                    s.boxes.push(at);
                }
            },
            state,
        );
    h.run();
    h
}

#[test]
fn a_field_takes_the_box_height_its_place_sets() {
    let h = drawn(InputKind::Pointer);
    let State { boxes, texts, .. } = h.state();
    assert!((boxes[0].height() - HEIGHT).abs() < 0.01, "{boxes:?}");
    assert!((boxes[2].height() - 28.0).abs() < 0.01, "{boxes:?}");
    // The value stands in the middle of the tall box, as the mockup's field centres it.
    assert!(
        (texts[2].center().y - boxes[2].center().y).abs() < 0.5,
        "{:?} in {:?}",
        texts[2],
        boxes[2]
    );
}

/// A field on a touch screen is as high as the least target, its value in the middle of it
/// (mockup 「뷰어 태블릿 · PDF로 내보내기」), as its hint stands.
#[test]
fn a_touch_fields_value_stands_in_the_middle_of_its_target() {
    let h = drawn(InputKind::Touch);
    let State { boxes, texts, .. } = h.state();
    for (text, at) in texts.iter().zip(boxes) {
        assert!((at.height() - TARGET).abs() < 0.01, "{at:?}");
        assert!(
            (text.center().y - at.center().y).abs() < 0.5,
            "{text:?} in {at:?}"
        );
    }
}
