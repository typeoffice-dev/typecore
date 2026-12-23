//! A menu row that turns something on or off (PowerPoint 16.114's 「빠른 실행 도구 모음 사용자 지정」
//! rows) against a row that is one of a choice (a dropdown's value): both carry a check mark
//! while on, and a screen reader hears the first as a check box and the second as a radio button.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::accesskit::{Role, Toggled};
use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typecore_look::widgets::{MenuItem, MenuKind};

use common::copy;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
}

#[test]
fn a_toggled_row_is_a_check_box_and_a_chosen_row_a_radio_button() {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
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
                let (look, l10n) = (&s.look, &s.l10n);
                ui.add(
                    MenuItem::new(look, MenuKind::Light, copy(l10n, "w-section-up")).toggled(true),
                );
                ui.add(
                    MenuItem::new(look, MenuKind::Light, copy(l10n, "w-section-first"))
                        .checked(true),
                );
            },
            state,
        );
    h.run();
    let l10n = &h.state().l10n;
    let (toggle, chosen) = (copy(l10n, "w-section-up"), copy(l10n, "w-section-first"));
    let toggle = h.get_by_label(toggle.as_str());
    assert_eq!(toggle.accesskit_node().role(), Role::MenuItemCheckBox);
    assert_eq!(toggle.accesskit_node().toggled(), Some(Toggled::True));
    let chosen = h.get_by_label(chosen.as_str());
    assert_eq!(chosen.accesskit_node().role(), Role::MenuItemRadio);
}
