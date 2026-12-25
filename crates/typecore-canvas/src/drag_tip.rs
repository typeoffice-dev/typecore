//! The tip edit mode draws beside the pointer while an element is moved, resized, turned or
//! drawn: where it stands (「왼쪽」 · 「위쪽」), how large it is (「너비」 · 「높이」), its angle, or the length of a
//! straight line being drawn (「길이」). PowerPoint
//! 16.114 draws it so (measured): a dark box with a lighter edge, values with two decimals in
//! the ruler's unit, the angle with one, the box 14.5 screen points right of the pointer and
//! 15 below it (the angle's 15 above). A drag a layout decides the outcome of (a drop in one, a
//! new size of one or of its items, its gaps and its padding) says in the same box what it does.
//! The words are the owner's ([`TipLabels`], [`DragWords`]); the tip costs one box a frame,
//! however large the document.

use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{
    Color32, CornerRadius, FontId, Galley, Painter, Pos2, Rect, Shadow, Stroke, StrokeKind, Vec2,
    pos2, vec2,
};
use typecore_draw::NodeKey;

use crate::edit::{Joining, Leaving, NewGap, NewPadding, NewSize, NewSpan, NewTracks};
use crate::place::Drop;
use crate::style::OverlayStyle;
use crate::track_marks::TrackSaid;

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

/// What a drag a layout decides the outcome of would do on release, for the owner of the canvas
/// to put in words.
#[derive(Clone, Copy, Debug)]
pub enum Dragging<'a> {
    /// A drop in a layout of the elements `keys`; none for something being inserted. `joins` is
    /// what it brings in from elsewhere, none where they are all items of that layout.
    Drop {
        keys: &'a [NodeKey],
        drop: &'a Drop,
        joins: Option<&'a Joining>,
    },
    /// A move that stays free over a layout that would take what is moved (⌘).
    Over,
    /// A new size of a layout or of an item of one.
    Size(&'a NewSize),
    /// Other cells for an item of a grid to cover.
    Span(&'a NewSpan),
    /// New gaps of a layout.
    Gap(&'a NewGap),
    /// A new padding of a layout.
    Padding(&'a NewPadding),
    /// A border of a grid moved, which the heads of its tracks tell.
    Tracks(&'a NewTracks),
}

/// What the tip beside the pointer says of a drag.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TipWords {
    pub text: String,
    /// More of it, in a quieter line under the first.
    pub note: Option<String>,
    /// Whether something holds the drag back, or its release leaves a layout short of room: the
    /// tip is drawn in the colour of a warning.
    pub warns: bool,
}

/// The words of a drag a layout decides the outcome of, which the owner of the canvas gives in
/// the app's language.
pub trait DragWords {
    /// What the tip beside the pointer says of `dragging`; none for no tip.
    fn tip(&self, dragging: Dragging<'_>) -> Option<TipWords>;

    /// What is said under the place items leave: what becomes of the layout they stand in; none
    /// for no words.
    fn leaving(&self, leaving: &Leaving) -> Option<TipWords>;

    /// What a part of the heads of a grid is called.
    fn track(&self, said: TrackSaid<'_>) -> String;

    /// What the button that puts one more call of `component` at the end of a layout is called.
    fn one_more(&self, component: &str) -> String;
}

/// Where the tip's box stands from the pointer, in screen points (measured).
const BELOW: Vec2 = vec2(14.5, 15.0);
const ABOVE: Vec2 = vec2(14.5, -15.0);

/// The space between the box's edge and its words, in screen points (measured).
pub(crate) const PADDING: Vec2 = vec2(4.0, 3.5);

/// The size of the tip's words, in screen points, and of the lines that say more under them.
const FONT: f32 = 12.0;
const MORE_FONT: f32 = 11.0;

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
    let text = tip.lines(labels).join("\n");
    paint_lines(painter, pointer + offset, &[text], style.tip_fill, style);
}

/// Draws the words `words` of a drag beside the pointer at `pointer`.
pub(crate) fn paint_words(
    painter: &Painter,
    pointer: Pos2,
    words: &TipWords,
    style: &OverlayStyle,
) {
    paint_words_at(painter, pointer + BELOW, words, style);
}

/// Draws the words `words` of a drag in a box whose top left corner is at `at`.
pub(crate) fn paint_words_at(painter: &Painter, at: Pos2, words: &TipWords, style: &OverlayStyle) {
    let lines: Vec<String> = [Some(&words.text), words.note.as_ref()]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let fill = match words.warns {
        true => style.tip_warn,
        false => style.tip_fill,
    };
    paint_lines(painter, at, &lines, fill, style);
}

/// Draws `lines` in a tip's box filled with `fill`, its top left at `at`.
fn paint_lines(painter: &Painter, at: Pos2, lines: &[String], fill: Color32, style: &OverlayStyle) {
    let galley = laid_out(painter, lines, f32::INFINITY, style);
    let rect = Rect::from_min_size(at, galley.size() + PADDING * 2.0);
    paint_box(painter, rect, galley, fill, style);
}

/// The words `lines` laid out, the first in the size of a tip and the others smaller and
/// quieter, no wider than `width`.
pub(crate) fn laid_out(
    painter: &Painter,
    lines: &[String],
    width: f32,
    style: &OverlayStyle,
) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (i, line) in lines.iter().enumerate() {
        let (size, color) = match i {
            0 => (FONT, style.tip_text),
            _ => (MORE_FONT, style.tip_note),
        };
        let format = TextFormat::simple(FontId::proportional(size), color);
        if i > 0 {
            job.append("\n", 0.0, format.clone());
        }
        job.append(line, 0.0, format);
    }
    painter.layout_job(job)
}

/// Draws the tip's box `rect`, filled with `fill`, and the words `galley` in it.
pub(crate) fn paint_box(
    painter: &Painter,
    rect: Rect,
    galley: Arc<Galley>,
    fill: Color32,
    style: &OverlayStyle,
) {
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
        fill,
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
