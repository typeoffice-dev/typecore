//! The panes of a window and the keyboard's step from one to the next (F6 and ⇧F6).
//!
//! An app names each pane in the frame that draws it ([`Panes::drawn`]) and, when the key is
//! pressed, asks for the step after the frame's widgets ([`Panes::step`]). The keyboard goes to
//! the widget of the next pane that held it last, to the row or the tab chosen there
//! ([`stands_for_pane`]; from a row chosen before to the one chosen now), or to its first widget
//! that takes it; a pane not drawn or without such a widget is passed over.

use egui::{Context, Id, LayerId, Rect};

/// The widgets that stand for their panes in one pass.
#[derive(Clone, Default)]
struct Standing {
    pass: u64,
    ids: Vec<Id>,
}

fn standing_id() -> Id {
    Id::unique("typecore-look standing for panes")
}

/// Tells that the widget `id` drawn in this pass is the one its pane has chosen (the tab shown,
/// the slide shown): the keyboard goes to it when it is stepped into the pane, unless another
/// kind of widget held it there last.
pub fn stands_for_pane(ctx: &Context, id: Id) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let standing = d.get_temp_mut_or_default::<Standing>(standing_id());
        if standing.pass != pass {
            standing.pass = pass;
            standing.ids.clear();
        }
        standing.ids.push(id);
    });
}

/// The widgets of this pass that stand for their panes.
fn standing(ctx: &Context) -> Vec<Id> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<Standing>(standing_id()))
        .filter(|s| s.pass == pass)
        .map(|s| s.ids)
        .unwrap_or_default()
}

/// Which way the keyboard steps through the panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneStep {
    Next,
    Previous,
}

/// The panes a window drew and the widget of each that held the keyboard last.
#[derive(Clone, Debug)]
pub struct Panes<P> {
    drawn: Vec<(P, LayerId, Rect)>,
    held: Vec<Held<P>>,
    /// The widget that held the keyboard when it was asked last.
    holder: Option<Id>,
}

/// The widget that held the keyboard last in a pane.
#[derive(Clone, Copy, Debug)]
struct Held<P> {
    pane: P,
    id: Id,
    /// Whether it stood for its pane then.
    stood: bool,
}

impl<P> Default for Panes<P> {
    fn default() -> Self {
        Panes {
            drawn: Vec::new(),
            held: Vec::new(),
            holder: None,
        }
    }
}

impl<P: Copy + PartialEq> Panes<P> {
    /// A frame begins: the panes of the frame before are forgotten, what held the keyboard in
    /// them is not.
    pub fn begin(&mut self) {
        self.drawn.clear();
    }

    /// `pane` is drawn on `layer` over `area` (for a part of a window's layout,
    /// [`WindowLayout::last_part`](super::WindowLayout::last_part)). Panes named do not overlap;
    /// one drawn in several parts is named with each.
    pub fn drawn(&mut self, pane: P, part: impl Into<Option<(LayerId, Rect)>>) {
        let part = part.into();
        self.drawn
            .extend(part.map(|(layer, area)| (pane, layer, area)));
    }

    /// The pane the widget holding the keyboard stands in, the widget noted as the one that held
    /// it there last. Asked once a frame, after its widgets.
    pub fn holding(&mut self, ctx: &Context) -> Option<P> {
        self.holder = ctx.memory(|m| m.focused());
        let id = self.holder?;
        let (layer, rect) = ctx.viewport(|v| {
            let widget = v.this_pass.widgets.get(id)?;
            Some((widget.layer_id, widget.rect))
        })?;
        let (pane, ..) = *self
            .drawn
            .iter()
            .find(|(_, of, area)| *of == layer && area.contains(rect.center()))?;
        self.note(ctx, pane, id);
        Some(pane)
    }

    /// Notes `id` as the widget that holds the keyboard in `pane`.
    fn note(&mut self, ctx: &Context, pane: P, id: Id) {
        let stood = standing(ctx).contains(&id);
        self.held.retain(|h| h.pane != pane);
        self.held.push(Held { pane, id, stood });
        self.holder = Some(id);
    }

    /// Gives the keyboard to `id`, a widget of `pane`.
    fn give(&mut self, ctx: &Context, pane: P, id: Id) {
        ctx.memory_mut(|m| m.request_focus(id));
        self.note(ctx, pane, id);
    }

    /// [`Panes::holding`], the keyboard following what its pane has chosen: when the widget that
    /// holds it stood for the pane in the frame before and another does now, that one takes it.
    /// Asked once a frame in place of it.
    pub fn follow(&mut self, ctx: &Context) -> Option<P> {
        let id = ctx.memory(|m| m.focused())?;
        let stood = self.holder == Some(id) && self.held.iter().any(|h| h.id == id && h.stood);
        let pane = self.holding(ctx)?;
        let standing = standing(ctx);
        if stood && !standing.contains(&id) {
            match self.found(ctx, pane, |w| standing.contains(&w)) {
                Some(next) => self.give(ctx, pane, next),
                // What stands for the pane is out of sight: the frame that draws it gives it
                // the keyboard.
                None => {
                    for held in self.held.iter_mut().filter(|h| h.id == id) {
                        held.stood = true;
                    }
                }
            }
        }
        Some(pane)
    }

    /// The widget that stands for `pane` and held the keyboard there last.
    #[must_use]
    pub fn standing_holder(&self, pane: P) -> Option<Id> {
        let held = self.held.iter().find(|h| h.pane == pane)?;
        held.stood.then_some(held.id)
    }

    /// The first widget drawn in `pane` that takes the keyboard and that `is` names.
    fn found(&self, ctx: &Context, pane: P, is: impl Fn(Id) -> bool) -> Option<Id> {
        let areas = || self.drawn.iter().filter(|(p, ..)| *p == pane);
        ctx.viewport(|v| {
            areas()
                .flat_map(|(_, layer, area)| {
                    v.this_pass.widgets.get_layer(*layer).filter(|w| {
                        w.enabled && w.sense.is_focusable() && area.contains(w.rect.center())
                    })
                })
                .find(|w| is(w.id))
                .map(|w| w.id)
        })
    }

    /// Gives the keyboard to the pane after the one that holds it, in the round of `order`
    /// (before it for [`PaneStep::Previous`]), and answers that pane. `free` is the pane the
    /// keys go to while no widget of a pane holds the keyboard; without one the step goes to
    /// the first (the last) of them. `None` when no other pane takes the keyboard.
    pub fn step(
        &mut self,
        ctx: &Context,
        order: &[P],
        step: PaneStep,
        free: Option<P>,
    ) -> Option<P> {
        let holding = self.holding(ctx).or(free);
        let count = order.len();
        let from = holding.and_then(|pane| order.iter().position(|p| *p == pane));
        let round = (0..count).map(|n| match (step, from) {
            (PaneStep::Next, Some(at)) => (at + 1 + n) % count,
            (PaneStep::Next, None) => n,
            (PaneStep::Previous, Some(at)) => (at + count - 1 - n) % count,
            (PaneStep::Previous, None) => count - 1 - n,
        });
        for at in round.filter(|at| Some(*at) != from) {
            let pane = order[at];
            if let Some(id) = self.taker(ctx, pane) {
                self.give(ctx, pane, id);
                return Some(pane);
            }
        }
        None
    }

    /// The widget of `pane` the keyboard goes to, among those drawn there that take it: the one
    /// that held it last, unless that one stood for the pane and another stands for it now; else
    /// the one that stands for the pane, else the first.
    fn taker(&self, ctx: &Context, pane: P) -> Option<Id> {
        let last = self.held.iter().find(|h| h.pane == pane).copied();
        let standing = standing(ctx);
        let kept = last.filter(|h| !h.stood || standing.contains(&h.id));
        self.found(ctx, pane, |id| kept.is_some_and(|h| h.id == id))
            .or_else(|| self.found(ctx, pane, |id| standing.contains(&id)))
            .or_else(|| self.found(ctx, pane, |_| true))
    }
}
