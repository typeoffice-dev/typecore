//! The height of a dialog's, a message bar's and a page's button: its text takes a line of the
//! windows' line height whatever height the font gives its letters, as the mockup's `.pbtn`.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{Event, Rect, Role, Shape, Theme, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer, ScreenText};
use typecore_look::Look;
use typecore_look::icons::Icon;
use typecore_look::widgets::{
    Button, Checkbox, FailedPage, MessageBar, MessageKind, SettingRow, TextField,
};

use common::copy;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    regular: Rect,
    with_icon: Rect,
    with_menu: Rect,
    large: Rect,
    in_bar: Rect,
    bar: Rect,
}

#[test]
fn a_button_takes_the_mockups_height() {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        regular: Rect::NOTHING,
        with_icon: Rect::NOTHING,
        with_menu: Rect::NOTHING,
        large: Rect::NOTHING,
        in_bar: Rect::NOTHING,
        bar: Rect::NOTHING,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(600.0, 200.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                s.regular = ui
                    .add(Button::secondary(&s.look, copy(&s.l10n, "w-cancel")))
                    .rect;
                s.with_icon = ui
                    .add(
                        Button::secondary(&s.look, copy(&s.l10n, "w-open-other"))
                            .icon(Icon::Folder),
                    )
                    .rect;
                s.with_menu = ui
                    .add(Button::secondary(&s.look, copy(&s.l10n, "w-cancel")).opens_menu())
                    .rect;
                s.large = ui
                    .add(
                        Button::primary(&s.look, copy(&s.l10n, "w-open"))
                            .icon(Icon::FolderOpen)
                            .large(),
                    )
                    .rect;
                s.in_bar = ui
                    .add(
                        Button::secondary(&s.look, copy(&s.l10n, "w-fetch"))
                            .icon(Icon::ArrowSync)
                            .in_bar(),
                    )
                    .rect;
                s.bar = MessageBar::new(
                    &s.look,
                    &s.l10n,
                    MessageKind::Info,
                    copy(&s.l10n, "w-fetch-fonts"),
                )
                .primary_action(copy(&s.l10n, "w-fetch"))
                .show(ui)
                .response
                .rect;
            },
            state,
        );
    h.run();
    let s = h.state();
    // `.pbtn`: 12 × 1.2 of text, 5 above and below it and a border of 1.
    assert!((s.regular.height() - 26.4).abs() < 0.01, "{:?}", s.regular);
    // Its 14 point icon is lower than the line, so the button keeps the line's height.
    assert!(
        (s.with_icon.height() - 26.4).abs() < 0.01,
        "{:?}",
        s.with_icon
    );
    // The arrow of a button that opens a menu: 12 points after the text, as far off it as an icon
    // stands before it.
    assert!(
        (s.with_menu.width() - s.regular.width() - 17.0).abs() < 0.01,
        "{:?}",
        s.with_menu
    );
    assert_eq!(s.with_menu.height(), s.regular.height());
    // `.vw-openrow .pbtn`: its 16 point icon is higher than the 13 × 1.2 line, 6 above and below.
    assert!((s.large.height() - 30.0).abs() < 0.01, "{:?}", s.large);
    // `.msgbar .pbtn`: the same line, 1.8 above and below it and a border of 1, 20 points as
    // PowerPoint 16.114's message bar button.
    assert!((s.in_bar.height() - 20.0).abs() < 0.01, "{:?}", s.in_bar);
    // `.msgbar`: 3.5 above and below a button and a top line of 1, 28 points as PowerPoint
    // 16.114's message bar, on whole points, so a window laid out on whole points stays on them
    // under it.
    assert_eq!(s.bar.height(), 28.0, "{:?}", s.bar);
}

#[test]
fn a_failed_pages_button_stands_on_whole_points_on_a_page_half_a_point_down() {
    let mut look = Look::new();
    let l10n = common::localizer(Language::Korean);
    let app = common::app_fonts();
    let action = copy(&l10n, "w-fetch");
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(800.0, 600.0))
        .build_ui(move |ui| {
            if look.fonts().is_none() {
                look.set_fonts(ui.ctx(), &app, Language::Korean);
            }
            look.apply_once(ui.ctx());
            // A page centred in a space of an odd height: its middle is on a half point.
            let page = Rect::from_min_size(pos2(80.0, 40.5), vec2(640.0, 360.0));
            FailedPage::new(
                &look,
                copy(&l10n, "w-fetch-fonts"),
                copy(&l10n, "w-fetch-fonts"),
                page,
            )
            .action(action.clone())
            .show(ui);
        });
    h.run();
    let button = h
        .get_by_label(copy(&common::localizer(Language::Korean), "w-fetch").as_str())
        .rect();
    assert_eq!(button.top(), button.top().round(), "{button:?}");
}

/// A button whose text holds a title a document writes.
#[test]
fn a_button_held_to_a_width_cuts_its_text_and_says_it_whole_under_the_pointer() {
    const WIDEST: f32 = 48.0;
    struct Held {
        look: Look,
        app: Arc<AppFonts>,
        text: ScreenText,
        rects: [Rect; 2],
    }
    let l10n = common::localizer(Language::Korean);
    let state = Held {
        look: Look::new(),
        app: common::app_fonts(),
        text: copy(&l10n, "w-fetch-fonts"),
        rects: [Rect::NOTHING; 2],
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(600.0, 200.0))
        .build_ui_state(
            |ui, s: &mut Held| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let whole = Button::secondary(&s.look, s.text.clone()).in_row();
                let held = Button::secondary(&s.look, s.text.clone())
                    .in_row()
                    .at_most(WIDEST);
                assert!(held.size(ui).x <= WIDEST, "{:?}", held.size(ui));
                s.rects = [ui.add(whole).rect, ui.add(held).rect];
            },
            state,
        );
    h.run();
    let [whole, held] = h.state().rects;
    assert!(whole.width() > WIDEST, "{whole:?} needs no cut");
    assert!(held.width() <= WIDEST, "{held:?}");
    assert_eq!(whole.height(), held.height());
    let text = h.state().text.as_str().to_owned();
    // A screen reader reads both whole; the tip appears under the pointer alone.
    assert_eq!(h.query_all_by_label(&text).count(), 2);
    let told = |h: &Harness<'static, Held>| {
        h.query_all_by(|n| n.value().as_deref() == Some(text.as_str()))
            .count()
    };
    assert_eq!(told(&h), 0);
    h.input_mut()
        .events
        .push(Event::PointerMoved(held.center()));
    h.run_steps(30);
    assert_eq!(told(&h), 1, "the tip says the text whole");
}

/// The box of a value picked in another window stands among a dialog's fields as one of them: as
/// high and as wide as they are, its value where theirs stands after an icon, its arrow at its
/// end, and a value longer than the box cut inside it.
#[test]
fn a_button_drawn_as_a_field_is_one_of_the_dialogs_fields() {
    const WIDTH: f32 = 200.0;
    struct Picked {
        look: Look,
        app: Arc<AppFonts>,
        l10n: Localizer,
        text: String,
        rects: [Rect; 3],
    }
    let state = Picked {
        look: Look::new(),
        app: common::app_fonts(),
        l10n: common::localizer(Language::Korean),
        text: String::from("분기 보고.pdf"),
        rects: [Rect::NOTHING; 3],
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(600.0, 200.0))
        .build_ui_state(
            |ui, s: &mut Picked| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let (look, l10n) = (&s.look, &s.l10n);
                let picked = |value: &'static str, name: &'static str| {
                    Button::secondary(look, copy(l10n, value))
                        .icon(Icon::Folder)
                        .as_field(copy(l10n, name), WIDTH)
                };
                let name = copy(l10n, "w-pdf-file-name");
                s.rects = [
                    ui.add(TextField::new(look, &mut s.text, name, WIDTH).dialog())
                        .rect,
                    ui.add(picked("w-start-page", "w-open-at-start")).rect,
                    ui.add(picked("w-fetch-fonts", "w-notes-pane")).rect,
                ];
            },
            state,
        );
    h.run();
    let s = h.state();
    let [_, short, long] = s.rects;
    for rect in [short, long] {
        assert_eq!(rect.size(), vec2(WIDTH, 25.5), "{rect:?}");
    }
    let words = |id: &'static str| copy(&s.l10n, id).as_str().to_owned();
    let lines: Vec<(Rect, String)> = h
        .output()
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Text(t) => Some((t.visual_bounding_rect(), t.galley.rows[0].text().to_owned())),
            _ => None,
        })
        .collect();
    let drawn = |field: Rect| {
        lines
            .iter()
            .find(|(line, _)| field.contains(line.center()))
            .unwrap_or_else(|| panic!("nothing is written in {field:?}: {lines:?}"))
    };
    let (line, text) = drawn(short);
    assert_eq!(*text, words("w-start-page"));
    // 8 to the icon, 14 of it, and 6 to the value.
    assert!((line.left() - short.left() - 28.0).abs() < 1.5, "{line:?}");
    let (line, text) = drawn(long);
    assert!(text.ends_with('…'), "{text}");
    // The arrow, 12 wide, stands 8 before the end and 6 after the value.
    assert!(line.right() <= long.right() - 26.0, "{line:?} in {long:?}");
    // A screen reader reads what the value is before the value, and the value whole.
    for (name, value) in [
        ("w-open-at-start", "w-start-page"),
        ("w-notes-pane", "w-fetch-fonts"),
    ] {
        let read = format!("{}: {}", words(name), words(value));
        h.get_by_role_and_label(Role::Button, &read);
    }
}

/// A settings row's check box is the row's name, so its line is as high as another row's name;
/// a check box in a dialog and in a list keeps its own size.
#[test]
fn a_check_box_takes_the_text_size_of_the_place_it_stands_in() {
    struct Boxes {
        look: Look,
        app: Arc<AppFonts>,
        l10n: Localizer,
        on: bool,
    }
    let state = Boxes {
        look: Look::new(),
        app: common::app_fonts(),
        l10n: common::localizer(Language::Korean),
        on: true,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(600.0, 200.0))
        .build_ui_state(
            |ui, s: &mut Boxes| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let (look, l10n) = (&s.look, &s.l10n);
                ui.add(Checkbox::new(look, &mut s.on, copy(l10n, "w-pdf-hidden")));
                let name = copy(l10n, "w-pdf-hidden-setting");
                SettingRow::new(name).checkbox(ui, look, &mut s.on);
            },
            state,
        );
    h.run();
    let size = |id: &'static str| {
        let words = copy(&h.state().l10n, id).as_str().to_owned();
        h.output()
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(t) if t.galley.text() == words => {
                    Some(t.galley.job.sections[0].format.font_id.size)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("「{words}」 is not drawn"))
    };
    assert_eq!(size("w-pdf-hidden"), 12.0);
    assert_eq!(size("w-pdf-hidden-setting"), 13.0);
}
