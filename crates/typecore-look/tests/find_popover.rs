//! The find field of a toolbar with no room for it: a popover under its icon, or under 「더 보기」
//! where the icon has none either. The press that opens it gives the field the keyboard, as the
//! find's command does (mockup 「뷰어 태블릿 · 찾기 · 화상 키보드」).
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{Event, Key, Role, Theme, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::widgets::{
    FindField, Surface, Toolbar, ToolbarCommand, ToolbarItem, WindowLayout,
};
use typecore_look::{Icon, Look, keys};

use common::copy;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    query: String,
}

/// The height of the window the toolbar stands in.
const HEIGHT: f32 = 300.0;

/// A toolbar as wide as its window: 「열기」, three commands, the find and 「설정」.
fn toolbar() -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        query: String::new(),
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(480.0, HEIGHT))
        .build_ui_state(
            |ui: &mut Ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let (look, l10n) = (&s.look, &s.l10n);
                let command = |icon, id| ToolbarCommand::new(icon, copy(l10n, id), id);
                let items = vec![
                    ToolbarItem::Button(command(Icon::FolderOpen, "w-open").pinned()),
                    ToolbarItem::Button(command(Icon::SlidePlay, "w-from-start")),
                    ToolbarItem::Button(command(Icon::SlideGrid, "w-sorter")),
                    ToolbarItem::Button(command(Icon::ArrowExport, "w-export")),
                    ToolbarItem::Find(FindField::new(&mut s.query, copy(l10n, "w-find"))),
                    ToolbarItem::Button(command(Icon::Settings, "w-settings").pinned().icon_only()),
                ];
                let mut layout = WindowLayout::new(ui, "find popover");
                layout.toolbar(Toolbar::new(look, l10n, items));
                layout.body(Surface::Workspace, |_| {});
            },
            state,
        );
    h.run();
    h
}

/// The widest toolbar that shows the find as its icon (`icon`), or that moves it into 「더
/// 보기」.
fn narrowed(icon: bool) -> Harness<'static, State> {
    let mut h = toolbar();
    let find = copy(&h.state().l10n, "w-find");
    let mut width = h.ctx.content_rect().width();
    while h.query_by_role(Role::TextInput).is_some()
        || h.query_by_label(find.as_str()).is_some() != icon
    {
        width -= 4.0;
        assert!(width > 120.0, "no width shows the find so (icon: {icon})");
        h.set_size(vec2(width, HEIGHT));
        h.run();
    }
    h
}

/// Types a letter and reads that the open field took it.
fn typed_letter_stands_in_the_field(h: &mut Harness<'_, State>) {
    assert!(
        h.get_by_role(Role::TextInput).is_focused(),
        "the field has the keyboard"
    );
    h.event(Event::Text("매".to_owned()));
    h.run();
    assert_eq!(h.state().query, "매");
}

#[test]
fn a_press_on_the_find_icon_gives_its_field_the_keyboard() {
    let mut h = narrowed(true);
    let find = copy(&h.state().l10n, "w-find");
    h.get_by_label(find.as_str()).click();
    h.run();
    typed_letter_stands_in_the_field(&mut h);
    // The next press on the icon closes it, and a letter typed then goes nowhere.
    h.get_by_role_and_label(Role::Button, find.as_str()).click();
    h.run();
    assert!(h.query_by_role(Role::TextInput).is_none(), "closed");
    h.event(Event::Text("출".to_owned()));
    h.run();
    assert_eq!(h.state().query, "매");
}

#[test]
fn a_press_on_the_find_row_of_more_opens_its_field_with_the_keyboard() {
    let mut h = narrowed(false);
    let more = h.state().l10n.text(keys::LOOK_TOOLBAR_MORE);
    let find = copy(&h.state().l10n, "w-find");
    h.get_by_label(more.as_str()).click();
    h.run();
    h.get_by_label(find.as_str()).click();
    h.run();
    typed_letter_stands_in_the_field(&mut h);
    // A press on 「더 보기」 closes the field that stands under it and opens the menu there.
    h.get_by_role_and_label(Role::Button, more.as_str()).click();
    h.run();
    assert!(h.query_by_role(Role::TextInput).is_none(), "closed");
    h.get_by_label(find.as_str()).click();
    h.run();
    assert!(h.get_by_role(Role::TextInput).is_focused(), "open again");
    h.key_press(Key::Escape);
    h.run();
    assert!(h.query_by_role(Role::TextInput).is_none(), "closed");
}
