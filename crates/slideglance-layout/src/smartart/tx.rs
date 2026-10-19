//! `tx`: the text each shape shows, and the one size every node's text shares.

use std::collections::BTreeMap;

use slideglance_model::geometry::preset;

use super::{Definition, Item, Rect, Role, Shape};
use crate::Frame;

/// EMU in a point.
const EMU_PER_PT: f64 = 12_700.0;
/// A sub-item's size against its node's text size, before rounding to a whole point.
const SUB_ITEM: f64 = 0.78;
/// A `tx` node with no font-size rule (an arrow) is set at this size, in points, with
/// margins of [`DEFAULT_MARGIN`] of it.
const DEFAULT_PT: f64 = 36.0;
const DEFAULT_MARGIN: f64 = 0.56;

/// One paragraph of a shape's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    /// 0 for the item's own text, 1 for its sub-items, and so on.
    pub level: usize,
    /// In hundredths of a point.
    pub size: u32,
    pub text: String,
    /// The left margin, in EMU; the first line hangs back by as much (a bullet's room).
    pub margin: i64,
    /// Centred; otherwise aligned left.
    pub centred: bool,
}

/// A node's paragraphs and the room its text has, in EMU, insets taken off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextFit<'a> {
    pub paragraphs: &'a [Paragraph],
    pub width: f64,
    pub height: f64,
}

/// The left margin of a bullet `size_pt` points tall, as PowerPoint sets it: a step of
/// 4.5 pt for each band of sizes it was read in (10 pt and under, 12 to 15, 16 to 19,
/// 20 to 27, and 28 up). 11 pt was not read and is taken with the band below it.
fn bullet_margin(size_pt: f64) -> f64 {
    let steps = match size_pt {
        s if s <= 11.0 => 1.0,
        s if s <= 15.0 => 2.0,
        s if s <= 19.0 => 3.0,
        s if s <= 27.0 => 4.0,
        _ => 5.0,
    };
    steps * 4.5 * EMU_PER_PT
}

/// The paragraphs of `item`'s node at `size_pt`: its own text, then each descendant a
/// level deeper, at the sub-item size and with a bullet's margin per level.
fn paragraphs(item: &Item, size_pt: f64) -> Vec<Paragraph> {
    let sub = (size_pt * SUB_ITEM).round();
    let centred = item.items.is_empty();
    let mut out = vec![Paragraph {
        level: 0,
        size: hundredths(size_pt),
        text: item.text.clone(),
        margin: 0,
        centred,
    }];
    fn walk(items: &[Item], level: usize, sub: f64, out: &mut Vec<Paragraph>) {
        for item in items {
            out.push(Paragraph {
                level,
                size: hundredths(sub),
                text: item.text.clone(),
                margin: (bullet_margin(sub) * level as f64).round() as i64,
                centred: false,
            });
            walk(&item.items, level + 1, sub, out);
        }
    }
    walk(&item.items, 1, sub, &mut out);
    out
}

fn hundredths(pt: f64) -> u32 {
    (pt * 100.0).round().max(0.0) as u32
}

/// The rectangle `preset_name`'s text is laid out in, for a shape at `rect`.
fn text_rect(preset_name: &str, rect: Rect) -> Rect {
    let Some(definition) = preset(preset_name) else {
        return rect;
    };
    let t = definition.text_rect(rect.cx, rect.cy, &BTreeMap::new());
    Rect {
        x: rect.x + t.left,
        y: rect.y + t.top,
        cx: t.right - t.left,
        cy: t.bottom - t.top,
    }
}

/// The text rectangle as PowerPoint writes it (`dsp:txXfrm`): taken in the shape's
/// whole-EMU box, each side's inset rounded to whole EMU.
fn text_frame(preset_name: &str, frame: Frame) -> Frame {
    let Some(definition) = preset(preset_name) else {
        return frame;
    };
    let (w, h) = (frame.cx as f64, frame.cy as f64);
    let t = definition.text_rect(w, h, &BTreeMap::new());
    let (l, top, r, b) = t.insets(w, h);
    let [l, top, r, b] = [l, top, r, b].map(|v| v.max(0.0).round() as i64);
    Frame {
        x: frame.x + l,
        y: frame.y + top,
        cx: frame.cx - l - r,
        cy: frame.cy - top - b,
    }
}

/// The shapes of `boxes` with their text: every node's at the largest whole point from
/// the definition's maximum down to its minimum at which `fits` says every node's
/// paragraphs fit their text rectangle, the minimum when none does.
///
/// A node's text is fitted no taller than the text rectangle of a node at `constrained`,
/// the width and height its constraints give it before the row is scaled to the frame:
/// PowerPoint 16.114 fits a node grown narrower than it is tall in that rectangle's
/// height, not its own (`testing/powerpoint-probes/smartart-lines`, `fit-readings.json`:
/// one node of seven sub-items keeps 40 pt in Arial and 38 pt in Calibri whether its frame
/// is 4700000, 5400000 or 6100000 EMU tall, and the size follows the frame's width).
pub(super) fn with_text(
    definition: &Definition,
    boxes: &[(Role, Rect)],
    items: &[Item],
    constrained: (f64, f64),
    fits: &mut dyn FnMut(&TextFit<'_>) -> bool,
) -> Vec<Shape> {
    let (cx, cy) = constrained;
    let tallest = text_rect(
        definition.node_preset,
        Rect {
            x: 0.0,
            y: 0.0,
            cx,
            cy,
        },
    )
    .cy;
    let nodes: Vec<(Rect, &Item)> = boxes
        .iter()
        .filter_map(|(role, rect)| match role {
            Role::Node(i) => items.get(*i).map(|item| {
                let mut room = text_rect(definition.node_preset, *rect);
                room.cy = room.cy.min(tallest);
                (room, item)
            }),
            Role::Arrow(_) => None,
        })
        .collect();
    let mut size_pt = definition.max_font_pt.floor();
    while size_pt > definition.min_font_pt {
        let inset = definition.margin * size_pt * EMU_PER_PT;
        let all = nodes.iter().all(|(rect, item)| {
            let paragraphs = paragraphs(item, size_pt);
            fits(&TextFit {
                paragraphs: &paragraphs,
                width: rect.cx - 2.0 * inset,
                height: rect.cy - 2.0 * inset,
            })
        });
        if all {
            break;
        }
        size_pt -= 1.0;
    }
    let size_pt = size_pt.max(definition.min_font_pt);
    boxes
        .iter()
        .map(|(role, rect)| match role {
            Role::Node(i) => {
                let item = items.get(*i).cloned().unwrap_or_default();
                Shape {
                    role: *role,
                    preset: definition.node_preset,
                    frame: rect.frame(),
                    text_frame: text_frame(definition.node_preset, rect.frame()),
                    inset: (definition.margin * size_pt * EMU_PER_PT).round() as i64,
                    top: !item.items.is_empty(),
                    paragraphs: paragraphs(&item, size_pt),
                }
            }
            Role::Arrow(_) => Shape {
                role: *role,
                preset: definition.arrow_preset,
                frame: rect.frame(),
                text_frame: text_frame(definition.arrow_preset, rect.frame()),
                inset: (DEFAULT_MARGIN * DEFAULT_PT * EMU_PER_PT).round() as i64,
                top: false,
                paragraphs: vec![Paragraph {
                    level: 0,
                    size: hundredths(DEFAULT_PT),
                    text: String::new(),
                    margin: 0,
                    centred: true,
                }],
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sub_item_is_a_bullet_at_078_of_the_size() {
        let item = Item {
            text: "Plan".into(),
            items: vec![Item {
                text: "Plan one".into(),
                items: Vec::new(),
            }],
        };
        let p = paragraphs(&item, 65.0);
        assert_eq!((p[0].size, p[0].centred), (6500, false));
        assert_eq!((p[1].level, p[1].size, p[1].margin), (1, 5100, 285_750));
        let p = paragraphs(&item, 16.0);
        assert_eq!((p[1].size, p[1].margin), (1200, 114_300));
        assert!(paragraphs(&Item::default(), 30.0)[0].centred);
    }
}
