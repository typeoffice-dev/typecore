//! The marks of linked text (components-ui.md 「연결된 글자 표시」): a tint of the link's colour
//! over each line a run of it covers, from the top of its letters to their bottom and 2 px past
//! its first and last letter, a bracket at each end of the run, and, while the pointer is over the
//! run or the caret stands in or beside it, its label over it, or under it where letters of the
//! line before would be covered. A run a build changed with no edit of its words is outlined, its
//! label under it (special-features.md 「바뀐 내용 보기」). Sizes are screen pixels at every zoom.
//! The marks are drawn by the editor's overlay outside the page's picture, so they change neither
//! the letters nor the lines. Words the document states in another part carry none.

use egui::{
    Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2,
};
use typecore_draw::Point;
use typecore_text::editing::{Cursor, Heading, Placed, TextPos, TextSpan, Unit};

use crate::edit::{EditState, LinkKind, is_over};
use crate::hit::Answers;
use crate::style::OverlayStyle;

/// How far the tint reaches past the first and the last letter, screen px.
const REACH: f32 = 2.0;
/// The bracket's stroke and the length of its arms, screen px.
const BRACKET_STROKE: f32 = 1.5;
const BRACKET_ARM: f32 = 4.0;
/// The white halo around a bracket, screen px.
const HALO: f32 = 1.0;
/// The label's text size, padding (vertical, horizontal) and corner radius, screen px.
const LABEL_SIZE: f32 = 11.0;
const LABEL_PADDING: (f32, f32) = (1.0, 6.0);
const LABEL_RADIUS: f32 = 3.0;
/// The label's pointer: its width, height and inset from the label's left end, screen px.
const POINTER: (f32, f32, f32) = (10.0, 5.0, 4.0);
/// The outline of a changed run: how far it reaches past the letters, its stroke and its corner
/// radius, screen px.
const CHANGED_REACH: f32 = 4.0;
const CHANGED_STROKE: f32 = 3.0;
const CHANGED_RADIUS: f32 = 3.0;
/// Its label's text size, padding (vertical, horizontal) and corner radius, screen px.
const CHANGED_SIZE: f32 = 11.5;
const CHANGED_PADDING: (f32, f32) = (0.7, 5.2);
const CHANGED_CORNER: u8 = 3;

/// The mark of one run of linked text, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkedMark {
    pub kind: LinkKind,
    /// One box a line, its corners in order.
    pub lines: Vec<[Pos2; 4]>,
    /// The label, drawn while the pointer is over the run or the caret stands in or beside it.
    pub label: Option<String>,
    /// The box of the letters on the line before the run's, which a label over the run may not
    /// cover; the run's own line for a run on the first. Read with the label.
    pub before: Option<Rect>,
}

/// The mark of one run a build changed with no edit of its words, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangedMark {
    /// One box a line, its corners in order.
    pub lines: Vec<[Pos2; 4]>,
    pub label: String,
}

/// The boxes, one a line, of the characters `range` of `body`.
fn lines_of(body: &Placed<'_>, range: TextSpan, screen: &dyn Fn(Point) -> Pos2) -> Vec<[Pos2; 4]> {
    body.selection_rects(range)
        .iter()
        .map(|r| r.quad.corners.map(screen))
        .collect()
}

/// The box of the letters on the line before the one `at` stands on, or on its own line when it
/// is the first; none for a line of no letters.
fn letters_before(body: &Placed<'_>, at: TextPos, screen: &dyn Fn(Point) -> Pos2) -> Option<Rect> {
    let up = body.move_caret(Cursor::from(at), Unit::Line, Heading::Backward);
    let from = body.move_caret(up, Unit::LineStart, Heading::Backward);
    let to = body.move_caret(up, Unit::LineEnd, Heading::Forward);
    lines_of(body, TextSpan::between(from.pos, to.pos), screen)
        .iter()
        .map(bounds)
        .reduce(|all, line| all.union(line))
}

/// The marks of the linked text `edit` names on the slide read through `slide`, `screen`
/// placing a slide point; none while the marks are left undrawn.
pub(crate) fn marks(
    edit: &EditState,
    slide: &dyn Answers,
    screen: &dyn Fn(Point) -> Pos2,
) -> Vec<LinkedMark> {
    if edit.unmarked {
        return Vec::new();
    }
    let caret = edit
        .editing
        .as_ref()
        .map(|w| (w.key.clone(), w.cell, w.cursor.pos));
    let order = |p: TextPos| (p.paragraph, p.offset);
    edit.linked
        .iter()
        .filter(|l| l.kind != LinkKind::Elsewhere)
        .filter_map(|l| {
            let body = slide.body(&l.key, l.cell)?;
            let lines = lines_of(&body, l.range, screen);
            if lines.is_empty() {
                return None;
            }
            let near = caret.as_ref().is_some_and(|(key, cell, pos)| {
                *key == l.key
                    && *cell == l.cell
                    && order(l.range.start) <= order(*pos)
                    && order(*pos) <= order(l.range.end)
            });
            let named = near || edit.pointer.is_some_and(|at| is_over(slide, l, at));
            Some(LinkedMark {
                kind: l.kind,
                lines,
                label: named.then(|| l.label.clone()),
                before: named
                    .then(|| letters_before(&body, l.range.start, screen))
                    .flatten(),
            })
        })
        .collect()
}

/// The marks of the runs `edit` says a build changed on the slide read through `slide`, `screen`
/// placing a slide point; none while the marks are left undrawn.
pub(crate) fn changed(
    edit: &EditState,
    slide: &dyn Answers,
    screen: &dyn Fn(Point) -> Pos2,
) -> Vec<ChangedMark> {
    if edit.unmarked {
        return Vec::new();
    }
    edit.changed
        .iter()
        .filter_map(|c| {
            let lines = lines_of(&slide.body(&c.key, c.cell)?, c.range, screen);
            (!lines.is_empty()).then(|| ChangedMark {
                lines,
                label: c.label.clone(),
            })
        })
        .collect()
}

/// The screen rectangle a run covers: the union of its lines `lines`.
pub(crate) fn run_rect(lines: &[[Pos2; 4]]) -> Rect {
    lines
        .iter()
        .map(bounds)
        .fold(Rect::NOTHING, |all, line| all.union(line))
}

/// The colour of a link; none for one that carries no mark.
fn colour(style: &OverlayStyle, kind: LinkKind) -> Option<Color32> {
    match kind {
        LinkKind::Variable => Some(style.linked_variable),
        LinkKind::Data => Some(style.linked_data),
        LinkKind::Computed => Some(style.linked_computed),
        LinkKind::Elsewhere => None,
    }
}

/// The axis-aligned box around a line's corners.
fn bounds(q: &[Pos2; 4]) -> Rect {
    Rect::from_points(q)
}

/// A bracket at `x` from `top` to `bottom`, its arms toward `inward` (+1 right, -1 left).
fn bracket(x: f32, top: f32, bottom: f32, inward: f32) -> Vec<Pos2> {
    vec![
        pos2(x + inward * BRACKET_ARM, top),
        pos2(x, top),
        pos2(x, bottom),
        pos2(x + inward * BRACKET_ARM, bottom),
    ]
}

/// Where the label of `size` over a run stands and its pointer: its box, the side of it the
/// pointer stands on and the height of the pointer's tip. It is over the run, its left end at the
/// left bracket and the tip at the bracket's top; where the letters `before` would be covered it
/// is under the run, the tip at the bracket's bottom. `first` and `last` are the run's first and
/// last lines.
fn label_place(first: Rect, last: Rect, before: Option<Rect>, size: Vec2) -> (Rect, f32, f32) {
    let over = Rect::from_min_size(pos2(first.left(), first.top() - POINTER.1 - size.y), size);
    if before.is_some_and(|letters| letters.intersects(over)) {
        let under = Rect::from_min_size(pos2(last.left(), last.bottom() + POINTER.1), size);
        return (under, under.top(), last.bottom());
    }
    (over, over.bottom(), first.top())
}

/// Draws `marks` in `style`.
pub(crate) fn paint(marks: &[LinkedMark], painter: &Painter, style: &OverlayStyle) {
    for mark in marks {
        let Some(c) = colour(style, mark.kind) else {
            continue;
        };
        for q in &mark.lines {
            let r = bounds(q).expand2(vec2(REACH, 0.0));
            painter.rect_filled(r, 0.0, c.gamma_multiply(style.linked_fill));
        }
        let (Some(first), Some(last)) = (mark.lines.first(), mark.lines.last()) else {
            continue;
        };
        let (first, last) = (
            bounds(first).expand2(vec2(REACH, 0.0)),
            bounds(last).expand2(vec2(REACH, 0.0)),
        );
        for (x, top, bottom, inward) in [
            (first.left(), first.top(), first.bottom(), 1.0),
            (last.right(), last.top(), last.bottom(), -1.0),
        ] {
            let points = bracket(x, top, bottom, inward);
            painter.add(Shape::line(
                points.clone(),
                Stroke::new(BRACKET_STROKE + 2.0 * HALO, Color32::WHITE),
            ));
            painter.add(Shape::line(points, Stroke::new(BRACKET_STROKE, c)));
        }
        if let Some(label) = &mark.label {
            let font = FontId::proportional(LABEL_SIZE);
            let galley = painter.layout_no_wrap(label.clone(), font, Color32::WHITE);
            let size = galley.size() + vec2(2.0 * LABEL_PADDING.1, 2.0 * LABEL_PADDING.0);
            let (rect, side, tip) = label_place(first, last, mark.before, size);
            painter.rect_filled(rect, LABEL_RADIUS, c);
            let tip_x = rect.left() + POINTER.2 + POINTER.0 / 2.0;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(rect.left() + POINTER.2, side),
                    pos2(rect.left() + POINTER.2 + POINTER.0, side),
                    pos2(tip_x, tip),
                ],
                c,
                Stroke::NONE,
            ));
            painter.galley(
                rect.min + vec2(LABEL_PADDING.1, LABEL_PADDING.0),
                galley,
                Color32::WHITE,
            );
        }
    }
}

/// Outlines the changed runs `marks` in `style`, each with its label under its last line.
pub(crate) fn paint_changed(marks: &[ChangedMark], painter: &Painter, style: &OverlayStyle) {
    let c = style.changed;
    let stroke = Stroke::new(CHANGED_STROKE, c);
    for mark in marks {
        let boxes = mark.lines.iter().map(|q| bounds(q).expand(CHANGED_REACH));
        let mut last = None;
        for line in boxes {
            painter.rect_stroke(line, CHANGED_RADIUS, stroke, StrokeKind::Inside);
            last = Some(line);
        }
        let Some(last) = last else {
            continue;
        };
        let font = FontId::proportional(CHANGED_SIZE);
        let galley = painter.layout_no_wrap(mark.label.clone(), font, Color32::WHITE);
        let padding = vec2(CHANGED_PADDING.1, CHANGED_PADDING.0);
        // The label hangs from the outline's lower line, square where it meets its left end.
        let at = pos2(last.left(), last.bottom() - CHANGED_STROKE);
        let rect = Rect::from_min_size(at, galley.size() + 2.0 * padding);
        let corners = CornerRadius {
            nw: 0,
            ..CornerRadius::same(CHANGED_CORNER)
        };
        painter.rect_filled(rect, corners, c);
        painter.galley(rect.min + padding, galley, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::{POINTER, Rect, label_place, pos2, vec2};

    const RUN: Rect = Rect {
        min: pos2(100.0, 60.0),
        max: pos2(160.0, 80.0),
    };

    #[test]
    fn a_label_stands_over_its_run_with_its_pointer_at_the_brackets_top() {
        let size = vec2(90.0, 16.0);
        let (rect, side, tip) = label_place(RUN, RUN, None, size);
        assert_eq!(rect.min, pos2(100.0, 60.0 - POINTER.1 - 16.0));
        assert_eq!((side, tip), (rect.bottom(), 60.0));
        // The run's own line, read for a run on the first line, is under the label.
        assert_eq!(label_place(RUN, RUN, Some(RUN), size).0, rect);
        // So are letters of the line before that end left of the label.
        let short = Rect::from_min_max(pos2(0.0, 36.0), pos2(90.0, 56.0));
        assert_eq!(label_place(RUN, RUN, Some(short), size).0, rect);
    }

    #[test]
    fn a_label_that_would_cover_the_line_before_goes_under_the_run() {
        let size = vec2(90.0, 32.0);
        let before = Rect::from_min_max(pos2(0.0, 36.0), pos2(400.0, 56.0));
        // A run of two lines: under its last one.
        let last = Rect::from_min_max(pos2(0.0, 84.0), pos2(40.0, 104.0));
        let (rect, side, tip) = label_place(RUN, last, Some(before), size);
        assert_eq!(rect.min, pos2(0.0, 104.0 + POINTER.1));
        assert_eq!((side, tip), (rect.top(), 104.0));
    }
}
