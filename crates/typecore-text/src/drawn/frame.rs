//! What a body's `<a:bodyPr>` does to the frame its words are drawn in:
//! the turn (`@rot`, `@upright`, a vertical flip, `@vert`) and the lines a
//! `mongolianVert` or several-column body moves (SlideGlance 1's
//! `text/body/frame.rs`).
//!
//! Each rule is PowerPoint's as its PDF export draws SlideGlance 1's
//! `text-body` probe deck (`SlideGlance/slideglance:testing/corpus/measured/text-body.json`).

use typecore_draw::Affine;
use typecore_font::text_model::{BodyProperties, TextBody, TextVerticalType, VerticalAnchor};
use typecore_font::{Kinsoku, TextMeasurer};

use super::layout::{BodyLayout, is_vertical};
use crate::text_block::{BlockAnchor, BlockBox, PlacedLine, place_paragraphs};

/// The box a body is drawn in: its shape's text rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeBox {
    /// The box's width and height, in px.
    pub width: f64,
    pub height: f64,
    /// The shape's own turn, in degrees clockwise.
    pub rotation: f64,
    /// `@flipV`.
    pub flip_v: bool,
}

/// Where a body's words are laid out and how that space sits in the
/// shape's own box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyFrame {
    /// The width and height the words are laid out in, in px.
    pub width: f64,
    pub height: f64,
    /// The counter-scale the sizes are drawn at inside the frame.
    pub correction: f64,
    /// The map from the layout's box to the shape's own box.
    pub to_shape: Affine,
}

impl BodyFrame {
    /// The frame of a body with `bp` drawn in `shape`, inside a space
    /// stretching x by `sx` and y by `sy` (the composed groups), at the
    /// counter-scale `correction` those groups ask for.
    ///
    /// A group scaling its children unevenly does not stretch their words:
    /// PowerPoint lays the body out in its frame as drawn on the slide, at
    /// the sizes it states (`text-body` probes 17-19). `@rot` turns the
    /// laid-out block about the frame's centre. An `@upright` body is
    /// turned back by the shape's own rotation, and in a shape turned
    /// nearer a quarter turn than a half (45 to 135 degrees either way) it
    /// is laid out with width and height exchanged about the centre
    /// (probes 7-10). A `flipV` shape adds half a turn to `@rot`; `flipH`
    /// adds none (`text-flip.pptx`, PowerPoint 16.113.4 for Mac), and
    /// neither turns an `@upright` body, which reads level on the page
    /// (`testing/powerpoint-probes/mirrored-text`, PowerPoint 16.114).
    #[must_use]
    pub fn of(bp: &BodyProperties, shape: ShapeBox, (sx, sy): (f64, f64), correction: f64) -> Self {
        let uneven = sx > 0.0 && sy > 0.0 && (sx - sy).abs() > 1e-9 * sx.max(sy);
        let (w, h, correction, mut to_shape) = if uneven {
            (
                shape.width * sx,
                shape.height * sy,
                1.0,
                Affine::scale(1.0 / sx, 1.0 / sy),
            )
        } else {
            (shape.width, shape.height, correction, Affine::IDENTITY)
        };
        // A turn the file states as no number turns nothing.
        let finite = |d: f64| if d.is_finite() { d } else { 0.0 };
        let own = if bp.upright {
            finite(shape.rotation)
        } else {
            0.0
        };
        let flip = if shape.flip_v && !bp.upright {
            180.0
        } else {
            0.0
        };
        let degrees = finite((finite(bp.rotation) + flip - own).rem_euclid(360.0));
        let swapped = bp.upright && (45.0..135.0).contains(&own.rem_euclid(180.0));
        if degrees != 0.0 {
            to_shape = to_shape.then(Affine::rotate(degrees, w / 2.0, h / 2.0));
        }
        let (width, height) = if swapped {
            to_shape = to_shape.then(Affine::translate((w - h) / 2.0, (h - w) / 2.0));
            (h, w)
        } else {
            (w, h)
        };
        Self {
            width,
            height,
            correction,
            to_shape,
        }
    }
}

/// The quarter turn a vertical body's layout takes into its frame `width`
/// by `height` px: `vert`, `eaVert` and `mongolianVert` turn clockwise
/// about the frame's right edge, `vert270` counter-clockwise about its
/// bottom; every other body is laid out as it stands.
#[must_use]
pub fn vertical_turn(vert: TextVerticalType, width: f64, height: f64) -> Affine {
    if is_vertical(vert) {
        Affine::translate(width, 0.0).then(Affine::rotate(90.0, 0.0, 0.0))
    } else if vert == TextVerticalType::Vert270 {
        Affine::translate(0.0, height).then(Affine::rotate(-90.0, 0.0, 0.0))
    } else {
        Affine::IDENTITY
    }
}

/// How far one line moves from where the body's single column lays it
/// out, in the layout's own space (before a vertical body's turn).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineShift {
    pub dx: f64,
    pub dy: f64,
}

/// Whether any line of a body with `bp` is moved by [`line_shifts`]: a
/// `mongolianVert` body, and a horizontal one of several columns.
#[must_use]
pub fn moves_lines(bp: &BodyProperties) -> bool {
    bp.vert == TextVerticalType::MongolianVert
        || (bp.num_col.max(1) > 1 && bp.vert == TextVerticalType::Horz)
}

/// The lines of `body` placed by the layout's rule in the box `layout`
/// describes: what the moved lines and the vertical overflow read.
#[must_use]
pub fn placement(
    body: &TextBody,
    layout: &BodyLayout,
    kinsoku: &Kinsoku,
    is_table_cell: bool,
    measurer: &dyn TextMeasurer,
) -> Vec<PlacedLine> {
    let bp = &body.body_properties;
    place_paragraphs(
        &body.paragraphs,
        BlockBox {
            width: layout.dims.width,
            height: layout.dims.height,
            margin_left: layout.dims.margin_left,
            // The right inset the lines wrap against is the one leaving
            // `text_width` between the two, narrower than the body's own
            // for a body of several columns.
            margin_right: layout.dims.width - layout.dims.margin_left - layout.text_width,
            margin_top: layout.dims.margin_top,
            margin_bottom: layout.dims.margin_bottom,
            anchor: match bp.anchor {
                VerticalAnchor::Ctr => BlockAnchor::Centre,
                VerticalAnchor::B => BlockAnchor::Bottom,
                VerticalAnchor::T => BlockAnchor::Top,
            },
            is_table_cell,
            spc_first_last_para: bp.spc_first_last_para,
            face_lines: bp.face_lines,
        },
        layout.default_font_size,
        layout.should_wrap,
        layout.ln_spc_reduction,
        layout.font_scale,
        bp.compat_ln_spc,
        kinsoku,
        measurer,
    )
}

/// The move of every line of `body`, one entry a line in drawing order;
/// empty for a body no line moves in.
///
/// - `mongolianVert`: each line's room `[top, top + height]` along the
///   layout's y axis moves to `[H - top - height, H - top]`, so the first
///   column stands at the left and the columns run left to right, each
///   glyph keeping its own orientation (T2's `vertical-mongolianVert`
///   reference).
/// - A horizontal body of several `@numCol` columns: its lines are laid
///   out in one column's width and flow into the next column when the next
///   line would not fit whole above the frame's bottom inset; the next
///   column starts at the first line's top, a column and a `@spcCol` gap
///   across (right to left under `@rtlCol`). Lines past the last column
///   stay in it and run on below (`text-body` probes 22 and 23).
#[must_use]
pub fn shifts_of(body: &TextBody, layout: &BodyLayout, placed: &[PlacedLine]) -> Vec<LineShift> {
    let bp = &body.body_properties;
    if bp.vert == TextVerticalType::MongolianVert {
        return placed
            .iter()
            .map(|l| LineShift {
                dx: 0.0,
                dy: layout.dims.height - 2.0 * l.top - l.line.height,
            })
            .collect();
    }
    let columns = bp.num_col.max(1);
    if columns > 1 && bp.vert == TextVerticalType::Horz {
        return flow_into_columns(
            placed,
            columns,
            layout.text_width + bp.column_spacing.to_pixels(),
            layout.dims.height - layout.dims.margin_bottom,
            bp.rtl_columns,
        );
    }
    Vec::new()
}

/// The moves of lines flowing through `columns` columns `pitch` apart,
/// each column ending at `bottom`.
fn flow_into_columns(
    placed: &[PlacedLine],
    columns: u32,
    pitch: f64,
    bottom: f64,
    rtl: bool,
) -> Vec<LineShift> {
    let Some(first) = placed.first() else {
        return Vec::new();
    };
    let last_column = columns - 1;
    let mut column = 0_u32;
    let mut lift = 0.0_f64;
    let mut in_column = 0_usize;
    placed
        .iter()
        .map(|line| {
            let top = line.top - lift;
            if top + line.line.height > bottom + 1e-9 && in_column > 0 && column < last_column {
                column += 1;
                lift = line.top - first.top;
                in_column = 0;
            }
            in_column += 1;
            let slot = if rtl { last_column - column } else { column };
            LineShift {
                dx: f64::from(slot) * pitch,
                dy: -lift,
            }
        })
        .collect()
}
