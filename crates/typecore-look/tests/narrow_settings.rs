//! A setting in the narrow layout (viewer.md 「너비 등급과 터치 배치」 설정 쪽; mockup 「뷰어 휴대폰 ·
//! 설정 · 일반」): its value stands under its words and inside its row, a line of several controls
//! level, and the row after it follows; a row without a value ends under its words.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{Rect, Shape, Theme, Ui, Vec2, vec2};
use egui_kittest::Harness;
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typecore_look::form::{Form, InputKind};
use typecore_look::tokens::touch::TARGET;
use typecore_look::widgets::{Button, Label, SettingRow};

use common::copy;

/// The page of a phone held upright and of a tablet's half screen, in points.
const PHONE: Vec2 = vec2(393.0, 659.0);
const HALF_TABLET: Vec2 = vec2(590.0, 740.0);

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    on: bool,
    /// The rows as they answered, from the top.
    rows: Vec<Rect>,
    /// The button of the first setting, and the words and the button of the second.
    button: Rect,
    line: [Rect; 2],
}

/// Four settings in a window `size` large used by touch: a button for the value of the first,
/// words and a button on one line for the second's, none for the third, and a check box.
fn drawn(size: Vec2) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        on: false,
        rows: Vec::new(),
        button: Rect::NOTHING,
        line: [Rect::NOTHING; 2],
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(size)
        .build_ui_state(
            move |ui: &mut Ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                Form::of(InputKind::Touch, size.x, size).store(ui.ctx());
                ui.spacing_mut().item_spacing.y = 0.0;
                s.rows.clear();
                let (look, l10n) = (&s.look, &s.l10n);
                let button = |ui: &mut Ui, id| ui.add(Button::secondary(look, copy(l10n, id))).rect;
                let (row, value) = SettingRow::new(copy(l10n, "w-language-row"))
                    .description(copy(l10n, "w-language-description"))
                    .show(ui, |ui| button(ui, "w-system-language"));
                s.rows.push(row.rect);
                s.button = value;
                let (row, line) = SettingRow::new(copy(l10n, "w-open-at-start")).show(ui, |ui| {
                    let words = ui.add(Label::new(copy(l10n, "w-find-none"))).rect;
                    [words, button(ui, "w-start-page")]
                });
                s.rows.push(row.rect);
                s.line = line;
                let (row, ()) = SettingRow::new(copy(l10n, "w-find")).show(ui, |_| {});
                s.rows.push(row.rect);
                let row = SettingRow::new(copy(l10n, "w-notes-pane"));
                s.rows.push(row.checkbox(ui, look, &mut s.on).rect);
            },
            state,
        );
    h.run();
    h
}

/// Where `text` is drawn.
fn words(h: &Harness<'_, State>, text: &str) -> Rect {
    let found = h.output().shapes.iter().find_map(|s| match &s.shape {
        Shape::Text(t) if t.galley.text() == text => Some(t.visual_bounding_rect()),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("「{text}」 is not drawn"))
}

#[test]
fn a_narrow_settings_value_stands_under_its_words_and_inside_its_row() {
    for size in [PHONE, HALF_TABLET] {
        let h = drawn(size);
        assert!(Form::get(&h.ctx).narrow(), "{size:?}");
        let s = h.state();
        let page = h.ctx.content_rect();
        for row in &s.rows {
            assert!(page.contains_rect(*row), "{row:?} in {page:?}");
        }
        for pair in s.rows.windows(2) {
            let gap = pair[1].top() - pair[0].bottom();
            assert!((0.0..20.0).contains(&gap), "{pair:?}");
        }
        let [label, button] = s.line;
        let above = |id| words(&h, copy(&s.l10n, id).as_str()).bottom();
        for (row, value, above) in [
            (s.rows[0], s.button, above("w-language-description")),
            (s.rows[1], label.union(button), above("w-open-at-start")),
        ] {
            assert!(row.contains_rect(value), "{value:?} in {row:?}");
            let gap = value.top() - above;
            assert!(
                (0.0..TARGET / 2.0).contains(&gap),
                "{value:?} under {above}"
            );
        }
        assert!(
            (label.center().y - button.center().y).abs() < 1.0,
            "{label:?} level with {button:?}"
        );
        assert!(s.rows[2].height() < TARGET, "no value: {:?}", s.rows[2]);
    }
}
