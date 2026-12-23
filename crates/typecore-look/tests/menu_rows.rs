//! A menu whose rows a document writes (its slides by title): each row is as high as
//! [`MenuKind::row_height`] says, whatever its name, so the rows out of view can be placed
//! without being made; and a name past the row's width is cut on it and whole under the pointer.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{Event, Rect, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer, ScreenText};
use typecore_look::Look;
use typecore_look::form::{Form, InputKind};
use typecore_look::widgets::{MenuItem, MenuKind};

use common::copy;

/// The width the bounded row is held to, narrower than its name.
const WIDEST: f32 = 60.0;

struct State {
    look: Look,
    app: Arc<AppFonts>,
    form: InputKind,
    names: [ScreenText; 2],
    /// The height the kind says a row has, and the rows drawn: the names, then the first again
    /// held to [`WIDEST`].
    height: f32,
    rows: Vec<Rect>,
}

fn harness(form: InputKind) -> Harness<'static, State> {
    let l10n: Localizer = common::localizer(Language::Korean);
    let state = State {
        look: Look::new(),
        app: common::app_fonts(),
        form,
        names: [copy(&l10n, "w-hide-presenter"), copy(&l10n, "w-section-up")],
        height: 0.0,
        rows: Vec::new(),
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(600.0, 400.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                Form::of(s.form, 600.0, vec2(600.0, 400.0)).store(ui.ctx());
                s.height = MenuKind::Light.row_height(ui);
                s.rows.clear();
                for name in &s.names {
                    let row = MenuItem::new(&s.look, MenuKind::Light, name.clone());
                    s.rows.push(ui.add(row).rect);
                }
                let row = MenuItem::new(&s.look, MenuKind::Light, s.names[0].clone());
                s.rows.push(ui.add(row.at_most(WIDEST)).rect);
            },
            state,
        );
    h.run();
    h
}

#[test]
fn every_row_of_names_is_as_high_as_the_menu_says() {
    for form in [InputKind::Pointer, InputKind::Touch] {
        let h = harness(form);
        let s = h.state();
        for row in &s.rows {
            assert!(
                (row.height() - s.height).abs() < 0.01,
                "{form:?}: a row is {} high, the menu says {}",
                row.height(),
                s.height
            );
        }
    }
}

#[test]
fn a_name_past_the_rows_width_is_cut_and_whole_under_the_pointer() {
    let mut h = harness(InputKind::Pointer);
    let name = h.state().names[0].as_str().to_owned();
    // The menu's narrowest row is wider than the bound: the name alone is held to it.
    let whole = h.state().rows[0].width();
    assert!(h.state().rows[2].width() <= whole);
    let told = |h: &Harness<'static, State>| {
        h.query_all_by(|n| n.value().as_deref() == Some(name.as_str()))
            .count()
    };
    assert_eq!(told(&h), 0, "a tip before the pointer rests on the row");
    // A screen reader reads both rows whole.
    assert_eq!(h.query_all_by_label(&name).count(), 2);
    let cut = h.state().rows[2].center();
    h.input_mut().events.push(Event::PointerMoved(cut));
    h.run_steps(30);
    assert_eq!(told(&h), 1, "the tip says the name whole");
}
