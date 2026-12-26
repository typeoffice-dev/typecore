//! The keyboard's step from pane to pane (F6, ⇧F6): each pane is given the keyboard in the
//! order asked for, by the widget that held it there last, and one that takes none is passed
//! over.
#![cfg(not(target_arch = "wasm32"))]

use egui::{Context, Id, RawInput, Rect, Sense, Ui, pos2, vec2};
use typecore_look::widgets::{Edge, PaneStep, Panes, Surface, WindowLayout, stands_for_pane};

const SCREEN: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pane {
    List,
    Page,
    Notes,
    Side,
}

const ORDER: [Pane; 4] = [Pane::List, Pane::Page, Pane::Notes, Pane::Side];

struct Window {
    ctx: Context,
    panes: Panes<Pane>,
    /// Whether the pane at the right is drawn.
    side: bool,
    /// The row of the list that is chosen.
    chosen: Option<&'static str>,
    /// The pane the keys go to while no widget holds the keyboard.
    free: Option<Pane>,
}

/// A widget that takes the keyboard, or one that does not.
fn part(ui: &mut Ui, name: &str, takes: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(60.0, 20.0), Sense::hover());
    let sense = match takes {
        true => Sense::click(),
        false => Sense::hover(),
    };
    ui.interact(rect, Id::unique(name), sense);
}

impl Window {
    fn new() -> Window {
        Window {
            ctx: Context::default(),
            panes: Panes::default(),
            side: true,
            chosen: None,
            free: None,
        }
    }

    /// One frame of the window: a list of two rows at the left, notes that take no keyboard
    /// under the page, a pane at the right and the page, then `step` when the key was pressed.
    fn frame(&mut self, step: Option<PaneStep>) -> Option<Pane> {
        let input = RawInput {
            screen_rect: Some(SCREEN),
            ..RawInput::default()
        };
        let Window {
            ctx,
            panes,
            side,
            chosen,
            free,
        } = self;
        let mut answer = None;
        let mut output = ctx.run_ui(input, |ui| {
            panes.begin();
            let mut layout = WindowLayout::new(ui, "panes");
            layout.pane(Edge::Bottom, 80.0, Surface::Pane, |ui| {
                part(ui, "notes", false)
            });
            panes.drawn(Pane::Notes, layout.last_part());
            layout.pane(Edge::Left, 150.0, Surface::Panel, |ui| {
                part(ui, "first", true);
                part(ui, "second", true);
                if let Some(chosen) = *chosen {
                    stands_for_pane(ui.ctx(), Id::unique(chosen));
                }
            });
            panes.drawn(Pane::List, layout.last_part());
            if *side {
                layout.pane(Edge::Right, 200.0, Surface::Panel, |ui| {
                    part(ui, "side", true)
                });
                panes.drawn(Pane::Side, layout.last_part());
            }
            layout.body(Surface::Workspace, |ui| {
                panes.drawn(Pane::Page, (ui.layer_id(), ui.max_rect()));
                part(ui, "page", true);
            });
            answer = match step {
                Some(step) => panes.step(ui.ctx(), &ORDER, step, *free),
                None => panes.follow(ui.ctx()),
            };
        });
        // No painter takes the frame's textures here.
        output.textures_delta.clear();
        answer
    }

    fn holds(&self, name: &str) -> bool {
        self.ctx.memory(|m| m.focused()) == Some(Id::unique(name))
    }
}

#[test]
fn a_step_goes_round_the_panes_that_take_the_keyboard() {
    let mut w = Window::new();
    w.frame(None);
    for (pane, name) in [
        (Pane::List, "first"),
        (Pane::Page, "page"),
        (Pane::Side, "side"),
        (Pane::List, "first"),
    ] {
        assert_eq!(w.frame(Some(PaneStep::Next)), Some(pane));
        assert!(w.holds(name), "{name}");
        assert_eq!(w.frame(None), Some(pane), "the pane keeps the keyboard");
    }
    assert_eq!(w.frame(Some(PaneStep::Previous)), Some(Pane::Side));
    assert_eq!(w.frame(Some(PaneStep::Previous)), Some(Pane::Page));
}

#[test]
fn a_pane_gives_the_keyboard_to_the_widget_that_held_it_last() {
    let mut w = Window::new();
    w.frame(None);
    w.ctx.memory_mut(|m| m.request_focus(Id::unique("second")));
    assert_eq!(w.frame(None), Some(Pane::List));
    assert_eq!(w.frame(Some(PaneStep::Next)), Some(Pane::Page));
    assert_eq!(w.frame(Some(PaneStep::Previous)), Some(Pane::List));
    assert!(w.holds("second"));
}

#[test]
fn a_pane_gives_the_keyboard_to_the_row_chosen_in_it() {
    let mut w = Window::new();
    w.chosen = Some("second");
    w.frame(None);
    assert_eq!(w.frame(Some(PaneStep::Next)), Some(Pane::List));
    assert!(w.holds("second"));
    w.frame(Some(PaneStep::Next));
    w.chosen = Some("first");
    w.frame(None);
    assert_eq!(w.frame(Some(PaneStep::Previous)), Some(Pane::List));
    assert!(w.holds("first"), "the row chosen since");
    w.ctx.memory_mut(|m| m.request_focus(Id::unique("second")));
    w.frame(None);
    w.frame(Some(PaneStep::Next));
    assert_eq!(w.frame(Some(PaneStep::Previous)), Some(Pane::List));
    assert!(w.holds("second"), "held last, chosen by nothing");
}

#[test]
fn the_keyboard_follows_the_row_chosen() {
    let mut w = Window::new();
    w.chosen = Some("second");
    w.frame(None);
    w.frame(Some(PaneStep::Next));
    w.frame(None);
    assert_eq!(
        w.panes.standing_holder(Pane::List),
        Some(Id::unique("second"))
    );
    w.chosen = Some("first");
    assert_eq!(w.frame(None), Some(Pane::List));
    assert!(w.holds("first"));
    // A widget chosen by nothing keeps the keyboard.
    w.frame(Some(PaneStep::Next));
    w.chosen = Some("second");
    w.frame(None);
    assert!(w.holds("page"));
}

#[test]
fn a_step_starts_from_the_pane_the_keys_go_to_when_no_widget_holds_them() {
    let mut w = Window::new();
    w.free = Some(Pane::Page);
    w.frame(None);
    assert_eq!(w.frame(Some(PaneStep::Next)), Some(Pane::Side));
    assert_eq!(w.frame(Some(PaneStep::Next)), Some(Pane::List));
}

#[test]
fn a_pane_that_is_not_drawn_is_passed_over() {
    let mut w = Window::new();
    w.side = false;
    w.frame(None);
    assert_eq!(w.frame(Some(PaneStep::Previous)), Some(Pane::Page));
    assert_eq!(w.frame(Some(PaneStep::Next)), Some(Pane::List));
}
