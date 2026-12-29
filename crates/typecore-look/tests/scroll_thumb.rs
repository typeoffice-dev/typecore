//! A scroll area's thumb stays drawn at rest in the palette's thumb colour, as wide and as far
//! from the edge as the tokens set (PowerPoint 16.114's 도형 서식 pane, measured). On a touch
//! screen the content is pushed (viewer.md 「포인터 없이」): the thumb is drawn while it moves and
//! takes no press.

use std::sync::Arc;

use egui::{
    Context, Event, Modifiers, PointerButton, Pos2, Rect, ScrollArea, Sense, Shape, Theme,
    TouchDeviceId, TouchId, TouchPhase, Ui, pos2, vec2,
};
use egui_kittest::Harness;
use typecore_look::Look;
use typecore_look::palette::Palette;
use typecore_look::style::{scroll_style, set_scroll_style, touch_scroll_style};
use typecore_look::tokens::scroll;

#[test]
fn the_thumb_at_rest_lays_the_ink_over_the_panel_as_the_thumb_colour() {
    for theme in [Theme::Light, Theme::Dark] {
        let p = Palette::of(theme);
        let s = scroll_style(theme);
        assert!(s.floating, "{theme:?}: the thumb floats over the content");
        assert!(
            s.dormant_handle_opacity > 0.0,
            "{theme:?}: the thumb shows at rest"
        );
        assert_eq!(s.bar_width, scroll::WIDTH);
        assert_eq!(s.floating_width, scroll::WIDTH);
        assert_eq!(s.bar_outer_margin, scroll::MARGIN);
        assert!(s.interact_handle_opacity >= s.dormant_handle_opacity);
        let a = s.dormant_handle_opacity;
        for (ink, panel, thumb) in [
            (p.ink.r(), p.panel.r(), p.pane_scroll_thumb.r()),
            (p.ink.g(), p.panel.g(), p.pane_scroll_thumb.g()),
            (p.ink.b(), p.panel.b(), p.pane_scroll_thumb.b()),
        ] {
            let drawn = f32::from(panel) + a * (f32::from(ink) - f32::from(panel));
            assert!(
                (drawn - f32::from(thumb)).abs() <= 1.5,
                "{theme:?}: the thumb is drawn {drawn}, the palette holds {thumb}"
            );
        }
    }
}

/// The pane's thumb is its own value: PowerPoint 16.114's 도형 서식 pane draws it 9E9E9E on the
/// dark panel (measured), while a zoomed page's thumb keeps the slide area's value.
#[test]
fn the_pane_thumb_is_measured_apart_from_the_slide_areas() {
    let dark = Palette::of(Theme::Dark);
    assert_eq!(
        dark.pane_scroll_thumb,
        egui::Color32::from_rgb(0x9E, 0x9E, 0x9E)
    );
    assert_ne!(dark.pane_scroll_thumb, dark.scroll_thumb);
    let light = Palette::of(Theme::Light);
    assert_eq!(light.pane_scroll_thumb, light.scroll_thumb);
}

/// How the list of the tests below scrolls: a pointer drags its bar, or a finger pushes it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Pointer,
    Finger { pushed: bool },
}

/// A list higher than its window, each row as wide as the window and a control.
struct List {
    look: Look,
    by: By,
    area: Rect,
    offset: f32,
    pressed: Option<usize>,
}

const ROW: f32 = 44.0;

fn list(by: By) -> Harness<'static, List> {
    let state = List {
        look: Look::new(),
        by,
        area: Rect::NOTHING,
        offset: 0.0,
        pressed: None,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(240.0, 240.0))
        .build_ui_state(
            |ui: &mut Ui, s: &mut List| {
                s.look.apply_once(ui.ctx());
                set_scroll_style(ui.ctx(), |theme| match s.by {
                    By::Pointer => scroll_style(theme),
                    By::Finger { pushed } => touch_scroll_style(theme, pushed),
                });
                ui.reset_style();
                let scrolled = ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for row in 0..20 {
                        let size = vec2(ui.available_width(), ROW);
                        if ui.allocate_exact_size(size, Sense::click()).1.clicked() {
                            s.pressed = Some(row);
                        }
                    }
                });
                (s.area, s.offset) = (scrolled.inner_rect, scrolled.state.clamped_offset().y);
            },
            state,
        );
    h.run();
    if by != By::Pointer {
        // egui lets a finger push a list once it has seen one.
        let first = pos2(60.0, 60.0);
        finger(&mut h, first, TouchPhase::Start);
        finger(&mut h, first, TouchPhase::End);
        h.run();
        h.state_mut().pressed = None;
    }
    h
}

/// One finger at `at`, as a host reports it: the touch and the pointer egui makes of it, which is
/// gone once the finger is lifted.
fn finger(h: &mut Harness<'_, List>, at: Pos2, phase: TouchPhase) {
    let events = &mut h.input_mut().events;
    events.push(Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(1),
        phase,
        pos: at,
        force: None,
    });
    if phase != TouchPhase::End {
        events.push(Event::PointerMoved(at));
    }
    if matches!(phase, TouchPhase::Start | TouchPhase::End) {
        events.push(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: phase == TouchPhase::Start,
            modifiers: Modifiers::NONE,
        });
    }
    if phase == TouchPhase::End {
        events.push(Event::PointerGone);
    }
}

/// The thumb, where one is drawn that is not wholly transparent.
fn thumb(h: &Harness<'_, List>) -> Option<Rect> {
    h.output().shapes.iter().find_map(|s| match &s.shape {
        Shape::Rect(r) if (r.rect.width() - scroll::WIDTH).abs() < 0.1 && r.fill.a() > 0 => {
            Some(r.rect)
        }
        _ => None,
    })
}

/// A place in the middle of the bar beside the row `row` of the list at rest.
fn on_the_bar(h: &Harness<'_, List>, row: usize) -> Pos2 {
    let area = h.state().area;
    let across = area.right() - scroll::MARGIN - scroll::WIDTH / 2.0;
    pos2(across, area.top() + (row as f32 + 0.5) * ROW)
}

#[test]
fn a_finger_presses_the_control_under_a_bar_and_a_pointer_the_bar() {
    for pushed in [false, true] {
        for right in [-4.0_f32, 0.0, 4.0, 8.0] {
            let mut h = list(By::Finger { pushed });
            let at = on_the_bar(&h, 4) + vec2(right, 0.0);
            finger(&mut h, at, TouchPhase::Start);
            h.step();
            finger(&mut h, at, TouchPhase::End);
            h.run();
            let s = h.state();
            assert_eq!((s.pressed, s.offset), (Some(4), 0.0), "{pushed} at {at:?}");
        }
    }
    let mut h = list(By::Pointer);
    let at = on_the_bar(&h, 4);
    h.hover_at(at);
    h.drag_at(at);
    h.run();
    h.drop_at(at);
    h.run();
    let s = h.state();
    assert_eq!(s.pressed, None);
    assert!(s.offset > ROW, "the bar takes the pointer: {}", s.offset);
}

/// The content follows a finger that begins on the bar's place as one that begins beside it.
#[test]
fn a_push_that_begins_on_the_bar_moves_the_content_with_the_finger() {
    for aside in [0.0, 60.0] {
        let mut h = list(By::Finger { pushed: true });
        let from = on_the_bar(&h, 4) - vec2(aside, 0.0);
        finger(&mut h, from, TouchPhase::Start);
        h.step();
        for step in 1..=5 {
            finger(
                &mut h,
                from - vec2(0.0, 12.0 * step as f32),
                TouchPhase::Move,
            );
            h.step();
        }
        let offset = h.state().offset;
        assert!(
            (offset - 60.0).abs() < 1.0,
            "{aside} beside the bar: {offset}"
        );
    }
}

#[test]
fn a_bar_is_drawn_while_a_finger_pushes_the_content() {
    let mut h = list(By::Finger { pushed: false });
    assert_eq!(thumb(&h), None, "at rest");
    let from = on_the_bar(&h, 4) - vec2(60.0, 0.0);
    finger(&mut h, from, TouchPhase::Start);
    h.run_steps(20);
    assert_eq!(thumb(&h), None, "under a finger that rests");
    // The app says so once the finger moved further than a press may.
    h.state_mut().by = By::Finger { pushed: true };
    finger(&mut h, from - vec2(0.0, 24.0), TouchPhase::Move);
    h.step();
    h.step();
    let area = h.state().area;
    let drawn = thumb(&h).expect("the thumb of a list that is pushed");
    assert!(
        (area.right() - drawn.right() - scroll::MARGIN).abs() < 0.6,
        "{drawn:?} in {area:?}"
    );
    finger(&mut h, from - vec2(0.0, 24.0), TouchPhase::End);
    h.run();
    assert_eq!(thumb(&h), None, "at rest again");

    // A pointer's list draws it at rest, over the same edge.
    let mut h = list(By::Pointer);
    let rest = thumb(&h).expect("the thumb of a list at rest");
    assert_eq!(rest.x_range(), drawn.x_range());
    // A list that goes over to the pointer has it again.
    h = list(By::Finger { pushed: false });
    h.state_mut().by = By::Pointer;
    h.run();
    assert_eq!(thumb(&h), Some(rest));
}

/// The two themes of a context scroll alike, and a pointer's styles stay the look's own.
#[test]
fn a_pointers_context_shares_the_styles_of_its_look() {
    let ctx = Context::default();
    let look = Look::new();
    look.apply(&ctx);
    set_scroll_style(&ctx, scroll_style);
    for theme in [Theme::Light, Theme::Dark] {
        let shared = Arc::ptr_eq(&ctx.style_of(theme), look.style(theme));
        assert!(shared, "nothing is written where nothing changes");
    }
    set_scroll_style(&ctx, |theme| touch_scroll_style(theme, false));
    for theme in [Theme::Light, Theme::Dark] {
        let style = ctx.style_of(theme);
        assert_eq!(style.spacing.scroll, touch_scroll_style(theme, false));
        assert_eq!(look.style(theme).spacing.scroll, scroll_style(theme));
    }
    set_scroll_style(&ctx, scroll_style);
    for theme in [Theme::Light, Theme::Dark] {
        assert_eq!(ctx.style_of(theme).spacing.scroll, scroll_style(theme));
    }
}
