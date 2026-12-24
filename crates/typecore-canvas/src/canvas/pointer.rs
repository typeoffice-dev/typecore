//! The pointer over a page that is edited: what each of its events of a frame does, in the order
//! they came. A frame can hold a whole drag, or two clicks made while the one before it was
//! drawn, and each event is taken where it put the pointer.

use std::sync::Arc;

use egui::{Modifiers, Painter, PointerButton, Pos2, Rect, Ui};

use super::{Canvas, CanvasOutput, Mode, Overlay, PageState};
use crate::drawn::PageStore;
use crate::edit::{Drag, Dragged, EditState, Intent, Screen};
use crate::error::CanvasError;
use crate::hit::{Answers, Laid, Target};
use crate::layout_marks::{self, LayoutMark, LayoutsShown, Marked};
use crate::page::{DrawnFor, PageDrawer, PageDrawing};
use crate::pointed::{Pointed, lands};
use crate::pointer_icon::Under;
use crate::surface::Surface;
use crate::track_marks::Headed;
use crate::transform::PageTransform;

/// What of `shown` a press at the screen point `p`, the page point `at`, takes: the path whose
/// points are edited comes before all of it.
fn taken(edit: &EditState, shown: &Overlay, (p, at): (Pos2, (f64, f64))) -> Option<Under> {
    shown.pressed_at(p).filter(|_| !edit.on_path(at))
}

impl<P, C> Canvas<'_, P, C>
where
    P: PageDrawer + Surface + Copy,
    C: PageStore<Drawing = P::Drawing>,
{
    /// The page drawn as `drawn` with the layout given for it.
    pub(super) fn laid<'d>(&'d self, drawn: &'d P::Drawing) -> Laid<'d> {
        Laid {
            drawn,
            key: drawn.key(),
            layout: self.layout,
            build: self.build,
        }
    }

    /// The marks of the layouts of the page read through `slide`, with what the drag in progress
    /// would leave, `dragged`; words mode selects no layout.
    pub(super) fn layouts_marked(
        &self,
        state: &PageState<C>,
        slide: &dyn Answers,
        dragged: Option<&Dragged>,
        (t, painter): (&PageTransform, &Painter),
    ) -> Vec<LayoutMark> {
        if self.mode == Mode::Words {
            return Vec::new();
        }
        let shown = LayoutsShown {
            hovered: state.layout_hover.as_ref(),
            every: state.every_layout,
            labels: state.layout_labels.as_ref(),
            words: self.drag_words,
        };
        layout_marks::marks(&state.edit, slide, &shown, dragged, t, painter)
    }

    /// What stands selected on the page read through `slide`, as a press finds it.
    pub(super) fn shown(
        &self,
        state: &PageState<C>,
        slide: &dyn Answers,
        (t, painter): (&PageTransform, &Painter),
    ) -> Overlay {
        let handle_size = state.overlay_style.handle_size;
        let mut shown =
            Overlay::of(&state.edit, slide, t, state.edit.size, None).with_handle_size(handle_size);
        shown.layouts = self.layouts_marked(state, slide, None, (t, painter));
        shown
    }

    /// Does what the pointer's events of this frame ask of the page drawn as `base` recording
    /// what `asked` asks, placed by `t` in `rect` and drawn with `painter`: each with the words as
    /// the events before it left them. Answers whether a primary press landed on the canvas.
    pub(super) fn read_pointer(
        &self,
        ui: &Ui,
        state: &mut PageState<C>,
        (base, asked): (&Arc<P::Drawing>, DrawnFor),
        (t, rect, painter): (&PageTransform, Rect, &Painter),
        out: &mut CanvasOutput,
    ) -> Result<bool, CanvasError> {
        let words_only = self.mode == Mode::Words;
        let zoomed = f64::from(t.scale);
        state.edit.path_on(Screen {
            scale: zoomed,
            density: f64::from(ui.ctx().pixels_per_point()),
        });
        let mut counted = state.presses.of_frame(ui);
        let mut pressed = false;
        for event in Pointed::of_frame(ui) {
            let on_page = |at: Pos2| lands(ui, &out.response, rect, at);
            let drawn = self.composed(state, base, asked)?;
            let slide = self.laid(&drawn);
            match event {
                Pointed::Press {
                    button: PointerButton::Primary,
                    modifiers,
                    at,
                } if on_page(at) => {
                    out.response.request_focus();
                    pressed = true;
                    let count = state.presses.count(&mut counted, at);
                    let press = (at, modifiers, count);
                    out.intents
                        .extend(self.press(state, &slide, (t, painter), press));
                }
                // A secondary press selects what the shortcut menu the host opens then acts on;
                // words mode selects no element for one.
                Pointed::Press {
                    button: PointerButton::Secondary,
                    at,
                    ..
                } if !words_only && on_page(at) => {
                    let (x, y) = t.to_page(at);
                    let target = slide.target(x, y, zoomed);
                    let shown = self.shown(state, &slide, (t, painter));
                    // The mark of a layout the press takes; a draw armed comes before every one.
                    let mark = match taken(&state.edit, &shown, (at, (x, y))) {
                        Some(Under::Mark(mark)) if !state.edit.armed => Some(mark),
                        _ => None,
                    };
                    out.intents.extend(match mark {
                        Some(
                            Marked::Tag(layout)
                            | Marked::Padding(layout, _)
                            | Marked::Gap(layout, _),
                        ) => state.edit.press_layout(layout),
                        Some(Marked::Room(mark)) => state.edit.press_layout(mark.layout),
                        Some(Marked::More(_)) => Vec::new(),
                        Some(Marked::Headed(headed)) => {
                            if let Headed::Head(pressed) = headed {
                                out.track = Some(pressed);
                            }
                            Vec::new()
                        }
                        None => state.edit.context_press(&slide, target, (x, y)),
                    });
                }
                Pointed::Press { button, .. } => counted.pass(button),
                Pointed::Move(at) => {
                    let modifiers = ui.input(|i| i.modifiers);
                    out.intents
                        .extend(self.drag_on(state, &slide, t, at, modifiers));
                }
                Pointed::Release(at) => {
                    out.intents.extend(state.edit.path_release(t.to_page(at)));
                    // What the caller drags in is dropped on the page alone; a drag that began on
                    // it ends wherever the pointer is let go.
                    let ends = match state.edit.drag {
                        Some(Drag::Insert) => on_page(at),
                        Some(_) => true,
                        None => false,
                    };
                    if ends {
                        let modifiers = ui.input(|i| i.modifiers);
                        out.intents
                            .extend(self.drag_on(state, &slide, t, at, modifiers));
                        let to = t.to_page(at);
                        out.intents
                            .extend(state.edit.released(&slide, to, zoomed, modifiers));
                    }
                }
            }
        }
        Ok(pressed)
    }

    /// Carries a drag on to the screen point `at` with `modifiers` held: the words or the cells it
    /// selects, what it crops, or the path it draws.
    pub(super) fn drag_on(
        &self,
        state: &mut PageState<C>,
        slide: &Laid<'_>,
        t: &PageTransform,
        at: Pos2,
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let at = t.to_page(at);
        let out = match self.mode {
            Mode::Words => {
                state.edit.drag_words(slide, at);
                Vec::new()
            }
            Mode::View | Mode::Read | Mode::Edit => state.edit.drag_text(slide, at),
        };
        state.edit.drag_crop(slide, at, modifiers);
        state.edit.path_drag(at);
        out
    }

    /// The press at the screen point `at` with `modifiers` held, the `count`-th in a row.
    fn press(
        &self,
        state: &mut PageState<C>,
        slide: &Laid<'_>,
        (t, painter): (&PageTransform, &Painter),
        (at, modifiers, count): (Pos2, Modifiers, u32),
    ) -> Vec<Intent> {
        let (x, y) = t.to_page(at);
        if state.edit.drawing.is_some() {
            return state.edit.path_press((x, y), count > 1);
        }
        let target = slide.target(x, y, f64::from(t.scale));
        let armed = state.edit.armed;
        let mut out = Vec::new();
        if self.mode == Mode::Words {
            out.extend(state.edit.words_press(slide, target, (x, y), modifiers));
        } else {
            let shown = self.shown(state, slide, (t, painter));
            let under = taken(&state.edit, &shown, (at, (x, y)));
            // A press while elements are selected that found no handle: where it landed, how
            // many elements were selected and how many handles were drawn, for the app's log.
            if matches!(under, None | Some(Under::Mark(_))) && !shown.outlines.is_empty() {
                log::info!(
                    "press found no handle: at ({:.1}, {:.1}), {} selected, {} handles drawn",
                    at.x,
                    at.y,
                    shown.outlines.len(),
                    shown.handles.len() + shown.several.len()
                );
            }
            let double = count == 2 && !armed;
            let fitted = under.as_ref().filter(|_| double);
            out.extend(
                match fitted.and_then(|under| fitting(state, slide, under)) {
                    Some(asked) => vec![asked],
                    None => pressed_on(state, slide, under, (target, (x, y), modifiers)),
                },
            );
        }
        if count > 1 {
            out.extend(state.edit.press_again(slide, (x, y), count));
        }
        if count == 2 && !armed {
            out.extend(state.edit.open_linked(slide, (x, y)));
        }
        out
    }
}

/// What the second press on `under` asks for in place of starting another drag: on a handle of a
/// layout or of an item of one the size its contents and its layout make, on the border between two
/// tracks of a grid that both are as long.
fn fitting<C: PageStore>(state: &PageState<C>, slide: &Laid<'_>, under: &Under) -> Option<Intent> {
    match under {
        Under::Handle(handle) => state.edit.refit(slide, *handle),
        Under::Mark(Marked::Headed(Headed::Border {
            layout,
            axis,
            border,
            moves: true,
        })) => EditState::evened(slide, layout, *axis, *border),
        _ => None,
    }
}

/// The press at the page point `at` on what the overlay has `under` it, or on `target` of the page
/// where it has nothing or a draw is armed.
fn pressed_on<C: PageStore>(
    state: &mut PageState<C>,
    slide: &Laid<'_>,
    under: Option<Under>,
    (target, at, modifiers): (Option<Target>, (f64, f64), Modifiers),
) -> Vec<Intent> {
    let handle = match &under {
        Some(Under::Handle(handle)) => Some(*handle),
        _ => None,
    };
    match under.filter(|_| !state.edit.armed) {
        Some(Under::Mark(Marked::Tag(layout))) => state.edit.press_tag(slide, layout, at),
        Some(Under::Mark(Marked::Room(mark))) => {
            state.room_held = Some(mark);
            Vec::new()
        }
        Some(Under::Mark(Marked::More(layout))) => {
            state.more_held = Some(layout);
            Vec::new()
        }
        Some(Under::Mark(Marked::Padding(layout, edge))) => {
            state.edit.press_padding(layout, edge, at);
            Vec::new()
        }
        Some(Under::Mark(Marked::Gap(layout, axis))) => {
            state.edit.press_gap(layout, axis, at);
            Vec::new()
        }
        Some(Under::Mark(Marked::Headed(headed))) => {
            match headed {
                Headed::Border {
                    layout,
                    axis,
                    border,
                    moves: true,
                } => state.edit.press_border(layout, axis, border, at),
                Headed::Add { .. } => state.add_held = Some(headed),
                Headed::Head(_) | Headed::Border { .. } => {}
            }
            Vec::new()
        }
        Some(Under::One(key, handle)) => state.edit.press_one(key, handle, at),
        Some(Under::Frame(group, hold)) => state.edit.press_frame(slide, group, hold, at),
        Some(Under::Handle(_)) | None => state.edit.press(slide, target, at, handle, modifiers),
    }
}
