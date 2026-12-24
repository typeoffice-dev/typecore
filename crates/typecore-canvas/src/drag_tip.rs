//! The tip edit mode draws beside the pointer while an element is moved, resized, turned or
//! drawn: where it stands (「왼쪽」 · 「위쪽」), how large it is (「너비」 · 「높이」), its angle, or the length of a
//! straight line being drawn (「길이」). PowerPoint
//! 16.114 draws it so (measured): a dark box with a lighter edge, values with two decimals in
//! the ruler's unit, the angle with one, the box 14.5 screen points right of the pointer and
//! 15 below it (the angle's 15 above). A drop in a layout, whose place the layout decides, says
//! in the same box what the drop does. The words are the owner's ([`TipLabels`],
//! [`DropWords`]); the tip costs one box a frame, however large the document.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontId, Galley, Painter, Pos2, Rect, Shadow, Stroke, StrokeKind, Vec2,
    pos2, vec2,
};
use typecore_draw::NodeKey;

use crate::place::Drop;
use crate::style::OverlayStyle;

/// What the tip shows, in page px and degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragTip {
    /// A move: the left and the top of the element's frame.
    Position { left: f64, top: f64 },
    /// A resize: the frame's width and height.
    Size { width: f64, height: f64 },
    /// A turn: the angle, clockwise.
    Angle(f64),
    /// A straight line being drawn: how long it is.
    Length(f64),
}

/// The tip's words and unit, which the owner names in the app's language: `per_px` units a
/// page px, written after the value as `symbol`.
#[derive(Clone, Debug, PartialEq)]
pub struct TipLabels {
    pub left: String,
    pub top: String,
    pub width: String,
    pub height: String,
    pub length: String,
    pub symbol: String,
    pub per_px: f64,
}

/// What a drag held over a layout would do on release, for its owner to put in words.
#[derive(Clone, Copy, Debug)]
pub struct Dropping<'a> {
    /// The elements carried; none for something being inserted.
    pub keys: &'a [NodeKey],
    pub drop: &'a Drop,
}

/// The words of a drop in a layout, which the owner of the canvas gives in the app's language.
pub trait DropWords {
    /// What the tip beside the pointer says of `dropping`; none for no tip.
    fn tip(&self, dropping: Dropping<'_>) -> Option<String>;
}

/// Where the tip's box stands from the pointer, in screen points (measured).
const BELOW: Vec2 = vec2(14.5, 15.0);
const ABOVE: Vec2 = vec2(14.5, -15.0);

/// The space between the box's edge and its words, in screen points (measured).
pub(crate) const PADDING: Vec2 = vec2(4.0, 3.5);

/// The size of the tip's words, in screen points.
pub(crate) const FONT: f32 = 12.0;

impl DragTip {
    /// The tip's lines, as `labels` write them.
    #[must_use]
    pub fn lines(&self, labels: &TipLabels) -> Vec<String> {
        let length = |v: f64| format!("{:.2} {}", v * labels.per_px, labels.symbol);
        match *self {
            DragTip::Position { left, top } => vec![
                format!("{}: {}", labels.left, length(left)),
                format!("{}: {}", labels.top, length(top)),
            ],
            DragTip::Size { width, height } => vec![
                format!("{}: {}", labels.width, length(width)),
                format!("{}: {}", labels.height, length(height)),
            ],
            DragTip::Length(v) => vec![format!("{}: {}", labels.length, length(v))],
            DragTip::Angle(degrees) => vec![format!("{:.1}°", degrees.rem_euclid(360.0))],
        }
    }
}

/// Draws `tip` beside the pointer at `pointer`.
pub fn paint(
    painter: &Painter,
    pointer: Pos2,
    tip: &DragTip,
    labels: &TipLabels,
    style: &OverlayStyle,
) {
    let offset = match tip {
        DragTip::Angle(_) => ABOVE,
        _ => BELOW,
    };
    paint_text(
        painter,
        pointer + offset,
        tip.lines(labels).join("\n"),
        style,
    );
}

/// Draws the words `text` of a drop beside the pointer at `pointer`.
pub(crate) fn paint_words(painter: &Painter, pointer: Pos2, text: String, style: &OverlayStyle) {
    paint_text(painter, pointer + BELOW, text, style);
}

/// Draws `text` in a tip's box, its top left at `at`.
fn paint_text(painter: &Painter, at: Pos2, text: String, style: &OverlayStyle) {
    let galley = painter.layout_no_wrap(text, FontId::proportional(FONT), style.tip_text);
    let rect = Rect::from_min_size(at, galley.size() + PADDING * 2.0);
    paint_box(painter, rect, galley, style);
}

/// Draws the tip's box `rect` and the words `galley` in it.
pub(crate) fn paint_box(painter: &Painter, rect: Rect, galley: Arc<Galley>, style: &OverlayStyle) {
    painter.add(
        Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(80),
        }
        .as_shape(rect, CornerRadius::same(2)),
    );
    painter.rect(
        rect,
        CornerRadius::same(2),
        style.tip_fill,
        Stroke::new(style.stroke, style.tip_edge),
        StrokeKind::Inside,
    );
    let at = pos2(rect.left() + PADDING.x, rect.top() + PADDING.y);
    painter.galley(at, galley, style.tip_text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> TipLabels {
        TipLabels {
            left: "왼쪽".into(),
            top: "위쪽".into(),
            width: "너비".into(),
            height: "높이".into(),
            length: "길이".into(),
            symbol: "cm".into(),
            per_px: 2.54 / 96.0,
        }
    }

    #[test]
    fn a_move_names_the_frames_left_and_top_in_the_unit_with_two_decimals() {
        // PowerPoint 16.114 showed 「왼쪽: 14.81 cm」 「위쪽: 4.17 cm」 for 419.75 × 118.09 pt.
        let tip = DragTip::Position {
            left: 419.75 / 0.75,
            top: 118.09 / 0.75,
        };
        assert_eq!(tip.lines(&labels()), ["왼쪽: 14.81 cm", "위쪽: 4.17 cm"]);
        let size = DragTip::Size {
            width: 162.29 / 0.75,
            height: 60.5 / 0.75,
        };
        assert_eq!(size.lines(&labels()), ["너비: 5.73 cm", "높이: 2.13 cm"]);
    }

    #[test]
    fn an_angle_has_one_decimal_within_a_turn() {
        assert_eq!(DragTip::Length(96.0).lines(&labels()), ["길이: 2.54 cm"]);
        assert_eq!(DragTip::Angle(66.3964).lines(&labels()), ["66.4°"]);
        assert_eq!(DragTip::Angle(-15.0).lines(&labels()), ["345.0°"]);
    }
}
