//! A new size of a layout or of an item of one while a handle of it is dragged. No picture is
//! stretched as a free element's is: the layout stands everything in it and beside it anew once
//! the size is written, so a drag shows the box alone and says what becomes of the rest.

use typecore_draw::{NodeKey, Point};
use typecore_layout::Axis;
use typecore_render::boxes::edit::ElementFrame;

use super::drag::Pull;
use super::measure::same;
use super::{EditState, Intent};
use crate::handle::{Handle, HandledBox, Side, Sizing};
use crate::hit::Answers;
use crate::place::{PageLayout, Rest};

/// The size a drag of a handle would give a layout or an item of one.
#[derive(Clone, Debug, PartialEq)]
pub struct NewSize {
    pub key: NodeKey,
    /// The handle dragged.
    pub side: Side,
    /// The frame it would have: an element's as its own is stated, that of a layout the page
    /// draws no element for on the page.
    pub frame: ElementFrame,
    /// The corners of that box on the page, from its top left clockwise.
    pub outline: [Point; 4],
    /// What holds the length back from going as far as the pointer.
    pub stop: Option<Stop>,
    /// What becomes of the items beside it, for an item.
    pub beside: Option<Rest>,
    /// What becomes of the items it holds, for a layout.
    pub within: Option<Rest>,
    /// Whether it is another size than the one it has.
    pub changes: bool,
}

impl NewSize {
    /// What a release asks for: nothing where it keeps the size it has.
    pub(super) fn asked(self) -> Option<Intent> {
        self.changes.then_some(Intent::Resize {
            key: self.key,
            frame: self.frame,
        })
    }
}

/// What holds a dragged length back, with the length it stops at in page px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stop {
    /// The longest word of what is sized: a narrower box would cut it into two lines.
    Words(f64),
    /// The least length it states.
    Least(f64),
    /// The most length it states.
    Most(f64),
}

/// Whether a drag of a handle of `key` sizes it by the rules of a layout: it is an item of one, or
/// a layout itself.
fn laid_out(layout: &PageLayout, key: &NodeKey) -> bool {
    layout.layout(key).is_some() || layout.container_of(key).is_some()
}

/// The box of `key` whose sides and corners have the handles: an element's own, or the frame a
/// layout the page draws no element for is seen with, where that frame is a person's to change.
pub(crate) fn handled_box(slide: &dyn Answers, key: &NodeKey) -> Option<HandledBox> {
    match slide.element(key) {
        Some(e) => Some(HandledBox::of(e)),
        None => {
            let layout = slide.layout().filter(|l| l.frame_is_free(key))?;
            layout.shown_frame(key).map(HandledBox::on_page)
        }
    }
}

/// The length `to` held between what `layout` lets the item or the layout `key` be along `axis`,
/// and what holds it. `words` is the width its longest word needs, for one that draws words: a
/// least width it states takes the place of that.
fn held(
    layout: &PageLayout,
    key: &NodeKey,
    axis: Axis,
    to: f64,
    words: Option<f64>,
) -> (f64, Option<Stop>) {
    let (least, most) = layout.limits(key, axis);
    let floor = least
        .map(|l| (l, Stop::Least(l)))
        .or(words.map(|w| (w, Stop::Words(w))));
    match (floor, most) {
        (Some((least, stop)), _) if to < least => (least, Some(stop)),
        (_, Some(most)) if to > most => (most, Some(Stop::Most(most))),
        _ => (to.max(0.0), None),
    }
}

impl EditState {
    /// The size a layout or an item of one would have with its side or corner `side` dragged by
    /// `pull`, its lengths in whole steps with ⇧ held (`steps`); `None` for any other element,
    /// whose picture is stretched instead, for one of several selected, which take the same
    /// factors, and while no layout of the build drawn is given.
    pub(super) fn new_size(
        &self,
        slide: &dyn Answers,
        key: &NodeKey,
        side: Side,
        pull: Pull,
        steps: bool,
    ) -> Option<NewSize> {
        if self.held_with(key).len() > 1 {
            return None;
        }
        let layout = slide.layout().filter(|l| laid_out(l, key))?;
        let handled = handled_box(slide, key)?;
        let was = handled.frame;
        // ⇧ steps the lengths of what a layout places and keeps no proportions; ⌃ does nothing,
        // since the layout decides where the box stands.
        let to = match pull.rests {
            true => was,
            false => handled.resized(side, pull.to, Sizing::default())?,
        };
        let words = slide
            .body(key, None)
            .and_then(|_| layout.least_width(key))
            // One its author wrote narrower than its longest word is not held to it.
            .map(|least| least.min(was.width));
        let mut stop = None;
        let mut length = |axis: Axis, words: Option<f64>| {
            let (was, to) = (
                axis.of((was.width, was.height)),
                axis.of((to.width, to.height)),
            );
            if !side.changes(axis) || same(was, to) {
                return was;
            }
            let to = self.measure.map_or(to, |m| m.rounded(to, steps));
            let (to, stopped) = held(layout, key, axis, to, words);
            stop = stop.or(stopped);
            to
        };
        let width = length(Axis::Row, words);
        let height = match handled.keeps_aspect(side, Sizing::default()) {
            true => was.height * width / was.width,
            false => length(Axis::Column, None),
        };
        let changes = !(same(width, was.width) && same(height, was.height));
        let mut frame = handled.sized(side, width, height);
        let outline = handled.corners(&frame);
        if slide.seen_through(key)
            && let Some(own) = layout.plan(key).and_then(|plan| layout.frame(plan))
        {
            // Along an axis the handle leaves alone it keeps the frame it was laid out with, which
            // can reach farther than it is seen to.
            if !side.changes(Axis::Row) {
                (frame.x, frame.width) = (own.x, own.width);
            }
            if !side.changes(Axis::Column) {
                (frame.y, frame.height) = (own.y, own.height);
            }
        }
        let rest = |told: &dyn Fn(Axis, f64) -> Option<Rest>| {
            [(Axis::Row, width), (Axis::Column, height)]
                .into_iter()
                .filter(|(axis, _)| side.changes(*axis))
                .filter_map(|(axis, length)| told(axis, length))
                .reduce(|a, b| Rest {
                    others: a.others + b.others,
                    left: a.left + b.left,
                    past: a.past.max(b.past),
                })
        };
        Some(NewSize {
            key: key.clone(),
            side,
            frame,
            outline,
            stop,
            beside: rest(&|axis, length| layout.rest_beside(key, axis, length)),
            within: rest(&|axis, length| layout.rest_within(key, axis, length)),
            changes,
        })
    }

    /// What a double press on `handle` asks: the item or the layout selected to be as long again,
    /// along the axes the handle changes, as its layout and its contents make it. `None` for any
    /// other element and any other handle.
    #[must_use]
    pub fn refit(&self, slide: &dyn Answers, handle: Handle) -> Option<Intent> {
        let ([key], Handle::Resize(side)) = (self.selected.as_slice(), handle) else {
            return None;
        };
        slide
            .layout()
            .filter(|l| laid_out(l, key))
            .map(|_| Intent::Refit {
                key: key.clone(),
                side,
            })
    }
}
