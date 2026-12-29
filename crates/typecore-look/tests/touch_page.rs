//! An information page on a touch screen (viewer.md 「터치 치수」): the narrow layout's margin, the
//! path over the page as a target, the check box with its words, in a setting's row and alone, a
//! setting's value and its dots of colour, and the about card. A pointer window draws the same
//! page at the sizes of 「치수」.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{Color32, Pos2, Rect, Role, Shape, Theme, Ui, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use typecore_font::AppFonts;
use typecore_l10n::{Language, Localizer};
use typecore_look::Look;
use typecore_look::form::{Form, InputKind};
use typecore_look::widgets::page::info_page;
use typecore_look::widgets::{AboutCard, Checkbox, Crumb, Label, Logo, SettingRow, Swatches};

use common::copy;

/// A phone held upright, a tablet's half screen and a tablet held upright, in points.
const PHONE: Vec2 = vec2(393.0, 659.0);
const HALF_TABLET: Vec2 = vec2(590.0, 740.0);
const TABLET: Vec2 = vec2(834.0, 1100.0);

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    /// The room the page is given, and its content column in it.
    room: Rect,
    page: Rect,
    /// How often the path's first name was pressed.
    back: usize,
    /// A setting's check box and its row, and a check box alone, as a dialog has it.
    setting: bool,
    row: Rect,
    alone: bool,
    check: Rect,
    /// How wide a value that fills its place is told to be, and the row it stands in.
    value: f32,
    value_row: Rect,
    /// The row of colours, and the one pressed last.
    colours: Rect,
    colour: Option<usize>,
}

/// The dots of the row of colours, by name.
const COLOURS: [(Color32, &str); 3] = [
    (Color32::RED, "w-black"),
    (Color32::GREEN, "w-white"),
    (Color32::BLUE, "w-today"),
];

/// The about card's logo: a square of one colour.
const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#B7472A"/></svg>"##;

/// The page in a window `size` large used by `input`.
fn drawn(input: InputKind, size: Vec2) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        room: Rect::NOTHING,
        page: Rect::NOTHING,
        back: 0,
        setting: false,
        row: Rect::NOTHING,
        alone: false,
        check: Rect::NOTHING,
        value: 0.0,
        value_row: Rect::NOTHING,
        colours: Rect::NOTHING,
        colour: None,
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
                Form::of(input, size.x, size).store(ui.ctx());
                s.room = ui.max_rect();
                info_page(ui, |ui| {
                    let (look, l10n) = (&s.look, &s.l10n);
                    s.page = ui.max_rect();
                    let path = Crumb::new(look, copy(l10n, "w-settings"), copy(l10n, "w-find"));
                    s.back += usize::from(path.show(ui));
                    s.row = SettingRow::new(copy(l10n, "w-language-row"))
                        .description(copy(l10n, "w-language-description"))
                        .checkbox(ui, look, &mut s.setting)
                        .rect;
                    let (row, width) =
                        SettingRow::new(copy(l10n, "w-open-at-start")).show(ui, |ui| {
                            let width = SettingRow::value_width(ui);
                            ui.add(Label::new(copy(l10n, "w-start-page")));
                            width
                        });
                    (s.value_row, s.value) = (row.rect, width);
                    let dots = COLOURS.map(|(colour, name)| (colour, copy(l10n, name)));
                    let above = ui.cursor().min;
                    let picked = SettingRow::new(copy(l10n, "w-find"))
                        .swatches(ui, Swatches::new(&dots, s.colour));
                    s.colour = picked.or(s.colour);
                    let below = pos2(ui.max_rect().right(), ui.cursor().top());
                    s.colours = Rect::from_min_max(above, below);
                    ui.add_space(20.0);
                    let name = copy(l10n, "w-pdf-hidden");
                    s.check = ui.add(Checkbox::new(look, &mut s.alone, name)).rect;
                    ui.add_space(20.0);
                    let logo = Logo::new(LOGO, copy(l10n, "w-about"), 112.0);
                    let version = copy(l10n, "w-status-ready");
                    AboutCard::new(logo, "TypeSlides", version, Vec::new()).show(ui, |_| {});
                });
            },
            state,
        );
    h.run();
    h
}

/// The words drawn and where each stands.
fn drawn_words(h: &Harness<'_, State>) -> Vec<(String, Rect)> {
    let texts = h.output().shapes.iter().filter_map(|s| match &s.shape {
        Shape::Text(t) => {
            let place = Rect::from_min_size(t.pos, t.galley.size());
            Some((t.galley.text().to_owned(), place))
        }
        _ => None,
    });
    texts.collect()
}

/// Where the line `id` is drawn.
fn words(h: &Harness<'_, State>, id: &'static str) -> Rect {
    let text = copy(&h.state().l10n, id);
    let found = drawn_words(h).into_iter().find(|(t, _)| t == text.as_str());
    found
        .unwrap_or_else(|| panic!("「{}」 is not drawn", text.as_str()))
        .1
}

/// Where the words in `row` stand, all of them.
fn words_in(h: &Harness<'_, State>, row: Rect) -> Rect {
    let within = drawn_words(h)
        .into_iter()
        .filter(|(_, place)| row.contains_rect(*place));
    within.fold(Rect::NOTHING, |all, (_, place)| all.union(place))
}

/// The empty box of the check box standing in `within`.
fn square(h: &Harness<'_, State>, within: Rect) -> Rect {
    let found = h.output().shapes.iter().find_map(|s| match &s.shape {
        Shape::Rect(r)
            if within.contains_rect(r.rect)
                && (10.0..30.0).contains(&r.rect.width())
                && (r.rect.width() - r.rect.height()).abs() < 0.1 =>
        {
            Some(r.rect)
        }
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no box in {within:?}"))
}

/// Where the path's first name takes a press.
fn way_back(h: &Harness<'_, State>) -> Rect {
    let name = copy(&h.state().l10n, "w-settings");
    h.get_all_by_label(name.as_str())
        .find(|n| n.accesskit_node().role() == Role::Link)
        .expect("the path's first name")
        .rect()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

fn press(h: &mut Harness<'_, State>, at: Pos2) {
    h.hover_at(at);
    h.drag_at(at);
    h.run();
    h.drop_at(at);
    h.run();
}

#[test]
fn a_narrow_page_keeps_a_narrow_windows_margin_at_its_sides() {
    let (narrow, wide) = ((16.0, 12.0, 24.0), (40.0, 30.0, 30.0));
    for (input, size, (side, top, bottom)) in [
        (InputKind::Touch, PHONE, narrow),
        (InputKind::Touch, HALF_TABLET, narrow),
        (InputKind::Touch, TABLET, wide),
        (InputKind::Pointer, HALF_TABLET, wide),
    ] {
        let h = drawn(input, size);
        let (page, room) = (h.state().page, h.state().room);
        let kept = [
            page.left() - room.left(),
            room.right() - page.right(),
            page.top() - room.top(),
            room.bottom() - page.bottom(),
        ];
        assert_eq!(kept, [side, side, top, bottom], "{input:?} {size:?}");
    }
}

#[test]
fn the_name_that_leads_back_is_a_target_on_a_touch_screen() {
    for size in [PHONE, HALF_TABLET, TABLET] {
        let mut h = drawn(InputKind::Touch, size);
        let target = way_back(&h);
        assert!(
            target.width() >= 44.0 && target.height() >= 44.0,
            "{target:?}"
        );
        let name = words(&h, "w-settings");
        assert!(
            close(name.center().y, target.center().y),
            "{name:?} in {target:?}"
        );
        for at in [
            target.left_top() + vec2(1.0, 1.0),
            target.right_bottom() - vec2(1.0, 1.0),
        ] {
            let before = h.state().back;
            press(&mut h, at);
            assert_eq!(h.state().back, before + 1, "{at:?} in {target:?}");
        }
    }
    let h = drawn(InputKind::Pointer, TABLET);
    let (target, name) = (way_back(&h), words(&h, "w-settings"));
    assert!(
        close(target.width(), name.width()) && close(target.height(), name.height()),
        "a pointer's target is its words: {target:?} and {name:?}"
    );
}

/// The frames' check box: 20 in the middle of a column 44 wide, the words 24 after the column, the
/// row as high as its words with 11 above and below and the line over them. Alone, 10 before its
/// words.
#[test]
fn a_touch_screens_check_box_stands_as_its_frames_draw_it() {
    for size in [PHONE, HALF_TABLET, TABLET] {
        let mut h = drawn(InputKind::Touch, size);
        let (row, alone) = (h.state().row, h.state().check);
        let page = h.state().page;
        assert!(close(row.left(), page.left()) && close(row.right(), page.right()));
        let (label, text) = (words(&h, "w-language-row"), words_in(&h, row));
        assert!(
            text.height() > label.height() * 1.5,
            "{text:?} has its description"
        );
        assert!(
            close(row.height(), text.height() + 22.0),
            "{row:?} around {text:?}"
        );
        let mark = square(&h, row);
        assert_eq!(mark.size(), vec2(20.0, 20.0));
        assert!(
            close(mark.left(), page.left() + 12.0),
            "{mark:?} in {page:?}"
        );
        assert!(
            close(mark.center().y, text.center().y),
            "{mark:?} beside {text:?}"
        );
        assert!(
            close(label.left(), page.left() + 68.0),
            "{label:?} in {page:?}"
        );
        let (mark, label) = (square(&h, alone), words(&h, "w-pdf-hidden"));
        assert_eq!(mark.size(), vec2(20.0, 20.0));
        assert!(close(alone.height(), 44.0), "{alone:?}");
        assert!(
            close(label.left(), mark.right() + 10.0),
            "{label:?} after {mark:?}"
        );
        assert!(
            close(mark.center().y, label.center().y),
            "{mark:?} beside {label:?}"
        );
        // The whole row takes the press, from its first point to its last.
        press(&mut h, row.right_bottom() - vec2(1.0, 1.0));
        assert!(h.state().setting, "a press at the row's end sets it");
        press(&mut h, pos2(row.left() + 1.0, row.top() + 1.0));
        assert!(!h.state().setting, "and one at its beginning clears it");
    }
}

#[test]
fn a_pointers_check_box_keeps_the_sizes_of_its_table() {
    for size in [HALF_TABLET, TABLET] {
        let h = drawn(InputKind::Pointer, size);
        let page = h.state().page;
        let (row, alone) = (h.state().row, h.state().check);
        for (row, id) in [(row, "w-language-row"), (alone, "w-pdf-hidden")] {
            let (mark, label) = (square(&h, row.expand(1.0)), words(&h, id));
            assert_eq!(mark.size(), vec2(13.0, 13.0));
            assert!(close(mark.left(), page.left()), "{mark:?} in {page:?}");
            assert!(
                close(label.left(), page.left() + 18.0),
                "{label:?} in {page:?}"
            );
            assert!(
                close(mark.center().y, label.center().y),
                "{mark:?} beside {label:?}"
            );
        }
        assert!(close(alone.height(), 22.0), "{alone:?}");
    }
}

/// A value that fills its place has the column of 280 beside the words, and the whole row where it
/// stands under them.
#[test]
fn a_value_under_its_words_is_as_wide_as_its_row() {
    for (input, size, narrow) in [
        (InputKind::Touch, PHONE, true),
        (InputKind::Touch, HALF_TABLET, true),
        (InputKind::Touch, TABLET, false),
        (InputKind::Pointer, HALF_TABLET, false),
    ] {
        let h = drawn(input, size);
        let s = h.state();
        let wanted = if narrow { s.page.width() } else { 280.0 };
        assert!(close(s.value, wanted), "{input:?} {size:?}: {}", s.value);
    }
}

/// The space over a row's words and under its value: 11, and on a touch screen the line over the
/// row besides.
#[test]
fn the_line_over_a_touch_row_stands_outside_its_padding() {
    for (input, size, line) in [
        (InputKind::Touch, TABLET, 1.0),
        (InputKind::Pointer, TABLET, 0.0),
        (InputKind::Pointer, HALF_TABLET, 0.0),
    ] {
        let h = drawn(input, size);
        let row = h.state().value_row;
        let words = words(&h, "w-open-at-start");
        assert!(
            close(row.height(), words.height() + 22.0 + line),
            "{input:?} {size:?}: {row:?} around {words:?}"
        );
        assert!(
            close(words.top(), row.top() + 11.0 + line),
            "{input:?} {size:?}: {words:?} in {row:?}"
        );
    }
}

/// Where each dot of the row of colours takes a press, and the disc in it.
fn dots(h: &Harness<'_, State>) -> [(Rect, Rect); 3] {
    COLOURS.map(|(colour, name)| {
        let name = copy(&h.state().l10n, name);
        let target = h
            .get_by_role_and_label(Role::RadioButton, name.as_str())
            .rect();
        let disc = h.output().shapes.iter().find_map(|s| match &s.shape {
            Shape::Circle(c) if c.fill == colour => Some(Rect::from_center_size(
                c.center,
                Vec2::splat(2.0 * c.radius),
            )),
            _ => None,
        });
        (target, disc.expect("the dot is drawn"))
    })
}

/// A finger presses a dot in a target around it, up to the middle between two of them; the row
/// is as high as the dots.
#[test]
fn a_dot_of_colour_takes_the_press_of_a_finger_around_it() {
    for (size, stacked) in [(PHONE, true), (HALF_TABLET, true), (TABLET, false)] {
        let mut h = drawn(InputKind::Touch, size);
        let row = h.state().colours;
        let words = words_in(&h, row).height();
        let high = match stacked {
            true => words + 6.0 + 20.0,
            false => words.max(20.0),
        };
        assert!(
            close(row.height(), 1.0 + 11.0 + high + 11.0),
            "{size:?}: {row:?} around words {words} high"
        );
        let found = dots(&h);
        for (at, (target, disc)) in found.into_iter().enumerate() {
            assert_eq!(disc.size(), vec2(20.0, 20.0));
            let ends = [
                disc.left() - target.left(),
                target.right() - disc.right(),
                disc.top() - target.top(),
                target.bottom() - disc.bottom(),
            ];
            let beside = |end: bool| if end { 12.0 } else { 4.0 };
            let wanted = [beside(at == 0), beside(at == 2), 12.0, 12.0];
            assert!(
                ends.iter().zip(wanted).all(|(a, b)| close(*a, b)),
                "{size:?}: {target:?} around {disc:?}"
            );
            for corner in [
                target.left_top() + vec2(1.0, 1.0),
                target.right_bottom() - vec2(1.0, 1.0),
            ] {
                h.state_mut().colour = None;
                press(&mut h, corner);
                assert_eq!(
                    h.state().colour,
                    Some(at),
                    "{size:?}: a press at {corner:?}"
                );
            }
        }
    }
    let h = drawn(InputKind::Pointer, TABLET);
    for (target, disc) in dots(&h) {
        assert_eq!(target, disc, "a pointer presses the disc itself");
    }
}

/// On a phone the about card's words begin 12 under its logo; elsewhere they stand 28 beside it.
#[test]
fn a_phones_about_card_begins_its_words_under_the_logo() {
    for (input, size, phone) in [
        (InputKind::Touch, PHONE, true),
        (InputKind::Touch, HALF_TABLET, false),
        (InputKind::Touch, TABLET, false),
        (InputKind::Pointer, TABLET, false),
    ] {
        let h = drawn(input, size);
        let name = copy(&h.state().l10n, "w-about");
        let logo = h.get_by_role_and_label(Role::Image, name.as_str()).rect();
        assert_eq!(logo.size(), vec2(112.0, 112.0));
        let name = drawn_words(&h)
            .into_iter()
            .find_map(|(text, place)| (text == "TypeSlides").then_some(place))
            .expect("the app's name");
        // The name stands 6 under the top of its column.
        let wanted = match phone {
            true => logo.left_bottom() + vec2(0.0, 12.0 + 6.0),
            false => logo.right_top() + vec2(28.0, 6.0),
        };
        assert!(
            close(name.left(), wanted.x) && close(name.top(), wanted.y),
            "{input:?} {size:?}: {name:?} by {logo:?}"
        );
    }
}
