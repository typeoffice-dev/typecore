//! A field drawn at the height its place sets (the animation pane's fields, mockup
//! `.vae-field`: 28 high) against the usual one-line field.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{Rect, Theme, vec2};
use egui_kittest::Harness;
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typecore_look::tokens::field::HEIGHT;
use typecore_look::widgets::TextField;

use common::copy;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    text: String,
    boxes: Vec<Rect>,
    /// The text edit of the tall field.
    tall_text: Rect,
}

#[test]
fn a_field_takes_the_box_height_its_place_sets() {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        text: "0.5".to_string(),
        boxes: Vec::new(),
        tall_text: Rect::NOTHING,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(400.0, 200.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                s.boxes.clear();
                let name = copy(&s.l10n, "w-language-row");
                let (_, usual) = TextField::new(&s.look, &mut s.text, name.clone(), 200.0).show(ui);
                let (text, tall) = TextField::new(&s.look, &mut s.text, name, 200.0)
                    .id_salt("tall")
                    .box_height(28.0)
                    .show(ui);
                s.boxes = vec![usual, tall];
                s.tall_text = text.rect;
            },
            state,
        );
    h.run();
    let boxes = &h.state().boxes;
    assert!((boxes[0].height() - HEIGHT).abs() < 0.01, "{boxes:?}");
    assert!((boxes[1].height() - 28.0).abs() < 0.01, "{boxes:?}");
    // The value stands in the middle of the tall box, as the mockup's field centres it.
    let text = h.state().tall_text;
    assert!(
        (text.center().y - boxes[1].center().y).abs() < 0.5,
        "{text:?} in {:?}",
        boxes[1]
    );
}
