//! The button at the end of a layout whose items are all calls of one component: a press puts one
//! more of it after the last. It shows while the pointer is over the end of the last item or on
//! the way to the button, and never during a drag; assistive technology reads it wherever the
//! layout is marked. A press is told to the owner of the canvas, which writes the item, and
//! changes no selection.
//!
//! Sizes are screen points at every zoom. A frame reads the last item of the layouts it marks,
//! never the document.

use egui::accesskit::Action;
use egui::{
    Color32, Id, Painter, Pos2, Rect, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use typecore_draw::NodeKey;
use typecore_layout::Axis;

use crate::drag_tip::DragWords;
use crate::layout_marks::LayoutMark;
use crate::layout_preview;
use crate::place::PageLayout;
use crate::style::OverlayStyle;
use crate::transform::PageTransform;

/// How large the button is, and how long the strokes of its plus are.
const SIZE: f32 = 22.0;
const PLUS: f32 = 10.0;
/// The space between the last item and the button, which leaves the item's handles free.
const APART: f32 = 8.0;
/// How much of the end of the last item shows the button.
const END: f32 = 8.0;

/// The button that puts one more of the same component at the end of a layout.
#[derive(Clone, Debug, PartialEq)]
pub struct MoreMark {
    pub rect: Rect,
    /// Where the pointer shows it: the end of the last item, the button, and what is between.
    pub reach: Rect,
    /// What it is called (「「실적 카드」 하나 더 넣기」).
    pub tip: String,
    /// Whether the pointer is in reach of it, which draws it.
    pub over: bool,
}

/// The button of the layout `key` of `layout`, called by `words`, placed by `t` and kept in sight
/// of `clip`; none where the items are not all calls of one component.
pub(crate) fn of(
    layout: &PageLayout,
    key: &NodeKey,
    words: &dyn DragWords,
    t: &PageTransform,
    clip: Rect,
) -> Option<MoreMark> {
    let component = layout.component_of_items(key)?;
    let (rect, reach) = placed(layout, key, t, clip)?;
    Some(MoreMark {
        rect,
        reach,
        tip: words.one_more(component),
        over: false,
    })
}

/// Where the button of the layout `key` stands, and where the pointer shows it.
fn placed(
    layout: &PageLayout,
    key: &NodeKey,
    t: &PageTransform,
    clip: Rect,
) -> Option<(Rect, Rect)> {
    let (axis, last) = layout.last_item(key)?;
    let last = t.rect_to_screen(last);
    last.intersects(clip).then(|| beside(last, axis, clip))
}

/// The button past the end of `last` along `axis`, in sight of `clip`, and its reach.
fn beside(last: Rect, axis: Axis, clip: Rect) -> (Rect, Rect) {
    let size = vec2(SIZE, SIZE);
    let out = APART + SIZE / 2.0;
    let seen = last.intersect(clip);
    let (middle, end) = match axis {
        Axis::Row => (
            pos2(last.right() + out, seen.center().y),
            Rect::from_min_max(pos2(last.right() - END, last.top()), last.max),
        ),
        Axis::Column => (
            pos2(seen.center().x, last.bottom() + out),
            Rect::from_min_max(pos2(last.left(), last.bottom() - END), last.max),
        ),
    };
    let half = SIZE / 2.0;
    let middle = pos2(
        middle.x.min(clip.right() - half).max(clip.left() + half),
        middle.y.min(clip.bottom() - half).max(clip.top() + half),
    );
    let rect = Rect::from_center_size(middle, size);
    (rect, end.intersect(last).union(rect))
}

/// The layout of `layout` whose button's reach the screen point `p` is in, of several the one
/// that lies deepest.
pub(crate) fn reached<'a>(
    layout: &'a PageLayout,
    p: Pos2,
    t: &PageTransform,
    clip: Rect,
) -> Option<&'a NodeKey> {
    let in_reach =
        |key: &&NodeKey| placed(layout, key, t, clip).is_some_and(|(_, reach)| reach.contains(p));
    let depth = |key: &&NodeKey| layout.plan(key).map_or(0, |plan| plan.path.len());
    layout.of_one_component().filter(in_reach).max_by_key(depth)
}

/// The buttons of `layouts` with the layout each is of, the one drawn last first.
fn drawn(layouts: &[LayoutMark]) -> impl Iterator<Item = (&NodeKey, &MoreMark)> {
    let layouts = layouts.iter().rev();
    layouts.filter_map(|l| l.more.as_ref().map(|mark| (&l.key, mark)))
}

/// The layout whose button the screen point `p` is on.
pub(crate) fn at(layouts: &[LayoutMark], p: Pos2) -> Option<&NodeKey> {
    drawn(layouts)
        .find(|(_, mark)| mark.rect.contains(p))
        .map(|(layout, _)| layout)
}

/// Whether the screen point `p` shows a button of `layouts`.
pub(crate) fn near(layouts: &[LayoutMark], p: Pos2) -> bool {
    drawn(layouts).any(|(_, mark)| mark.reach.contains(p))
}

/// Marks the button of `layouts` the pointer at `p` shows: of two in reach, the one drawn last.
pub(crate) fn rest(layouts: &mut [LayoutMark], p: Option<Pos2>) {
    let mut marks = layouts.iter_mut().rev().filter_map(|l| l.more.as_mut());
    if let Some(mark) = marks.find(|mark| p.is_some_and(|p| mark.reach.contains(p))) {
        mark.over = true;
    }
}

/// What the button the pointer rests on at `p` is called, with the box it is drawn in.
pub(crate) fn note(
    layouts: &[LayoutMark],
    p: Pos2,
    painter: &Painter,
    style: &OverlayStyle,
) -> Option<(Rect, Vec<String>)> {
    let (_, mark) = drawn(layouts).find(|(_, mark)| mark.rect.contains(p))?;
    let lines = vec![mark.tip.clone()];
    let rect = layout_preview::words_rect(painter, mark.rect, None, &lines, style);
    Some((rect, lines))
}

/// Draws the button `mark` in `style` while the pointer is in reach of it.
pub(crate) fn paint(mark: &MoreMark, painter: &Painter, style: &OverlayStyle) {
    if mark.over {
        plus(painter, mark.rect.center(), (SIZE, PLUS), style);
    }
}

/// Draws a round button `size` across about `middle`, its plus of strokes `arm` long.
pub(crate) fn plus(painter: &Painter, middle: Pos2, (size, arm): (f32, f32), style: &OverlayStyle) {
    painter.circle_filled(middle, size / 2.0, style.layout);
    let stroke = Stroke::new(style.frame_stroke, Color32::WHITE);
    let half = arm / 2.0;
    for arm in [vec2(half, 0.0), vec2(0.0, half)] {
        painter.line_segment([middle - arm, middle + arm], stroke);
    }
}

/// The id of the node the button of the layout `layout` is read by under the canvas `parent`.
fn node(parent: Id, layout: &NodeKey) -> Id {
    parent.with(("more", layout.as_str()))
}

/// Publishes the buttons of `layouts` to assistive technology under the canvas `parent`. A node
/// senses no press of the pointer, so the canvas keeps it.
pub(crate) fn publish(ui: &mut Ui, parent: Id, layouts: &[LayoutMark]) {
    for (layout, mark) in drawn(layouts) {
        let (rect, tip) = (mark.rect, mark.tip.clone());
        let response = ui
            .new_child(UiBuilder::new().max_rect(rect).accessibility_parent(parent))
            .interact(rect, node(parent, layout), Sense::hover());
        response.widget_info(move || WidgetInfo::labeled(Role::Button, true, &tip));
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.add_action(Action::Click));
    }
}

/// The layout whose button assistive technology pressed this frame.
pub(crate) fn asked(ui: &Ui, parent: Id, layouts: &[LayoutMark]) -> Option<NodeKey> {
    drawn(layouts)
        .find(|(layout, _)| {
            let id = node(parent, layout);
            ui.input(|i| i.has_accesskit_action_request(id, Action::Click))
        })
        .map(|(layout, _)| layout.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The button stands past the end of the last item along the flow and stays in sight, and the
    /// pointer shows it from the end of the item on.
    #[test]
    fn the_button_stands_past_the_last_item() {
        let clip = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));
        let last = Rect::from_min_max(pos2(100.0, 50.0), pos2(200.0, 150.0));
        let (rect, reach) = beside(last, Axis::Row, clip);
        assert_eq!(rect.left_center(), pos2(208.0, 100.0));
        assert_eq!(rect.size(), vec2(SIZE, SIZE));
        for (p, shows) in [
            (pos2(195.0, 60.0), true),
            (pos2(204.0, 100.0), true),
            (rect.center(), true),
            (pos2(150.0, 100.0), false),
            (pos2(240.0, 100.0), false),
        ] {
            assert_eq!(reach.contains(p), shows, "{p:?}");
        }
        let (rect, _) = beside(last, Axis::Column, clip);
        assert_eq!(rect.center_top(), pos2(150.0, 158.0));
        let to_the_edge = Rect::from_min_max(pos2(300.0, 50.0), pos2(395.0, 150.0));
        let (rect, _) = beside(to_the_edge, Axis::Row, clip);
        assert_eq!(rect.right_center(), pos2(400.0, 100.0));
    }
}
