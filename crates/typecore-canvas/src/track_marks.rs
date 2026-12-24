//! The heads of the columns and the rows of the grid selected: how long each is written to be,
//! the border between two of them a drag moves, and the button that adds one there. A secondary
//! press on a head is told to the owner of the canvas, which offers what can be done with that
//! column or row. While a border is dragged the two heads beside it and the line between their
//! cells show where they would stand; the items stay until the grid is laid out again.
//!
//! Sizes are screen points at every zoom. A frame reads the tracks of the one grid.

use egui::accesskit::{Action, ActionData};
use egui::{
    Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use typecore_draw::{NodeKey, Rect as PageRect};
use typecore_layout::Axis;

use crate::drag_tip::DragWords;
use crate::edit::{Dragged, Intent, Measure, NewTracks, TrackChange};
use crate::layout_marks::{LayoutLabels, LayoutMark, measured};
use crate::layout_preview;
use crate::place::PageLayout;
use crate::style::OverlayStyle;
use crate::transform::PageTransform;

/// A head's text size, the space beside the text, how thick a head is at the least, its corner
/// radius, and the space it leaves for the handles of the grid.
const TEXT_SIZE: f32 = 11.0;
const TEXT_PADDING: Vec2 = vec2(4.0, 2.0);
const THICK: f32 = 18.0;
const RADIUS: u8 = 2;
const APART: f32 = 8.0;
/// How thick at the least the area a border is taken in is.
const BORDER_REACH: f32 = 8.0;
/// The button that adds a track: how large it is, how far its middle stands from the heads, and
/// how long the strokes of its plus are.
const ADD_SIZE: f32 = 16.0;
const ADD_OUT: f32 = 7.0;
const ADD_PLUS: f32 = 8.0;

/// The head of a column or a row.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadMark {
    pub axis: Axis,
    /// Which of them it is, counted from zero.
    pub track: usize,
    pub rect: Rect,
    /// How long it is written to be (「비율 1」).
    pub text: String,
    /// What it is called (「2열 · 비율 1」).
    pub name: String,
    /// Whether it stands out: a drag changes it, or what can be done with it is offered.
    pub lit: bool,
}

/// The border between two neighbouring columns or rows.
#[derive(Clone, Debug, PartialEq)]
pub struct BorderMark {
    pub axis: Axis,
    /// The first of the two, counted from zero.
    pub border: usize,
    /// Where a press takes it, between the two heads.
    pub grab: Rect,
    /// Whether a drag moves it: only the source changes some lists of tracks.
    pub moves: bool,
    /// What it is called (「1열과 2열 사이 경계」), and how long the first of the two is, page px.
    pub name: String,
    pub first: f64,
    /// The button that adds a track here, and what it is called (「여기에 열 삽입(비율 1)」); none
    /// where only the source adds one.
    pub add: Option<(Rect, String)>,
    /// Whether the pointer rests on it, which shows the button.
    pub over: bool,
}

/// The heads of a grid and the borders between them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackMarks {
    pub heads: Vec<HeadMark>,
    pub borders: Vec<BorderMark>,
    /// Where the border a drag moves would run across the cells.
    pub moved: Option<[Pos2; 2]>,
}

/// A press on the head of a column or a row that asks what can be done with it.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackPressed {
    pub layout: NodeKey,
    pub axis: Axis,
    pub track: usize,
    /// The box of the head, in screen points.
    pub at: Rect,
}

/// What the owner of the canvas puts in words of the columns (`axis` across) and the rows (down)
/// of a grid. Each is counted from zero; `size` is how long one is written to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackSaid<'a> {
    /// The head of one.
    Head {
        axis: Axis,
        track: usize,
        size: &'a str,
    },
    /// The border after the `border`th.
    Border { axis: Axis, border: usize },
    /// One more, of the size of the one before it.
    Add { axis: Axis, size: &'a str },
}

/// What a press at a point finds of the heads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Headed {
    Head(TrackPressed),
    /// The border after a track, and whether a drag moves it.
    Border {
        layout: NodeKey,
        axis: Axis,
        border: usize,
        moves: bool,
    },
    /// The button that adds a track after another.
    Add {
        layout: NodeKey,
        axis: Axis,
        after: usize,
    },
}

impl Headed {
    /// What letting go of the button that adds a track asks for.
    pub(crate) fn asked(self) -> Option<Intent> {
        match self {
            Headed::Add {
                layout,
                axis,
                after,
            } => Some(Intent::Tracks {
                layout,
                axis,
                change: TrackChange::Add {
                    at: after + 1,
                    like: after,
                },
            }),
            Headed::Head(_) | Headed::Border { .. } => None,
        }
    }
}

/// A column or a row as it is headed.
struct Head {
    from: f64,
    to: f64,
    text: String,
    lit: bool,
}

/// The heads of the grid `key` of `layout` along `axis`, as `new` would leave them.
fn headed(
    layout: &PageLayout,
    key: &NodeKey,
    axis: Axis,
    labels: &LayoutLabels,
    new: Option<&NewTracks>,
) -> Vec<Head> {
    let mut heads: Vec<Head> = layout
        .tracks(key, axis)
        .into_iter()
        .map(|track| Head {
            from: track.from,
            to: track.to,
            text: labels.track(track.size, track.to - track.from),
            lit: false,
        })
        .collect();
    if let Some(new) = new.filter(|new| new.axis == axis)
        && let Some([one, two]) = heads.get_mut(new.border..new.border + 2)
    {
        one.to = one.from + new.first;
        two.from = two.to - new.second;
        one.text = labels.track(new.sizes[0], new.first);
        two.text = labels.track(new.sizes[1], new.second);
        if let Some((a, b)) = new.ratio {
            one.text = format!("{} · {a} : {b}", one.text);
        }
        (one.lit, two.lit) = (true, true);
    }
    heads
}

/// The heads of the grid `key` of `layout` drawn in `frame`, worded by `labels` and `words`,
/// placed by `t` and measured and kept in sight by `painter`, as `dragged` would leave them.
pub(crate) fn of(
    (layout, key, frame): (&PageLayout, &NodeKey, Rect),
    (labels, words): (&LayoutLabels, Option<&dyn DragWords>),
    dragged: Option<&Dragged>,
    t: &PageTransform,
    painter: &Painter,
) -> TrackMarks {
    let new = match dragged {
        Some(Dragged::Tracks(new)) if new.layout == *key => Some(new),
        _ => None,
    };
    let Some(grid) = layout.grid(key) else {
        return TrackMarks::default();
    };
    let clip = painter.clip_rect();
    let mut marks = TrackMarks::default();
    for axis in [Axis::Row, Axis::Column] {
        let heads = headed(layout, key, axis, labels, new);
        let wide = |text: &str| measured(painter, text, TEXT_SIZE).x + TEXT_PADDING.x * 2.0;
        // The heads of the rows stand side by side with them, as wide as their words.
        let thick = match axis {
            Axis::Row => THICK,
            Axis::Column => heads.iter().map(|h| wide(&h.text)).fold(THICK, f32::max),
        };
        let strip = strip(frame, axis, thick, clip);
        let on_screen = |from: f64, to: f64| match axis {
            Axis::Row => {
                let r = t.rect_to_screen(PageRect::new(from, 0.0, to - from, 0.0));
                Rect::from_x_y_ranges(r.x_range(), strip.y_range())
            }
            Axis::Column => {
                let r = t.rect_to_screen(PageRect::new(0.0, from, 0.0, to - from));
                Rect::from_x_y_ranges(strip.x_range(), r.y_range())
            }
        };
        let said = |said: TrackSaid<'_>, else_: &str| {
            words.map_or_else(|| else_.to_string(), |words| words.track(said))
        };
        let rects: Vec<Rect> = heads.iter().map(|h| on_screen(h.from, h.to)).collect();
        for (border, pair) in rects.windows(2).enumerate() {
            let size = &heads[border].text;
            let grab = between(pair[0], pair[1], axis);
            let adds = new.is_none() && grid.adds(axis, border + 1, border);
            marks.borders.push(BorderMark {
                axis,
                border,
                grab,
                moves: grid.reach(axis, border).is_some(),
                name: said(TrackSaid::Border { axis, border }, ""),
                first: heads[border].to - heads[border].from,
                add: adds.then(|| {
                    let tip = said(TrackSaid::Add { axis, size }, size);
                    (add_rect(grab, axis, clip), tip)
                }),
                over: false,
            });
            if new.is_some_and(|new| (new.axis, new.border) == (axis, border)) {
                let middle = grab.center();
                marks.moved = Some(match axis {
                    Axis::Row => [pos2(middle.x, grab.top()), pos2(middle.x, frame.bottom())],
                    Axis::Column => [pos2(grab.left(), middle.y), pos2(frame.right(), middle.y)],
                });
            }
        }
        for ((track, head), rect) in heads.into_iter().enumerate().zip(rects) {
            let size = &head.text;
            marks.heads.push(HeadMark {
                axis,
                track,
                rect,
                name: said(TrackSaid::Head { axis, track, size }, size),
                text: head.text,
                lit: head.lit,
            });
        }
    }
    marks
}

/// The strip `thick` points thick the heads along `axis` stand in: over the grid drawn in
/// `frame`, or left of it, or at the edge of `clip` where that is out of sight.
fn strip(frame: Rect, axis: Axis, thick: f32, clip: Rect) -> Rect {
    match axis {
        Axis::Row => {
            let top = (frame.top() - APART - thick).max(clip.top());
            Rect::from_min_size(pos2(frame.left(), top), vec2(frame.width(), thick))
        }
        Axis::Column => {
            let left = (frame.left() - APART - thick).max(clip.left());
            Rect::from_min_size(pos2(left, frame.top()), vec2(thick, frame.height()))
        }
    }
}

/// Where a press takes the border between the heads `one` and `two` along `axis`.
fn between(one: Rect, two: Rect, axis: Axis) -> Rect {
    let reach = |from: f32, to: f32| {
        let (middle, half) = (
            (from + to) / 2.0,
            ((to - from) / 2.0).max(BORDER_REACH / 2.0),
        );
        (middle - half, middle + half)
    };
    match axis {
        Axis::Row => {
            let (left, right) = reach(one.right(), two.left());
            Rect::from_x_y_ranges(left..=right, one.y_range())
        }
        Axis::Column => {
            let (top, bottom) = reach(one.bottom(), two.top());
            Rect::from_x_y_ranges(one.x_range(), top..=bottom)
        }
    }
}

/// Where the button that adds a track at the border `grab` stands: outside the heads, or inside
/// them where that is out of sight in `clip`.
fn add_rect(grab: Rect, axis: Axis, clip: Rect) -> Rect {
    let size = Vec2::splat(ADD_SIZE);
    let middle = grab.center();
    let (outside, inside) = match axis {
        Axis::Row => (
            pos2(middle.x, grab.top() - ADD_OUT),
            pos2(middle.x, grab.bottom() + ADD_OUT),
        ),
        Axis::Column => (
            pos2(grab.left() - ADD_OUT, middle.y),
            pos2(grab.right() + ADD_OUT, middle.y),
        ),
    };
    let rect = Rect::from_center_size(outside, size);
    match rect.left() >= clip.left() && rect.top() >= clip.top() {
        true => rect,
        false => Rect::from_center_size(inside, size),
    }
}

/// The heads of `layouts` with the grid each is of.
fn drawn(layouts: &[LayoutMark]) -> impl Iterator<Item = (&NodeKey, &TrackMarks)> {
    layouts.iter().map(|l| (&l.key, &l.tracks))
}

/// What of the heads of `layouts` the screen point `p` is on: a button that adds a track, a
/// border, then a head.
pub(crate) fn at(layouts: &[LayoutMark], p: Pos2) -> Option<Headed> {
    drawn(layouts).find_map(|(layout, marks)| {
        let add = |b: &&BorderMark| b.add.as_ref().is_some_and(|(rect, _)| rect.contains(p));
        let borders = &marks.borders;
        if let Some(b) = borders.iter().find(add) {
            return Some(Headed::Add {
                layout: layout.clone(),
                axis: b.axis,
                after: b.border,
            });
        }
        if let Some(b) = borders.iter().find(|b| b.grab.contains(p)) {
            return Some(Headed::Border {
                layout: layout.clone(),
                axis: b.axis,
                border: b.border,
                moves: b.moves,
            });
        }
        let head = marks.heads.iter().find(|h| h.rect.contains(p))?;
        Some(Headed::Head(pressed(layout, head)))
    })
}

fn pressed(layout: &NodeKey, head: &HeadMark) -> TrackPressed {
    TrackPressed {
        layout: layout.clone(),
        axis: head.axis,
        track: head.track,
        at: head.rect,
    }
}

/// Marks in `layouts` the border the pointer rests on at `p`, and the head whose offers are
/// `open`.
pub(crate) fn rest(layouts: &mut [LayoutMark], p: Option<Pos2>, open: Option<&TrackPressed>) {
    for layout in layouts {
        for b in &mut layout.tracks.borders {
            let on = |p: Pos2| {
                b.grab.contains(p) || b.add.as_ref().is_some_and(|(rect, _)| rect.contains(p))
            };
            b.over = p.is_some_and(on);
        }
        let Some(open) = open.filter(|open| open.layout == layout.key) else {
            continue;
        };
        for head in &mut layout.tracks.heads {
            head.lit |= (head.axis, head.track) == (open.axis, open.track);
        }
    }
}

/// What is said while the pointer rests at `p` on a button that adds a track, or on a head too
/// short for its words, with the box it is drawn in.
pub(crate) fn note(
    layouts: &[LayoutMark],
    p: Pos2,
    painter: &Painter,
    style: &OverlayStyle,
) -> Option<(Rect, Vec<String>)> {
    let (about, said) = drawn(layouts).find_map(|(_, marks)| {
        let mut adds = marks.borders.iter().filter_map(|b| b.add.as_ref());
        if let Some((rect, tip)) = adds.find(|(rect, _)| rect.contains(p)) {
            return Some((*rect, tip.clone()));
        }
        let mut heads = marks.heads.iter();
        let head = heads.find(|h| h.rect.contains(p) && !fits(h, painter))?;
        Some((head.rect, head.text.clone()))
    })?;
    let lines = vec![said];
    let rect = layout_preview::words_rect(painter, about, None, &lines, style);
    Some((rect, lines))
}

/// Whether the words of `head` have room in it.
fn fits(head: &HeadMark, painter: &Painter) -> bool {
    let size = measured(painter, &head.text, TEXT_SIZE);
    size.x + TEXT_PADDING.x <= head.rect.width() && size.y <= head.rect.height()
}

/// Draws `marks` in `style`.
pub(crate) fn paint(marks: &TrackMarks, painter: &Painter, style: &OverlayStyle) {
    for head in &marks.heads {
        let (fill, words) = match head.lit {
            true => (style.layout, Color32::WHITE),
            false => (style.layout_value_fill, style.layout_value),
        };
        painter.rect(
            head.rect,
            CornerRadius::same(RADIUS),
            fill,
            Stroke::new(style.stroke, style.layout),
            StrokeKind::Inside,
        );
        if fits(head, painter) {
            painter.text(
                head.rect.center(),
                egui::Align2::CENTER_CENTER,
                &head.text,
                FontId::proportional(TEXT_SIZE),
                words,
            );
        }
    }
    if let Some(line) = marks.moved {
        painter.line_segment(line, Stroke::new(style.strong_stroke, style.layout));
    }
    for border in marks.borders.iter().filter(|b| b.over) {
        if border.moves {
            let r = border.grab;
            let line = match border.axis {
                Axis::Row => [r.center_top(), r.center_bottom()],
                Axis::Column => [r.left_center(), r.right_center()],
            };
            painter.line_segment(line, Stroke::new(style.strong_stroke, style.layout));
        }
        let Some((rect, _)) = &border.add else {
            continue;
        };
        let middle = rect.center();
        painter.circle_filled(middle, ADD_SIZE / 2.0, style.layout);
        let stroke = Stroke::new(style.frame_stroke, Color32::WHITE);
        let half = ADD_PLUS / 2.0;
        for arm in [vec2(half, 0.0), vec2(0.0, half)] {
            painter.line_segment([middle - arm, middle + arm], stroke);
        }
    }
}

/// The id of the node a head, a border (`what`) of the grid `layout` is read by under the canvas
/// `parent`.
fn node(parent: Id, layout: &NodeKey, what: &str, axis: Axis, track: usize) -> Id {
    parent.with(("track", layout.as_str(), what, axis, track))
}

const HEAD: &str = "head";
const BORDER: &str = "border";
const ADD: &str = "add";

/// Publishes the heads of `layouts` to assistive technology under the canvas `parent`: a button a
/// head, a slider a border a drag moves, in the unit of `labels`, and a button that adds a track
/// there. They sense no press of their own, which the canvas takes.
pub(crate) fn publish(
    ui: &mut Ui,
    parent: Id,
    layouts: &[LayoutMark],
    (labels, measure): (&LayoutLabels, Measure),
) {
    let mut child = |id: Id, at: Rect, info: WidgetInfo| {
        let response = ui
            .new_child(UiBuilder::new().max_rect(at).accessibility_parent(parent))
            .interact(at, id, Sense::hover());
        response.widget_info(move || info.clone());
    };
    for (layout, marks) in drawn(layouts) {
        for head in &marks.heads {
            let id = node(parent, layout, HEAD, head.axis, head.track);
            child(
                id,
                head.rect,
                WidgetInfo::selected(Role::Button, true, head.lit, &head.name),
            );
        }
        for b in &marks.borders {
            if b.moves {
                let id = node(parent, layout, BORDER, b.axis, b.border);
                let value = b.first * labels.per_px;
                child(id, b.grab, WidgetInfo::slider(true, value, &b.name));
            }
            if let Some((rect, tip)) = &b.add {
                let id = node(parent, layout, ADD, b.axis, b.border);
                child(id, *rect, WidgetInfo::labeled(Role::Button, true, tip));
            }
        }
    }
    for (layout, marks) in drawn(layouts) {
        for head in &marks.heads {
            let id = node(parent, layout, HEAD, head.axis, head.track);
            ui.ctx().accesskit_node_builder(id, |node| {
                node.add_action(Action::Click);
                node.add_action(Action::ShowContextMenu);
            });
        }
        for b in &marks.borders {
            if b.moves {
                let id = node(parent, layout, BORDER, b.axis, b.border);
                ui.ctx().accesskit_node_builder(id, |node| {
                    node.set_min_numeric_value(0.0);
                    node.set_numeric_value_step(measure.step);
                    node.add_action(Action::SetValue);
                    node.add_action(Action::Increment);
                    node.add_action(Action::Decrement);
                });
            }
            if b.add.is_some() {
                let id = node(parent, layout, ADD, b.axis, b.border);
                ui.ctx()
                    .accesskit_node_builder(id, |node| node.add_action(Action::Click));
            }
        }
    }
}

/// The head assistive technology pressed this frame.
pub(crate) fn asked(ui: &Ui, parent: Id, layouts: &[LayoutMark]) -> Option<TrackPressed> {
    drawn(layouts).find_map(|(layout, marks)| {
        let head = marks.heads.iter().find(|h| {
            let id = node(parent, layout, HEAD, h.axis, h.track);
            ui.input(|i| {
                i.has_accesskit_action_request(id, Action::Click)
                    || i.has_accesskit_action_request(id, Action::ShowContextMenu)
            })
        })?;
        Some(pressed(layout, head))
    })
}

/// What assistive technology asked of the borders of `layouts` this frame, `layout` being the
/// page's, `labels` and `measure` as [`publish`] read them.
pub(crate) fn changed(
    ui: &Ui,
    parent: Id,
    layouts: &[LayoutMark],
    layout: &PageLayout,
    (labels, measure): (&LayoutLabels, Measure),
) -> Option<Intent> {
    drawn(layouts).find_map(|(grid, marks)| {
        marks.borders.iter().find_map(|b| {
            let add = node(parent, grid, ADD, b.axis, b.border);
            if b.add.is_some() && ui.input(|i| i.has_accesskit_action_request(add, Action::Click)) {
                return Headed::Add {
                    layout: grid.clone(),
                    axis: b.axis,
                    after: b.border,
                }
                .asked();
            }
            if !b.moves {
                return None;
            }
            let id = node(parent, grid, BORDER, b.axis, b.border);
            let (steps, value) = ui.input(|i| {
                let count = |action| i.num_accesskit_action_requests(id, action) as f64;
                let value = i
                    .accesskit_action_requests(id, Action::SetValue)
                    .filter_map(|request| match request.data {
                        Some(ActionData::NumericValue(value)) => Some(value),
                        _ => None,
                    })
                    .last();
                (count(Action::Increment) - count(Action::Decrement), value)
            });
            let first = match value {
                Some(value) => measure.rounded(value / labels.per_px, false),
                None if steps != 0.0 => {
                    measure.rounded(b.first + steps * measure.step / measure.per_px, true)
                }
                None => return None,
            };
            layout.border_to(grid, b.axis, b.border, first)?.asked()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f32, y: f32, right: f32, bottom: f32) -> Rect {
        Rect::from_min_max(pos2(x, y), pos2(right, bottom))
    }

    /// The heads stand outside the grid with the space its handles need, and at the edge of what
    /// is in sight where the grid begins past it.
    #[test]
    fn the_heads_stand_outside_the_grid_where_that_is_in_sight() {
        let clip = area(0.0, 0.0, 800.0, 600.0);
        let frame = area(100.0, 90.0, 400.0, 300.0);
        assert_eq!(
            strip(frame, Axis::Row, 18.0, clip),
            area(100.0, 64.0, 400.0, 82.0)
        );
        assert_eq!(
            strip(frame, Axis::Column, 40.0, clip),
            area(52.0, 90.0, 92.0, 300.0)
        );
        let near = area(10.0, 10.0, 400.0, 300.0);
        assert_eq!(strip(near, Axis::Row, 18.0, clip).top(), 0.0);
        assert_eq!(strip(near, Axis::Column, 40.0, clip).left(), 0.0);
    }

    /// Two tracks with no gap between them leave a border as wide to take as a pointer needs, and
    /// the button beside it stands inside the heads where there is no room outside.
    #[test]
    fn a_border_can_be_taken_where_two_tracks_touch() {
        let clip = area(0.0, 0.0, 800.0, 600.0);
        let (one, two) = (area(0.0, 40.0, 100.0, 58.0), area(100.0, 40.0, 200.0, 58.0));
        let grab = between(one, two, Axis::Row);
        assert_eq!(grab, area(96.0, 40.0, 104.0, 58.0));
        let wide = between(one, area(130.0, 40.0, 200.0, 58.0), Axis::Row);
        assert_eq!(wide, area(100.0, 40.0, 130.0, 58.0));

        assert_eq!(add_rect(grab, Axis::Row, clip).center(), pos2(100.0, 33.0));
        let high = grab.translate(vec2(0.0, -40.0));
        assert_eq!(add_rect(high, Axis::Row, clip).center(), pos2(100.0, 25.0));
    }
}
