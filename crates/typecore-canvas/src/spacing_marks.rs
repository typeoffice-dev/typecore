//! The gaps and the padding of the layout selected: the band and the value of each of its gaps,
//! and a small handle on the inner side of each of its paddings. A drag of a band changes the
//! gaps, one of a handle the padding; while it runs they are drawn as it would leave them, and
//! the items stay where the build put them. Assistive technology reads each as a slider, by
//! which it changes it too.
//!
//! Sizes are screen points at every zoom.

use egui::accesskit::{Action, ActionData};
use egui::{
    CornerRadius, FontId, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder,
    Vec2, WidgetInfo, pos2, vec2,
};
use typecore_draw::NodeKey;
use typecore_layout::Axis;

use crate::edit::{
    Dragged, Edge, Intent, Measure, NewGap, NewPadding, gap_limit, gap_to, padding_to,
};
use crate::layout_marks::{LayoutLabels, LayoutMark, measured};
use crate::place::{Gap, PageLayout};
use crate::style::OverlayStyle;
use crate::transform::PageTransform;

/// A gap's value: its text size, and the padding and corner radius of the box it stands in
/// where the band has no room for it.
const GAP_SIZE: f32 = 11.0;
const GAP_PADDING: Vec2 = vec2(3.0, 0.0);
const GAP_RADIUS: f32 = 3.0;
/// How far apart the strokes of the hatching over overlapping items are.
const HATCH: f32 = 8.0;
/// How thick at the least the area a band is taken in is: a gap of no length has one too.
const GAP_REACH: f32 = 6.0;

/// The handle of a padding: how long it is along its edge and how thick, how far past it a press
/// still takes it, and how far inside the frame it stands where there is no padding.
const HANDLE: Vec2 = vec2(16.0, 4.0);
const HANDLE_REACH: f32 = 4.0;
const HANDLE_INSIDE: f32 = 10.0;
/// How large a layout is at the least that has room for the handles of its padding.
const HANDLES_ROOM: f32 = 40.0;

/// A gap of the layout selected: its band and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct GapMark {
    /// The axis the two items stand apart along.
    pub axis: Axis,
    pub band: Rect,
    pub overlaps: bool,
    /// Where the value is centred.
    pub at: Pos2,
    pub text: String,
    /// What it is called (「가로 배치 · 간격」), and how long the layout keeps it, page px: the
    /// band can be longer, by the room its items leave and their margins.
    pub name: String,
    pub gap: f64,
    /// The length it has to be longer than, page px.
    pub limit: f64,
}

/// The padding inside one edge of the layout selected.
#[derive(Clone, Debug, PartialEq)]
pub struct PaddingMark {
    pub edge: Edge,
    /// What it is called (「가로 배치 · 위쪽 안쪽 여백」), and how wide it is, page px.
    pub name: String,
    pub padding: f64,
    /// The handle that drags it.
    pub handle: Rect,
    /// The area it covers, while a drag changes it.
    pub area: Option<Rect>,
}

impl GapMark {
    /// Whether it takes up no room: such a gap is not drawn, and is dragged from nothing.
    fn is_empty(&self) -> bool {
        self.axis.of((self.band.width(), self.band.height())) <= 0.0
    }

    /// The area a press takes it in.
    fn reach(&self) -> Rect {
        let more = |length: f32| ((GAP_REACH - length) / 2.0).max(0.0);
        self.band.expand2(match self.axis {
            Axis::Row => vec2(more(self.band.width()), 0.0),
            Axis::Column => vec2(0.0, more(self.band.height())),
        })
    }
}

/// The gaps of the layout `key`, each with its value where no band across it is, as `dragged`
/// would leave them.
pub(crate) fn gaps(
    layout: &PageLayout,
    key: &NodeKey,
    labels: &LayoutLabels,
    dragged: Option<&Dragged>,
    t: &PageTransform,
) -> Vec<GapMark> {
    let new = match dragged {
        Some(Dragged::Gap(new)) if new.layout == *key => Some(new),
        _ => None,
    };
    let longer = |new: &NewGap, axis: Axis| {
        let changes = new.axis.is_none_or(|changed| changed == axis);
        let was = layout.gap_along(key, axis).filter(|_| changes);
        was.map_or(0.0, |was| new.gap - was)
    };
    let gaps: Vec<Gap> = layout
        .gaps(key)
        .into_iter()
        .map(|gap| new.map_or(gap, |new| gap.longer(longer(new, gap.axis))))
        .collect();
    let one = layout.has_one_gap(key);
    let name = |axis: Axis| {
        let gap = match (one, axis) {
            (true, _) => &labels.gap,
            (false, Axis::Row) => &labels.gaps[0],
            (false, Axis::Column) => &labels.gaps[1],
        };
        layout
            .layout(key)
            .map_or_else(String::new, |l| labels.named(l.form, Some(gap)))
    };
    let bands: Vec<(Axis, Rect)> = gaps
        .iter()
        .map(|g| (g.axis, t.rect_to_screen(g.area)))
        .collect();
    gaps.iter()
        .zip(&bands)
        .map(|(gap, (axis, band))| {
            let crossed = |from: f32, to: f32, starts: fn(&Rect) -> f32| {
                bands
                    .iter()
                    .filter(|(other, r)| other != axis && r.intersects(*band))
                    .map(|(_, r)| starts(r))
                    .filter(|at| *at > from)
                    .fold(to, f32::min)
            };
            let at = match axis {
                Axis::Row => {
                    let end = crossed(band.top(), band.bottom(), Rect::top);
                    pos2(band.center().x, (band.top() + end) / 2.0)
                }
                Axis::Column => {
                    let end = crossed(band.left(), band.right(), Rect::left);
                    pos2((band.left() + end) / 2.0, band.center().y)
                }
            };
            GapMark {
                axis: *axis,
                band: *band,
                overlaps: gap.overlaps,
                at,
                text: labels.gap_text(gap.length()),
                name: name(*axis),
                gap: layout.gap_along(key, *axis).unwrap_or_default(),
                limit: gap_limit(layout, key, *axis),
            }
        })
        .collect()
}

/// The paddings of the layout `key`, as `dragged` would leave them; none for a layout drawn too
/// small to hold their handles.
pub(crate) fn paddings(
    layout: &PageLayout,
    key: &NodeKey,
    labels: Option<&LayoutLabels>,
    dragged: Option<&Dragged>,
    t: &PageTransform,
) -> Vec<PaddingMark> {
    let new = match dragged {
        Some(Dragged::Padding(new)) if new.layout == *key => Some(new),
        _ => None,
    };
    let frame = layout.plan(key).and_then(|plan| layout.frame(plan));
    let (Some(frame), Some(padding)) = (frame, layout.padding(key)) else {
        return Vec::new();
    };
    let frame = t.rect_to_screen(frame);
    if frame.width() < HANDLES_ROOM || frame.height() < HANDLES_ROOM {
        return Vec::new();
    }
    let changed =
        |new: &NewPadding, edge: Edge| new.edge.is_none_or(|e| e == edge).then_some(new.padding);
    let name = |edge: Edge| match (labels, layout.layout(key)) {
        (Some(labels), Some(l)) => labels.named(l.form, Some(&labels.paddings[edge.index()])),
        _ => String::new(),
    };
    Edge::ALL
        .into_iter()
        .zip(padding)
        .map(|(edge, padding)| {
            let dragged = new.and_then(|new| changed(new, edge));
            let length = dragged.unwrap_or(padding) as f32 * t.scale;
            PaddingMark {
                edge,
                name: name(edge),
                padding,
                handle: handle(frame, edge, length),
                area: dragged.map(|_| strip(frame, edge, length)),
            }
        })
        .collect()
}

/// The strip `length` wide inside `edge` of `frame`.
fn strip(frame: Rect, edge: Edge, length: f32) -> Rect {
    let mut r = frame;
    match edge {
        Edge::Top => r.max.y = r.min.y + length,
        Edge::Right => r.min.x = r.max.x - length,
        Edge::Bottom => r.min.y = r.max.y - length,
        Edge::Left => r.max.x = r.min.x + length,
    }
    r
}

/// The handle of a padding `length` wide inside `edge` of `frame`: on its inner side, and far
/// enough inside the frame to leave the handles of the frame free.
fn handle(frame: Rect, edge: Edge, length: f32) -> Rect {
    let inner = strip(frame, edge, length.max(HANDLE_INSIDE));
    let (at, size) = match edge {
        Edge::Top => (inner.center_bottom(), HANDLE),
        Edge::Right => (inner.left_center(), HANDLE.yx()),
        Edge::Bottom => (inner.center_top(), HANDLE),
        Edge::Left => (inner.right_center(), HANDLE.yx()),
    };
    Rect::from_center_size(at, size)
}

/// The padding of `layouts` whose handle the screen point `p` is on, with its layout.
pub(crate) fn padding_at(layouts: &[LayoutMark], p: Pos2) -> Option<(&NodeKey, Edge)> {
    layouts.iter().find_map(|l| {
        let on = |mark: &&PaddingMark| mark.handle.expand(HANDLE_REACH).contains(p);
        l.paddings.iter().find(on).map(|mark| (&l.key, mark.edge))
    })
}

/// The axis of the gap of `layouts` whose band the screen point `p` is on, with its layout.
pub(crate) fn gap_at(layouts: &[LayoutMark], p: Pos2) -> Option<(&NodeKey, Axis)> {
    layouts.iter().filter(|l| l.spaced).find_map(|l| {
        let on = l.gaps.iter().find(|gap| gap.reach().contains(p));
        on.map(|gap| (&l.key, gap.axis))
    })
}

/// A length of the layout selected a drag changes, as assistive technology reads it.
struct Slider<'a> {
    key: &'a NodeKey,
    length: Length,
    /// Where it is dragged.
    at: Rect,
    name: &'a str,
    /// How long it is, and the length it is never shorter than, page px.
    px: f64,
    least: f64,
}

/// Which length of a layout a [`Slider`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Length {
    Gap(Axis),
    Padding(Edge),
}

impl Slider<'_> {
    /// The id of the node it is read by under the canvas `parent`.
    fn node(&self, parent: Id) -> Id {
        parent.with(("spacing", self.key, self.length))
    }

    /// What making it `px` page px long asks for.
    fn asked(&self, layout: &PageLayout, px: f64, measure: Measure) -> Option<Intent> {
        match self.length {
            Length::Gap(axis) => gap_to(layout, (self.key, axis), px, Some(measure))?.asked(),
            Length::Padding(edge) => padding_to(layout, self.key, (edge, false), px)?.asked(),
        }
    }
}

/// The lengths of `layouts` a drag changes: the gap along each axis by its first band, or the one
/// gap of a layout that keeps the same both ways, and the four paddings.
fn sliders(layouts: &[LayoutMark]) -> impl Iterator<Item = Slider<'_>> {
    layouts.iter().filter(|l| l.spaced).flat_map(|l| {
        let first = |(i, gap): &(usize, &GapMark)| {
            l.gaps[..*i].iter().all(|before| before.name != gap.name)
        };
        let gaps = l
            .gaps
            .iter()
            .enumerate()
            .filter(first)
            .map(|(_, gap)| Slider {
                key: &l.key,
                length: Length::Gap(gap.axis),
                at: gap.reach(),
                name: &gap.name,
                px: gap.gap,
                least: gap.limit,
            });
        let paddings = l.paddings.iter().map(|padding| Slider {
            key: &l.key,
            length: Length::Padding(padding.edge),
            at: padding.handle,
            name: &padding.name,
            px: padding.padding,
            least: 0.0,
        });
        gaps.chain(paddings)
    })
}

/// Publishes the gaps and the paddings of `layouts` to assistive technology under the canvas
/// `parent`: sliders in the unit of `labels`, a step as long as `measure` goes with ⇧ held. They
/// sense no press of their own, which the canvas takes.
pub(crate) fn publish(
    ui: &mut Ui,
    parent: Id,
    layouts: &[LayoutMark],
    labels: &LayoutLabels,
    measure: Measure,
) {
    for slider in sliders(layouts) {
        let (at, name) = (slider.at, slider.name.to_string());
        let value = slider.px * labels.per_px;
        let least = match slider.length {
            Length::Gap(_) => measure.above(slider.least) * labels.per_px,
            Length::Padding(_) => slider.least * labels.per_px,
        };
        let response = ui
            .new_child(UiBuilder::new().max_rect(at).accessibility_parent(parent))
            .interact(at, slider.node(parent), Sense::hover());
        response.widget_info(move || WidgetInfo::slider(true, value, &name));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_min_numeric_value(least);
            node.set_numeric_value_step(measure.step);
            node.add_action(Action::SetValue);
            node.add_action(Action::Increment);
            if value > least {
                node.add_action(Action::Decrement);
            }
        });
    }
}

/// What assistive technology asked of the gaps and the paddings of `layouts` this frame, `layout`
/// being the page's, `labels` and `measure` as [`publish`] read them.
pub(crate) fn asked(
    ui: &Ui,
    parent: Id,
    layouts: &[LayoutMark],
    layout: &PageLayout,
    (labels, measure): (&LayoutLabels, Measure),
) -> Option<Intent> {
    sliders(layouts).find_map(|slider| {
        let id = slider.node(parent);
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
        let px = match value {
            Some(value) => measure.rounded(value / labels.per_px, false),
            None if steps != 0.0 => {
                measure.rounded(slider.px + steps * measure.step / measure.per_px, true)
            }
            None => return None,
        };
        slider.asked(layout, px, measure)
    })
}

/// Draws the bands of the gaps of `layout` in `style`, and the paddings a drag changes.
pub(crate) fn paint_areas(layout: &LayoutMark, painter: &Painter, style: &OverlayStyle) {
    for padding in &layout.paddings {
        let Some(area) = padding.area else {
            continue;
        };
        painter.rect_filled(area, 0.0, style.accent.gamma_multiply(style.layout_fill));
        let edge = match padding.edge {
            Edge::Top => [area.left_bottom(), area.right_bottom()],
            Edge::Right => [area.left_top(), area.left_bottom()],
            Edge::Bottom => [area.left_top(), area.right_top()],
            Edge::Left => [area.right_top(), area.right_bottom()],
        };
        painter.extend(Shape::dashed_line(
            &edge,
            Stroke::new(style.stroke, style.accent),
            style.dash.0,
            style.dash.1,
        ));
    }
    for gap in layout.gaps.iter().filter(|gap| !gap.is_empty()) {
        paint_gap(gap, painter, style);
    }
}

/// Draws the handles of the paddings of `layout` in `style`.
pub(crate) fn paint_handles(layout: &LayoutMark, painter: &Painter, style: &OverlayStyle) {
    for padding in &layout.paddings {
        painter.rect(
            padding.handle,
            CornerRadius::same((HANDLE.y / 2.0) as u8),
            style.accent,
            Stroke::new(style.stroke, style.handle_fill),
            StrokeKind::Outside,
        );
    }
}

/// One gap: its band tinted between dashed edges, hatched where the items overlap, and its
/// value, in a box of its own where the band has no room for it.
fn paint_gap(gap: &GapMark, painter: &Painter, style: &OverlayStyle) {
    let r = gap.band;
    painter.rect_filled(r, 0.0, style.layout.gamma_multiply(style.layout_fill));
    if gap.overlaps {
        let inside = painter.with_clip_rect(r.intersect(painter.clip_rect()));
        let stroke = Stroke::new(
            style.stroke,
            style.layout.gamma_multiply(style.layout_outer),
        );
        let mut x = r.left() - r.height();
        while x < r.right() {
            inside.line_segment([pos2(x, r.bottom()), pos2(x + r.height(), r.top())], stroke);
            x += HATCH;
        }
    }
    let edges = match gap.axis {
        Axis::Row => [
            [r.left_top(), r.left_bottom()],
            [r.right_top(), r.right_bottom()],
        ],
        Axis::Column => [
            [r.left_top(), r.right_top()],
            [r.left_bottom(), r.right_bottom()],
        ],
    };
    for edge in edges {
        painter.extend(Shape::dashed_line(
            &edge,
            Stroke::new(style.stroke, style.layout),
            style.dash.0,
            style.dash.1,
        ));
    }
    let size = measured(painter, &gap.text, GAP_SIZE) + GAP_PADDING * 2.0;
    if size.x > r.width() || size.y > r.height() {
        let chip = Rect::from_center_size(gap.at, size);
        painter.rect(
            chip,
            GAP_RADIUS,
            style.layout_value_fill,
            Stroke::new(style.stroke, style.layout_value_edge),
            StrokeKind::Inside,
        );
    }
    painter.text(
        gap.at,
        egui::Align2::CENTER_CENTER,
        &gap.text,
        FontId::proportional(GAP_SIZE),
        style.layout_value,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Rangef;

    fn gap(axis: Axis, band: Rect) -> GapMark {
        GapMark {
            axis,
            band,
            overlaps: false,
            at: band.center(),
            text: String::new(),
            name: String::new(),
            gap: 0.0,
            limit: 0.0,
        }
    }

    /// A gap of no length is not drawn and still has an area to be dragged from; one as thick as
    /// the reach is taken in its band alone.
    #[test]
    fn a_gap_of_no_length_is_still_taken() {
        let none = Rect::from_min_max(pos2(50.0, 10.0), pos2(50.0, 90.0));
        let mark = gap(Axis::Row, none);
        assert!(mark.is_empty());
        assert_eq!(mark.reach().x_range(), Rangef::new(47.0, 53.0));
        assert_eq!(mark.reach().y_range(), none.y_range());
        let wide = Rect::from_min_max(pos2(10.0, 50.0), pos2(90.0, 70.0));
        let mark = gap(Axis::Column, wide);
        assert!(!mark.is_empty());
        assert_eq!(mark.reach(), wide);
    }

    /// The handle stands on the inner side of its padding, across the middle of its edge, and
    /// ten points inside the frame where the padding is narrower.
    #[test]
    fn a_padding_has_its_handle_on_its_inner_side() {
        let frame = Rect::from_min_max(pos2(100.0, 100.0), pos2(300.0, 200.0));
        for (edge, length, at) in [
            (Edge::Top, 20.0, (200.0, 120.0)),
            (Edge::Top, 0.0, (200.0, 110.0)),
            (Edge::Right, 20.0, (280.0, 150.0)),
            (Edge::Bottom, 4.0, (200.0, 190.0)),
            (Edge::Left, 30.0, (130.0, 150.0)),
        ] {
            let r = handle(frame, edge, length);
            assert_eq!((r.center().x, r.center().y), at, "{edge:?} {length}");
            let along = edge.axis().of((r.height(), r.width()));
            let across = edge.axis().of((r.width(), r.height()));
            assert_eq!((along, across), (HANDLE.x, HANDLE.y), "{edge:?}");
        }
    }
}
