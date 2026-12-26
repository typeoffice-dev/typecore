//! The frame PowerPoint shows in place of a picture whose link reaches no file.
//!
//! PowerPoint 16.114 for Mac drew it over the picture's box, as its saved PDF records
//! (`testing/powerpoint-probes/pictures-text`, `links`, slides 4 and 8): the box filled
//! white; a 1 pt black line along each edge, half a point inside it; at 7 pt from the top left
//! a 14 by 16 pt icon of a framed red cross, one point a cell; and from 27 pt across and 7 pt
//! down, in Malgun Gothic at 10.5 pt in black, a message in the application's language,
//! wrapped 7 pt short of the right edge. A linked picture says that the linked image cannot be
//! displayed, a linked SVG original that the picture cannot be displayed. The message is the
//! renderer's own text ([`crate::UiLanguage`]), cut to the box.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Clip, EdgeMode, Fill, FillRule, Group, Item, NodeKey, Paint, Path, PathItem, Rect,
    Stroke,
};
use typecore_font::text_model::{
    BodyProperties, Paragraph, ParagraphProperties, RunProperties, TextBody, TextRun,
    VerticalAnchor, WrapMode,
};
use typecore_model::element::NonVisual;
use typecore_text::applied::{ParagraphPaint, RunPaint, TextFill};
use typecore_text::drawn::frame::ShapeBox;
use typecore_units::{Emu, Pt};

use crate::error::RenderError;
use crate::renderer::{Part, Place, Renderer};
use crate::spec::BrokenLink;
use crate::text::{BodyInput, body_items};
use crate::transform::Frame;
use crate::ui_language;

/// Pixels to a point at the page's 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;
/// Where the icon and the message stand from the box's top left, in points.
const MARGIN_PT: f64 = 7.0;
/// Where the message starts across, in points.
const TEXT_LEFT_PT: f64 = 27.0;
/// The message's face and size.
const FACE: &str = "Malgun Gothic";
const SIZE_PT: f64 = 10.5;

/// The icon, one character a one-point cell, rows top first: `g` grey, `w` white, `s` silver,
/// `k` black, `r` red.
const ICON: [&str; 16] = [
    "gggggggggggggg",
    "gwwwwwwwwwwwsk",
    "gwwwwwwwwwwwsk",
    "gwwwwwwwwwwwsk",
    "gwwwwwwwwwwwsk",
    "gwwwrrwwrrwwsk",
    "gwwwwrrrrwwwsk",
    "gwwwwwrrwwwwsk",
    "gwwwwrrrrwwwsk",
    "gwwwrrwwrrwwsk",
    "gwwwwwwwwwwwsk",
    "gwwwwwwwwwwwsk",
    "gwwwwwwwwwwwsk",
    "gwwwwwwwwwwwsk",
    "gssssssssssssk",
    "kkkkkkkkkkkkkk",
];

/// The message key of `broken`'s frame.
fn message_key(broken: BrokenLink) -> &'static str {
    match broken {
        BrokenLink::Picture => "picture-link-unreachable",
        BrokenLink::Svg => "picture-unreadable",
    }
}

fn solid(r: u8, g: u8, b: u8) -> Paint {
    Paint::Solid(ResolvedColor::new(Rgb::new(r, g, b), 1.0))
}

fn filled(rect: Rect, paint: Paint) -> Result<Item, RenderError> {
    Ok(Item::Path(PathItem::filled(
        Path::rect(rect)?,
        Fill {
            paint,
            rule: FillRule::NonZero,
        },
    )))
}

/// The icon's cells as filled squares, its top left at `(x, y)` px.
fn icon(x: f64, y: f64) -> Result<Vec<Item>, RenderError> {
    let mut items = Vec::new();
    for (row, cells) in ICON.iter().enumerate() {
        for (column, cell) in cells.bytes().enumerate() {
            let paint = match cell {
                b'g' => solid(0x80, 0x80, 0x80),
                b'w' => solid(0xFF, 0xFF, 0xFF),
                b's' => solid(0xC0, 0xC0, 0xC0),
                b'k' => solid(0x00, 0x00, 0x00),
                _ => solid(0xFF, 0x00, 0x00),
            };
            let (cx, cy) = (x + column as f64 * PX_PER_PT, y + row as f64 * PX_PER_PT);
            items.push(filled(Rect::new(cx, cy, PX_PER_PT, PX_PER_PT), paint)?);
        }
    }
    Ok(items)
}

/// The message as a body of one paragraph, wrapped at its box and held at the top.
fn message(text: &str) -> TextBody {
    TextBody {
        paragraphs: vec![Paragraph {
            runs: vec![TextRun {
                text: text.to_owned(),
                properties: RunProperties {
                    font_size: Some(Pt::new(SIZE_PT)),
                    font_family: Some(FACE.to_owned()),
                    font_family_ea: Some(FACE.to_owned()),
                    ..RunProperties::default()
                },
                field_type: None,
            }],
            properties: ParagraphProperties::default(),
            end_para_run_properties: None,
        }],
        body_properties: BodyProperties {
            anchor: VerticalAnchor::T,
            margin_left: Emu::new(0),
            margin_right: Emu::new(0),
            margin_top: Emu::new(0),
            margin_bottom: Emu::new(0),
            wrap: WrapMode::Square,
            ..BodyProperties::default()
        },
    }
}

/// The frame of `broken` over `frame`, keyed `key` and carrying the links of `linked`.
pub(super) fn draw<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    frame: Frame,
    (linked, key): (&NonVisual<'_>, &str),
    broken: BrokenLink,
) -> Result<Option<Item>, RenderError> {
    let (w, h) = (frame.w, frame.h);
    if w <= 0.0 || h <= 0.0 {
        return Ok(None);
    }
    let box_rect = Rect::new(0.0, 0.0, w, h);
    let mut items = vec![filled(box_rect, solid(0xFF, 0xFF, 0xFF))?];
    let half = 0.5 * PX_PER_PT;
    if w > 2.0 * half && h > 2.0 * half {
        items.push(Item::Path(PathItem::stroked(
            Path::rect(Rect::new(half, half, w - 2.0 * half, h - 2.0 * half))?,
            Stroke::new(solid(0, 0, 0), PX_PER_PT)?,
        )));
    }
    let margin = MARGIN_PT * PX_PER_PT;
    items.extend(icon(margin, margin)?);
    let text_left = TEXT_LEFT_PT * PX_PER_PT;
    let text_width = w - text_left - margin;
    let text_height = h - margin;
    if text_width > 0.0 && text_height > 0.0 && r.text.is_some() {
        let text = ui_language::text(r.ui_language, message_key(broken))
            .unwrap_or_default()
            .to_owned();
        let at = Affine::translate(text_left, margin);
        let inner = Place {
            to_page: place.to_page.then(frame.affine()).then(at),
            ancestors: Vec::new(),
            grouped: false,
            stroke_scale: place.stroke_scale,
            scene: None,
        };
        let paints = vec![ParagraphPaint {
            runs: vec![RunPaint {
                fill: Some(TextFill::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0))),
                ..RunPaint::default()
            }],
            ..ParagraphPaint::default()
        }];
        let mut notes = Vec::new();
        let drawn = body_items(
            r,
            &part.inheritance().theme(),
            BodyInput {
                body: message(&text),
                paints: &paints,
                frame: ShapeBox {
                    width: text_width,
                    height: text_height,
                    rotation: 0.0,
                    flip_v: false,
                },
                place: &inner,
                box_to_page: inner.to_page,
                rels: &[],
                is_table_cell: false,
                ranges: None,
                recolour: None,
            },
            &mut notes,
        )?;
        r.notes(key, notes)?;
        if let Some(item) = drawn.and_then(|d| d.item.map(|item| (item, d.to_shape))) {
            let (item, to_shape) = item;
            let mut words = Group::new(vec![item]);
            words.transform = at.then(to_shape);
            items.push(Item::Group(words));
        }
    }
    let mut group = Group::new(items);
    group.transform = frame.affine();
    group.clip = Some(Clip {
        path: Path::rect(box_rect)?,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    group.key = Some(NodeKey::new(key)?);
    r.link_group(&mut group, linked, part);
    Ok(Some(Item::Group(group)))
}
