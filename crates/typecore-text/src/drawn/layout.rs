//! The figures a body's lines are laid out from: the frame and its insets
//! as the words see them, the column they wrap in, the scale they are
//! drawn at and the default line (SlideGlance 1's `text/body/mod.rs`).

use typecore_font::text_model::{
    BodyProperties, ParagraphAlignment, TextBody, TextVerticalType, WrapMode,
};
use typecore_font::{Kinsoku, TextMeasurer};
use typecore_units::Emu;

use crate::text_block::{
    BlockLine, default_ascender_ratio_of, default_font_size_of, get_default_line_height_ratio,
    layout_paragraphs_with,
};
use crate::text_wrap::{WrapColumn, column_holding};

/// The frame's box and its insets in px, as the words are laid out in it:
/// mirrored for a vertical body, whose lines run down the frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dimensions {
    pub width: f64,
    pub height: f64,
    pub margin_left: f64,
    pub margin_right: f64,
    pub margin_top: f64,
    pub margin_bottom: f64,
}

/// Whether `vert` turns the box a quarter turn clockwise. `wordArtVert`
/// stacks instead of turning; `mongolianVert` turns here too and runs its
/// columns the other way.
#[must_use]
pub fn is_vertical(vert: TextVerticalType) -> bool {
    matches!(
        vert,
        TextVerticalType::Vert | TextVerticalType::EaVert | TextVerticalType::MongolianVert
    )
}

/// Whether `vert` stands East Asian characters upright in its columns
/// instead of turning them with the line: `eaVert`, and `mongolianVert`,
/// which PowerPoint draws the same way. Hangul, kana and Simplified and
/// Traditional Chinese are all stood up (CJK equality).
#[must_use]
pub fn stands_east_asian_upright(vert: TextVerticalType) -> bool {
    matches!(
        vert,
        TextVerticalType::EaVert | TextVerticalType::MongolianVert
    )
}

/// Whether `vert` stacks its characters rather than turning the box.
#[must_use]
pub fn is_stacked(vert: TextVerticalType) -> bool {
    matches!(
        vert,
        TextVerticalType::WordArtVert | TextVerticalType::WordArtVertRtl
    )
}

/// Whether a body's lines are laid out as columns: a box standing its
/// text up. A stacked box is not one; its characters are pitched as lines
/// of text are.
#[must_use]
pub fn lays_out_in_columns(bp: &BodyProperties) -> bool {
    is_vertical(bp.vert) || bp.vert == TextVerticalType::Vert270
}

/// The frame `w` by `h` px and `bp`'s insets as the words see them.
///
/// `mongolianVert` lays its columns out as `vert` does and mirrors them
/// across the frame, so its first column stands at the left inset: the
/// inset the layout's top maps to is `lIns`.
#[must_use]
pub fn resolve_text_dimensions(bp: &BodyProperties, w: f64, h: f64) -> Dimensions {
    let px = Emu::to_pixels;
    match bp.vert {
        TextVerticalType::MongolianVert => Dimensions {
            width: h,
            height: w,
            margin_left: px(bp.margin_top),
            margin_right: px(bp.margin_bottom),
            margin_top: px(bp.margin_left),
            margin_bottom: px(bp.margin_right),
        },
        v if is_vertical(v) => Dimensions {
            width: h,
            height: w,
            margin_left: px(bp.margin_top),
            margin_right: px(bp.margin_bottom),
            margin_top: px(bp.margin_right),
            margin_bottom: px(bp.margin_left),
        },
        TextVerticalType::Vert270 => Dimensions {
            width: h,
            height: w,
            margin_left: px(bp.margin_bottom),
            margin_right: px(bp.margin_top),
            margin_top: px(bp.margin_left),
            margin_bottom: px(bp.margin_right),
        },
        _ => Dimensions {
            width: w,
            height: h,
            margin_left: px(bp.margin_left),
            margin_right: px(bp.margin_right),
            margin_top: px(bp.margin_top),
            margin_bottom: px(bp.margin_bottom),
        },
    }
}

/// The right inset a right-aligned line is set against: what lies past
/// the column the line flows in with several columns, the body's own
/// inset with one, so a centred block's narrowed column never shifts a
/// line by the hair it narrows by.
#[must_use]
pub fn alignment_inset_right(num_col: u32, margin_right: f64, column_inset_right: f64) -> f64 {
    if num_col > 1 {
        column_inset_right
    } else {
        margin_right
    }
}

/// `<a:bodyPr @anchorCtr>`: the block is centred across the frame.
///
/// PowerPoint takes the smallest box the lines fit in and centres that box
/// in the frame; the paragraphs then align inside it. Widens both insets
/// by the slack the block leaves and answers the column width that is
/// left: the narrowest column holding the block ([`column_holding`]), so
/// the lines wrap in it as they did when it was measured. A block at least
/// as wide as the column moves nothing.
pub fn centre_block(
    margin_left: &mut f64,
    margin_right: &mut f64,
    text_width: f64,
    block_width: f64,
) -> f64 {
    let width = block_width.min(text_width);
    let slack = (text_width - width) / 2.0;
    *margin_left += slack;
    *margin_right += slack;
    column_holding(width).min(text_width)
}

/// Whether some line of `body`, broken into `lines`, fills the column it wraps in, so the block
/// it is in is as wide as the column: every line of a paragraph an alignment spreads
/// ([`ParagraphAlignment::spreads`]), its last under `dist` alone.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/justified-text`,
/// `centred block`): under `anchorCtr` a body of two paragraphs of several lines started 4.94 pt
/// into its box under `l` and 0 pt under `just`.
fn fills_column(body: &TextBody, lines: &[BlockLine]) -> bool {
    lines.iter().enumerate().any(|(i, line)| {
        let alignment = body
            .paragraphs
            .get(line.paragraph)
            .and_then(|p| p.properties.alignment)
            .filter(|a| a.spreads());
        let last = lines
            .get(i + 1)
            .is_none_or(|next| next.paragraph != line.paragraph);
        alignment.is_some_and(|a| !last || a == ParagraphAlignment::Dist)
    })
}

/// Everything the lines of a body are laid out from, settled once so the
/// drawing and every reader of where a character sits work from one set
/// of figures.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyLayout {
    /// The frame's box and insets, mirrored for a vertical body and
    /// re-centred for an `anchorCtr` one.
    pub dims: Dimensions,
    /// The width one column of words wraps in, in px.
    pub text_width: f64,
    /// The default font size in pt, before any scale.
    pub default_font_size: f64,
    /// Whether the words wrap at all.
    pub should_wrap: bool,
    /// The scale the sizes are drawn at: the stored `normAutofit` scale
    /// times the counter-scale an enclosing group asks for.
    pub font_scale: f64,
    /// `<a:normAutofit @lnSpcReduction>`, as a fraction.
    pub ln_spc_reduction: f64,
    /// The default size in pt at the drawn scale.
    pub scaled_default_font_size_pt: f64,
    /// The default ascender as a share of the size.
    pub default_ascender_ratio: f64,
    /// The default line's natural height in pt, at the drawn scale.
    pub default_natural_height_pt: f64,
}

/// [`BodyLayout`] for `body` laid out in a frame `w` by `h` px at the
/// counter-scale `correction`.
///
/// `<a:normAutofit>` is drawn at the `fontScale` and `lnSpcReduction` the
/// file stores, never re-fitted: PowerPoint's PDF export draws text that
/// overflows at 100% when no `fontScale` is stored, a stored 50% where the
/// text would fit at 70%, a stored 60% where it fits at 100%, and a stored
/// 90% where it overflows heavily (SlideGlance 1's
/// `SlideGlance/slideglance:testing/corpus/measured/text-body.json`).
#[must_use]
pub fn body_layout(
    body: &TextBody,
    (w, h): (f64, f64),
    kinsoku: &Kinsoku,
    measurer: &dyn TextMeasurer,
    correction: f64,
) -> BodyLayout {
    let bp = &body.body_properties;
    let mut dims = resolve_text_dimensions(bp, w, h);
    let full_text_width = dims.width - dims.margin_left - dims.margin_right;
    let num_col = bp.num_col.max(1);
    // `@numCol` columns share the frame less the `@spcCol` gaps between
    // them: PowerPoint's second of two columns starts one column and one
    // gap right of the first (`text-body` probes 22 and 23).
    let mut text_width = if num_col > 1 {
        (full_text_width - bp.column_spacing.to_pixels() * f64::from(num_col - 1))
            / f64::from(num_col)
    } else {
        full_text_width
    };
    let default_font_size = default_font_size_of(&body.paragraphs);
    let should_wrap = bp.wrap != WrapMode::None;
    let font_scale = bp.font_scale * correction;
    let ln_spc_reduction = bp.ln_spc_reduction;
    let scaled_default_font_size_pt = default_font_size * font_scale;
    if bp.anchor_center {
        let block = layout_paragraphs_with(
            &body.paragraphs,
            default_font_size,
            should_wrap,
            &WrapColumn::new(text_width).with_kinsoku(kinsoku),
            ln_spc_reduction,
            font_scale,
            bp.compat_ln_spc,
            bp.face_lines,
            measurer,
        );
        let block_width = if should_wrap && fills_column(body, &block.lines) {
            text_width
        } else {
            block.width
        };
        text_width = centre_block(
            &mut dims.margin_left,
            &mut dims.margin_right,
            text_width,
            block_width,
        );
    }
    let default_line_height_ratio = get_default_line_height_ratio(body, measurer);
    let default_ascender_ratio = default_ascender_ratio_of(&body.paragraphs, measurer);
    BodyLayout {
        dims,
        text_width,
        default_font_size,
        should_wrap,
        font_scale,
        ln_spc_reduction,
        scaled_default_font_size_pt,
        default_ascender_ratio,
        default_natural_height_pt: scaled_default_font_size_pt * default_line_height_ratio,
    }
}
