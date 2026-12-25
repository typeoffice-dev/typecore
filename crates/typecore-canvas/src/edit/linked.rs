//! Linked text in edit mode (components-ui.md 「연결된 글자 표시」): words an element receives
//! from a document variable, a data read or the document structure rather than from the page.
//! The owner of the document says where they are ([`EditState::linked`]); the caret steps over a
//! run of them as one piece, a click inside one puts the caret at its nearer edge, and a
//! deletion that reaches into one takes the whole run, which the owner then refuses with its
//! reason. The overlay marks each run ([`crate::Overlay::linked`]).
//!
//! A value the document computes ([`LinkKind::Computed`]), or words it states in another part
//! ([`LinkKind::Elsewhere`]), are locked: a press on them puts no caret in the words, a drag that
//! leaves them selects from them, and a press let go where it was is handed to the owner
//! ([`Intent::PressComputed`](super::Intent::PressComputed)). A double press on a run of another
//! kind is handed to it too, which opens the value
//! ([`Intent::OpenLinked`](super::Intent::OpenLinked)).
//!
//! A field's words (a slide number, a date: a run `<a:fld>` writes) are one piece the same way:
//! the caret steps over them, a click or a drag inside them stands at their nearer edge, and a
//! deletion that reaches into them takes them whole. They carry no mark and no refusal; the
//! body says where they are ([`EditBody::fields`]).

use typecore_draw::{NodeKey, Point};
use typecore_text::editing::{EditBody, TextPos, TextSpan};

use super::{EditState, Intent};
use crate::hit::Answers;

/// What linked text is linked to, which picks its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkKind {
    /// A document variable.
    Variable,
    /// A data read.
    Data,
    /// A value the deck computes (its structure, an expression).
    Computed,
    /// Words another part of the document states, which are changed there. They are locked as
    /// computed text is, and carry no mark and no label.
    Elsewhere,
}

impl LinkKind {
    /// Whether text of this kind takes no caret.
    fn locked(self) -> bool {
        matches!(self, LinkKind::Computed | LinkKind::Elsewhere)
    }
}

/// A run of linked text in an element's words, with the label drawn over it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedText {
    pub key: NodeKey,
    /// The table cell (row, grid column) whose words they are; `None` for a shape's body.
    pub cell: Option<(usize, usize)>,
    pub range: TextSpan,
    pub kind: LinkKind,
    /// The label, in the app's language (「변수 · 발표일」); a line break starts its second line.
    pub label: String,
}

/// A run of an element's words whose text a build changed with no edit of those words (the page
/// a reference points at moved, a data file was written), outlined with its label under it while
/// [`EditState::changed`] holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedText {
    pub key: NodeKey,
    /// The table cell (row, grid column) whose words they are; `None` for a shape's body.
    pub cell: Option<(usize, usize)>,
    pub range: TextSpan,
    /// The label, in the app's language (「바뀜」).
    pub label: String,
}

/// The run of text the document computes a press is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PressedText {
    pub key: NodeKey,
    /// The table cell (row, grid column) whose words they are; `None` for a shape's body.
    pub cell: Option<(usize, usize)>,
    pub range: TextSpan,
}

/// Whether the four corners `q`, in order around a convex box, hold the slide point `at`.
fn holds(q: &[Point; 4], at: (f64, f64)) -> bool {
    let side = |i: usize| {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        (b.x - a.x) * (at.1 - a.y) - (b.y - a.y) * (at.0 - a.x)
    };
    let sides = [side(0), side(1), side(2), side(3)];
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

/// Whether the slide point `at` is on the characters of the run `text`.
pub(crate) fn is_over(slide: &dyn Answers, text: &LinkedText, at: (f64, f64)) -> bool {
    slide.body(&text.key, text.cell).is_some_and(|body| {
        body.selection_rects(text.range)
            .iter()
            .any(|r| holds(&r.quad.corners, at))
    })
}

/// The run of locked text under the slide point `at`, in the words of the element `key` (its
/// table cell `cell`).
pub(crate) fn computed_at(
    linked: &[LinkedText],
    slide: &dyn Answers,
    key: &NodeKey,
    cell: Option<(usize, usize)>,
    at: (f64, f64),
) -> Option<TextSpan> {
    linked
        .iter()
        .filter(|l| l.kind.locked() && l.key == *key && l.cell == cell)
        .find(|l| is_over(slide, l, at))
        .map(|l| l.range)
}

impl EditState {
    /// What a double press at the slide point `at` opens in the words edited: the run of text
    /// they receive from a document variable or a data read under it.
    #[must_use]
    pub fn open_linked(&self, slide: &dyn Answers, at: (f64, f64)) -> Option<Intent> {
        let words = self.editing.as_ref()?;
        self.linked
            .iter()
            .filter(|l| !l.kind.locked() && l.key == words.key && l.cell == words.cell)
            .find(|l| is_over(slide, l, at))
            .map(|l| Intent::OpenLinked {
                key: l.key.clone(),
                cell: l.cell,
                range: l.range,
            })
    }
}

/// Where a selection dragged out of `run` to `pos` starts: the run's end farther from `pos`, so
/// the run is selected with it; none while `pos` stands in the run or at one of its ends.
pub(crate) fn dragged_out(run: TextSpan, pos: TextPos) -> Option<TextPos> {
    if key(pos) < key(run.start) {
        Some(run.end)
    } else if key(run.end) < key(pos) {
        Some(run.start)
    } else {
        None
    }
}

/// The pieces the caret steps over in the words of the element `key` (its table cell `cell`):
/// the runs of `linked` there and the fields of `body`, the words as drawn.
pub(crate) fn spans_of(
    linked: &[LinkedText],
    key: &NodeKey,
    cell: Option<(usize, usize)>,
    body: Option<&EditBody>,
) -> Vec<TextSpan> {
    linked
        .iter()
        .filter(|l| l.key == *key && l.cell == cell)
        .map(|l| l.range)
        .chain(body.into_iter().flat_map(|b| b.fields().iter().copied()))
        .collect()
}

fn key(p: TextPos) -> (usize, usize) {
    (p.paragraph, p.offset)
}

/// Whether `pos` stands strictly inside `span`.
fn inside(span: &TextSpan, pos: TextPos) -> bool {
    key(span.start) < key(pos) && key(pos) < key(span.end)
}

/// Where `pos` stands once taken out of the linked runs `spans`: a place strictly inside one
/// goes to its end moving forward, to its start moving back, and to the nearer edge for
/// neither (a click, a move between lines).
pub(crate) fn out_of(spans: &[TextSpan], pos: TextPos, forward: Option<bool>) -> TextPos {
    let Some(span) = spans.iter().find(|s| inside(s, pos)) else {
        return pos;
    };
    match forward {
        Some(true) => span.end,
        Some(false) => span.start,
        None => {
            let to_start = pos.offset - span.start.offset;
            let to_end = span.end.offset.saturating_sub(pos.offset);
            match (span.start.paragraph == pos.paragraph, to_start <= to_end) {
                (true, true) => span.start,
                _ => span.end,
            }
        }
    }
}

/// `range` widened over every linked run it reaches into, so a deletion takes a run whole.
pub(crate) fn widened(spans: &[TextSpan], range: TextSpan) -> TextSpan {
    let mut out = range;
    for span in spans {
        let overlaps = key(span.start) < key(out.end) && key(out.start) < key(span.end);
        if overlaps {
            if key(span.start) < key(out.start) {
                out.start = span.start;
            }
            if key(span.end) > key(out.end) {
                out.end = span.end;
            }
        }
    }
    out
}
