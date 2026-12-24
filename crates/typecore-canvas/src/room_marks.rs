//! The marks of a layout short of room: a label under each item its flow laid out shorter than
//! the item is written, or, where the items reach past the layout, the area they cover past its
//! end with how far that is. A press on a mark is told to the owner of the canvas, which offers
//! the ways to make room, and changes no selection.
//!
//! Sizes are screen points at every zoom. A frame reads the items of the layouts whose marks it
//! draws, never the document.

use egui::accesskit::Action;
use egui::{
    Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Role, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use typecore_draw::NodeKey;
use typecore_layout::Axis;

use crate::layout_marks::{self, LayoutLabels, LayoutMark, LayoutTag};
use crate::layout_preview;
use crate::place::PageLayout;
use crate::style::OverlayStyle;
use crate::transform::PageTransform;

/// The label's text size, padding and corner radius.
const LABEL_SIZE: f32 = 11.0;
const LABEL_PADDING: Vec2 = vec2(4.0, 1.0);
const LABEL_RADIUS: u8 = 3;
/// The space between an item and the label under it, which leaves the item's handles free.
const UNDER_ITEM: f32 = 4.0;

/// What a layout has no room for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Lack {
    /// An item, which its flow laid out shorter than it is written.
    Shrunk(NodeKey),
    /// All of its items along an axis: they reach past its end.
    Overflow(Axis),
}

/// A mark of a layout short of room, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomMark {
    pub lack: Lack,
    /// What the items cover past the end of the layout.
    pub past: Option<Rect>,
    pub label: LayoutTag,
    /// What the label says more of while the pointer rests on it.
    pub note: Option<String>,
}

/// A press on a mark of a layout short of room.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomPressed {
    pub layout: NodeKey,
    pub lack: Lack,
    /// The box of the mark's label, in screen points.
    pub at: Rect,
}

impl RoomPressed {
    /// Whether `self` and `other` press the same mark, wherever it is drawn.
    pub(crate) fn same(&self, other: &RoomPressed) -> bool {
        (&self.layout, &self.lack) == (&other.layout, &other.lack)
    }
}

/// The marks of the layout `key` of `layout`, worded by `labels`, placed by `t` and measured and
/// kept in sight by `painter`: how far its items reach past it, else the items it has no room
/// for at the length they are written.
pub(crate) fn of(
    layout: &PageLayout,
    key: &NodeKey,
    labels: &LayoutLabels,
    t: &PageTransform,
    painter: &Painter,
) -> Vec<RoomMark> {
    let clip = painter.clip_rect();
    let sized =
        |text: &str| layout_marks::measured(painter, text, LABEL_SIZE) + LABEL_PADDING * 2.0;
    let mut marks: Vec<RoomMark> = Vec::new();
    for past in layout.past(key) {
        let area = t.rect_to_screen(past.area);
        let text = format!("{} {}", labels.overflow, labels.length(past.length));
        let mut rect = label_rect(area, sized(&text), 0.0, clip);
        for other in &marks {
            if other.label.rect.intersects(rect) {
                rect = rect.translate(vec2(0.0, other.label.rect.bottom() - rect.top()));
            }
        }
        marks.push(RoomMark {
            lack: Lack::Overflow(past.axis),
            past: Some(area),
            label: LayoutTag { rect, text },
            note: None,
        });
    }
    if !marks.is_empty() {
        return marks;
    }
    for item in layout.shortened(key) {
        let frame = t.rect_to_screen(item.frame);
        if !frame.intersects(clip) {
            continue;
        }
        let text = labels.shrunk.clone();
        let (written, laid) = (labels.length(item.written), labels.length(item.laid));
        marks.push(RoomMark {
            lack: Lack::Shrunk(item.key.clone()),
            past: None,
            note: Some(format!("{text} · {written} → {laid}")),
            label: LayoutTag {
                rect: label_rect(frame, sized(&text), UNDER_ITEM, clip),
                text,
            },
        });
    }
    marks
}

/// Where the label of `size` stands for `about`: `space` under its right end, inside it where
/// that is out of sight in `clip`, and in sight in any case.
fn label_rect(about: Rect, size: Vec2, space: f32, clip: Rect) -> Rect {
    let x = (about.right() - size.x)
        .min(clip.right() - size.x)
        .max(clip.left());
    let under = about.bottom() + space;
    let y = match under + size.y <= clip.bottom() {
        true => under,
        false => (about.bottom() - space).min(clip.bottom()) - size.y,
    };
    Rect::from_min_size(pos2(x, y.max(clip.top())), size)
}

/// The marks of `layouts` with the layout each is of, the one drawn last first.
fn drawn(layouts: &[LayoutMark]) -> impl Iterator<Item = (&NodeKey, &RoomMark)> {
    let layouts = layouts.iter().rev();
    layouts.flat_map(|l| l.room.iter().rev().map(|mark| (&l.key, mark)))
}

/// The mark whose label the screen point `p` is on.
pub(crate) fn at(layouts: &[LayoutMark], p: Pos2) -> Option<RoomPressed> {
    drawn(layouts)
        .find(|(_, mark)| mark.label.rect.contains(p))
        .map(|(layout, mark)| pressed(layout, mark))
}

fn pressed(layout: &NodeKey, mark: &RoomMark) -> RoomPressed {
    RoomPressed {
        layout: layout.clone(),
        lack: mark.lack.clone(),
        at: mark.label.rect,
    }
}

/// Whether the screen point `p` is on a label or on the way to one from the item it stands
/// under.
pub(crate) fn near(layouts: &[LayoutMark], p: Pos2) -> bool {
    drawn(layouts).any(|(_, mark)| mark.label.rect.expand(UNDER_ITEM).contains(p))
}

/// What the label the pointer rests on at `p` says more of, with the box it is drawn in.
pub(crate) fn note(
    layouts: &[LayoutMark],
    p: Pos2,
    painter: &Painter,
    style: &OverlayStyle,
) -> Option<(Rect, Vec<String>)> {
    let (_, mark) = drawn(layouts).find(|(_, mark)| mark.label.rect.contains(p))?;
    let lines = vec![mark.note.clone()?];
    let rect = layout_preview::words_rect(painter, mark.label.rect, None, &lines, style);
    Some((rect, lines))
}

/// Draws the `marks` of a layout in `style`.
pub(crate) fn paint(marks: &[RoomMark], painter: &Painter, style: &OverlayStyle) {
    for mark in marks {
        let rect = mark.label.rect;
        let words = match mark.past {
            Some(area) => {
                let fill = style.room_past.gamma_multiply(style.room_past_fill);
                painter.rect_filled(area, 0.0, fill);
                layout_marks::dashed(painter, area, style.strong_stroke, style.room_past, style);
                // Its upper corners are square where it hangs from the area.
                let upper = match rect.top() >= area.bottom() {
                    true => 0,
                    false => LABEL_RADIUS,
                };
                let radius = CornerRadius {
                    nw: upper,
                    ne: upper,
                    sw: LABEL_RADIUS,
                    se: LABEL_RADIUS,
                };
                painter.rect_filled(rect, radius, style.room_past);
                Color32::WHITE
            }
            None => {
                painter.rect(
                    rect,
                    CornerRadius::same(LABEL_RADIUS),
                    style.room_shrunk_fill,
                    Stroke::new(style.stroke, style.room_shrunk_edge),
                    StrokeKind::Inside,
                );
                style.room_shrunk_text
            }
        };
        painter.text(
            rect.min + LABEL_PADDING,
            egui::Align2::LEFT_TOP,
            &mark.label.text,
            FontId::proportional(LABEL_SIZE),
            words,
        );
    }
}

/// The id of the node the mark of `lack` of the layout `layout` is read by under the canvas
/// `parent`.
fn node(parent: Id, layout: &NodeKey, lack: &Lack) -> Id {
    parent.with(("room", layout.as_str(), lack))
}

/// Publishes the marks of `layouts` to assistive technology under the canvas `parent`, each a
/// button named by its label. A node senses no press of the pointer, so the canvas keeps it.
pub(crate) fn publish(ui: &mut Ui, parent: Id, layouts: &[LayoutMark]) {
    for (layout, mark) in drawn(layouts) {
        let (rect, text) = (mark.label.rect, mark.label.text.clone());
        let response = ui
            .new_child(UiBuilder::new().max_rect(rect).accessibility_parent(parent))
            .interact(rect, node(parent, layout, &mark.lack), Sense::hover());
        response.widget_info(move || WidgetInfo::labeled(Role::Button, true, &text));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.add_action(Action::Click);
            if let Some(note) = &mark.note {
                node.set_description(note.as_str());
            }
        });
    }
}

/// The mark assistive technology pressed this frame.
pub(crate) fn asked(ui: &Ui, parent: Id, layouts: &[LayoutMark]) -> Option<RoomPressed> {
    drawn(layouts)
        .find(|(layout, mark)| {
            let id = node(parent, layout, &mark.lack);
            ui.input(|i| i.has_accesskit_action_request(id, Action::Click))
        })
        .map(|(layout, mark)| pressed(layout, mark))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The label stands under the right end of what it is about, inside it where the space
    /// under it is out of sight, and never leaves what is in sight.
    #[test]
    fn a_label_stands_where_it_is_in_sight() {
        let clip = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));
        let size = vec2(50.0, 16.0);
        let about =
            |x: f32, y: f32, bottom: f32| Rect::from_min_max(pos2(x, y), pos2(x + 100.0, bottom));
        for (about, space, at) in [
            (about(50.0, 100.0, 200.0), 4.0, (100.0, 204.0)),
            (about(50.0, 100.0, 200.0), 0.0, (100.0, 200.0)),
            (about(50.0, 100.0, 290.0), 4.0, (100.0, 270.0)),
            (about(50.0, 100.0, 340.0), 4.0, (100.0, 284.0)),
            (about(350.0, 100.0, 200.0), 4.0, (350.0, 204.0)),
            (about(-80.0, 100.0, 200.0), 4.0, (0.0, 204.0)),
        ] {
            let rect = label_rect(about, size, space, clip);
            assert_eq!((rect.left(), rect.top()), at, "{about:?} {space}");
            assert_eq!(rect.size(), size);
        }
    }
}
