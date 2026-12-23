//! Where a dimmed menu row tells why it is dimmed: beside its menu at the row's height, right of
//! the menu, or left of it where the window ends too close on the right (mockup 「리본과 창 ·
//! 흐린 명령의 이유」 and 「리본과 창 · 명령 검색」), so the reason covers none of the menu's rows.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{Event, Rect, Theme, UiBuilder, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typecore_look::palette::colors;
use typecore_look::tokens::menu;
use typecore_look::widgets::{MenuItem, MenuKind, menu_frame};

use common::copy;

const WINDOW: [f32; 2] = [800.0, 300.0];
const MENU_WIDTH: f32 = 200.0;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    left: f32,
    menu: Rect,
    row: Rect,
}

/// A menu of one dimmed row whose left edge stands at `left`, with the pointer resting on the
/// row: the menu's and the row's rectangles, and the rectangle of the reason's words.
fn hovered(left: f32) -> (Rect, Rect, Rect) {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        left,
        menu: Rect::NOTHING,
        row: Rect::NOTHING,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(WINDOW[0], WINDOW[1]))
        .build_ui_state(
            |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let at = Rect::from_min_size(pos2(s.left, 40.0), vec2(MENU_WIDTH, 200.0));
                let (look, l10n) = (&s.look, &s.l10n);
                let shown = ui.scope_builder(UiBuilder::new().max_rect(at), |ui| {
                    menu_frame(MenuKind::Light, colors(ui)).show(ui, |ui| {
                        ui.set_width(MENU_WIDTH - 2.0);
                        ui.add(
                            MenuItem::new(look, MenuKind::Light, copy(l10n, "w-section-up"))
                                .enabled(false)
                                .reason(Some(copy(l10n, "w-section-first"))),
                        )
                    })
                });
                s.menu = shown.response.rect;
                s.row = shown.inner.inner.rect;
            },
            state,
        );
    h.run();
    let row = h.state().row;
    h.input_mut().events.push(Event::PointerMoved(row.center()));
    h.run_steps(30);
    let reason = copy(&h.state().l10n, "w-section-first").as_str().to_owned();
    let words = h
        .query_all_by(|n| n.value().as_deref() == Some(reason.as_str()))
        .map(|n| n.rect())
        .next()
        .expect("the reason is shown");
    (h.state().menu, row, words)
}

#[test]
fn the_reason_stands_right_of_the_menu() {
    let (menu, row, words) = hovered(40.0);
    assert!(
        words.left() > menu.right() + menu::REASON_GAP - 0.5,
        "{menu:?} {words:?}"
    );
    assert!(
        words.top() >= row.top() && words.top() < row.bottom(),
        "{row:?} {words:?}"
    );
}

#[test]
fn the_reason_stands_left_of_a_menu_at_the_window_end() {
    let (menu, row, words) = hovered(WINDOW[0] - MENU_WIDTH - 4.0);
    assert!(
        words.right() < menu.left() - menu::REASON_GAP + 0.5,
        "{menu:?} {words:?}"
    );
    assert!(
        words.top() >= row.top() && words.top() < row.bottom(),
        "{row:?} {words:?}"
    );
}
