//! The chrome of a window behind another (viewer.md 「색」 「뒤에 있는 창의 크롬」): its ground is the
//! palette's of a window behind, what stands on it is faded, and what PowerPoint 16.114 leaves at its
//! strength there (measured) is left: a field's ground, a list field's words, a button's ground that is
//! on. The parts that are no chrome are drawn alike in both.
#![cfg(not(target_arch = "wasm32"))]

use egui::epaint::ClippedShape;
use egui::{Color32, Context, RawInput, Rect, Shape, Theme, Ui, pos2, vec2};
use typecore_l10n::Language;
use typecore_look::front;
use typecore_look::keys;
use typecore_look::palette::Palette;
use typecore_look::tokens::behind;
use typecore_look::widgets::{Dropdown, Edge, Surface, TextField, ToolbarButton, WindowLayout};
use typecore_look::{Icon, Look};

use crate::common;

const SCREEN: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 300.0));
/// Colours nothing of the look paints, one for each place a test paints in.
const ON_CHROME: Color32 = Color32::from_rgb(1, 2, 3);
const KEPT: Color32 = Color32::from_rgb(4, 5, 6);
const AFTER: Color32 = Color32::from_rgb(7, 8, 9);
const IN_BODY: Color32 = Color32::from_rgb(10, 11, 12);

/// What a shell says of the window it draws.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Told {
    /// A page in a browser, an embed: nothing.
    Nothing,
    /// The window has the keyboard, or another window has it.
    Focused(bool),
}

/// The shapes of one frame of a window in `theme` that draws `chrome` in a bar on the chrome and `body`
/// under it.
fn frame(
    ctx: &Context,
    theme: Theme,
    told: Told,
    mut chrome: impl FnMut(&mut Ui),
    mut body: impl FnMut(&mut Ui),
) -> Vec<Shape> {
    ctx.set_theme(theme);
    let input = RawInput {
        screen_rect: Some(SCREEN),
        focused: told == Told::Focused(true),
        ..RawInput::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        if told != Told::Nothing {
            front::follow(ui.ctx());
        }
        let mut layout = WindowLayout::new(ui, "front");
        layout.bar(Edge::Top, Surface::Chrome, &mut chrome);
        layout.body(Surface::Panel, &mut body);
    });
    out.textures_delta.clear();
    out.shapes
        .into_iter()
        .map(|ClippedShape { shape, .. }| shape)
        .collect()
}

/// The colours of the filled rectangles among `shapes`, in the order they were painted.
fn fills(shapes: &[Shape]) -> Vec<Color32> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(r) if r.fill != Color32::TRANSPARENT => Some(r.fill),
            _ => None,
        })
        .collect()
}

/// Paints one mark in each way the chrome is painted in.
fn marks(ui: &mut Ui) {
    let at = Rect::from_min_size(pos2(4.0, 4.0), vec2(4.0, 4.0));
    ui.painter().rect_filled(at, 0, ON_CHROME);
    front::ground(ui).rect_filled(at, 0, KEPT);
    front::whole(ui, |ui| ui.painter().rect_filled(at, 0, KEPT));
    ui.painter().rect_filled(at, 0, AFTER);
}

fn in_body(ui: &mut Ui) {
    let at = Rect::from_min_size(pos2(4.0, 104.0), vec2(4.0, 4.0));
    ui.painter().rect_filled(at, 0, IN_BODY);
}

#[test]
fn the_chrome_of_a_window_behind_has_its_own_ground_and_fades_what_stands_on_it() {
    for theme in [Theme::Light, Theme::Dark] {
        for (told, palette, share) in [
            (Told::Nothing, Palette::of(theme), 1.0),
            (Told::Focused(true), Palette::of(theme), 1.0),
            (
                Told::Focused(false),
                Palette::behind(theme),
                behind::OPACITY,
            ),
        ] {
            let drawn = fills(&frame(&Context::default(), theme, told, marks, in_body));
            for (what, color) in [
                ("the ground", palette.chrome),
                ("what stands on it", ON_CHROME.gamma_multiply(share)),
                (
                    "what is painted after a part kept",
                    AFTER.gamma_multiply(share),
                ),
                ("the body's ground", Palette::of(theme).panel),
                ("what the body draws", IN_BODY),
            ] {
                assert!(
                    drawn.contains(&color),
                    "{theme:?}, {told:?}: {what} is not {color:?} among {drawn:?}"
                );
            }
            let kept = drawn.iter().filter(|c| **c == KEPT).count();
            assert_eq!(
                kept, 2,
                "{theme:?}, {told:?}: what is kept is at its strength"
            );
        }
    }
}

#[test]
fn a_window_that_comes_to_the_front_draws_its_chrome_so_from_that_frame_on() {
    let ctx = Context::default();
    let ground = |told| {
        let shapes = frame(&ctx, Theme::Light, told, marks, in_body);
        let drawn = fills(&shapes);
        [Palette::of(Theme::Light), Palette::behind(Theme::Light)]
            .map(|palette| drawn.contains(&palette.chrome))
    };
    assert_eq!(ground(Told::Focused(false)), [false, true]);
    assert_eq!(ground(Told::Focused(true)), [true, false]);
    assert_eq!(ground(Told::Focused(false)), [false, true]);
}

/// A list field's ground and words and a text field's ground keep their strength in a window behind,
/// their borders, a text field's words and a button's name do not; a button that is on keeps its ground.
#[test]
fn a_field_and_a_button_on_the_chrome_keep_what_powerpoint_keeps() {
    let look = Look::new();
    let l10n = common::localizer(Language::Korean);
    let p = Palette::of(Theme::Light);
    let mut typed = String::from("1.02 cm");
    let ctx = Context::default();
    look.apply(&ctx);
    let mut draw = |told| {
        let chrome = |ui: &mut Ui| {
            let name = || l10n.text(keys::LOOK_START_TITLE);
            Dropdown::new(&look, name(), vec![(0, name())], 0, 160.0).show(ui);
            ui.add(TextField::new(&look, &mut typed, name(), 120.0));
            ui.add(ToolbarButton::new(&look, Icon::FolderOpen, name()).on(true));
        };
        frame(&ctx, Theme::Light, told, chrome, |_| {})
    };
    for (told, share) in [
        (Told::Focused(true), 1.0),
        (Told::Focused(false), behind::OPACITY),
    ] {
        let shapes = draw(told);
        let drawn = fills(&shapes);
        let grounds = drawn.iter().filter(|c| **c == p.panel).count();
        assert!(grounds >= 2, "{told:?}: the two fields' grounds: {drawn:?}");
        assert!(
            drawn.contains(&p.on),
            "{told:?}: the ground of a button that is on"
        );
        let borders: Vec<Color32> = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect(r) if r.stroke.width > 0.0 => Some(r.stroke.color),
                _ => None,
            })
            .collect();
        assert_eq!(
            borders,
            [p.field_border.gamma_multiply(share); 2],
            "{told:?}: the two fields' borders"
        );
        let words: Vec<Color32> = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(t) => Some(t.fallback_color),
                _ => None,
            })
            .collect();
        assert_eq!(
            words,
            [
                p.ink,
                p.ink.gamma_multiply(share),
                p.ink.gamma_multiply(share)
            ],
            "{told:?}: the list field's words, the text field's, the button's name"
        );
    }
}
