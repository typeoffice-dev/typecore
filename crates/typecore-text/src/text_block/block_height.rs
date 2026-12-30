//! A block's height, its shrink-to-fit scale, and its lines laid out at a column.

use super::*;

/// The line height ratio of the first run that names a face; 1.2 when
/// none does.
#[must_use]
pub fn get_default_line_height_ratio(body: &TextBody, measurer: &dyn TextMeasurer) -> f64 {
    default_line_height_ratio_of(&body.paragraphs, measurer)
}

pub(super) fn default_line_height_ratio_of(
    paragraphs: &[Paragraph],
    measurer: &dyn TextMeasurer,
) -> f64 {
    for para in paragraphs {
        for run in &para.runs {
            if run.properties.font_family.is_some() || run.properties.font_family_ea.is_some() {
                return measurer.get_line_height_ratio(
                    run.properties.font_family.as_deref(),
                    run.properties.font_family_ea.as_deref(),
                );
            }
        }
    }
    1.2
}

/// The height of `body`'s paragraphs in px, inside a column of
/// `column.width`: every paragraph's lines at its natural line height
/// times its line spacing, and between two paragraphs the larger of the
/// space after the first and the space before the second.
///
/// A paragraph without words counts one line at its end-of-paragraph
/// size. With `should_wrap` false a paragraph breaks only at `<a:br/>`.
///
/// This is the height a body held at the middle or the foot is placed
/// by, so it ends where PowerPoint ends it there: with
/// `@spcFirstLastPara` at the foot of the last line's box, the first
/// paragraph's space before and the last's space after counted; without
/// it at the last line's single descent below its baseline
/// ([`BlockLayout::foot`])
/// (`testing/powerpoint-probes/anchored-spacing`: 504 baselines of
/// Calibri boxes at 20, 38 and 49 pt held at the top, the middle and the
/// foot, at 80 to 150 % spacing).
#[must_use]
pub fn text_block_height(
    body: &TextBody,
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    let paragraphs = &body.paragraphs;
    let face_lines = body.body_properties.face_lines;
    let layout = layout_paragraphs_with(
        paragraphs,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        false,
        face_lines,
        measurer,
    );
    let ends = held_ends(
        body.body_properties.spc_first_last_para,
        &layout,
        paragraphs,
        default_font_size,
        font_scale,
        measurer,
    );
    layout.height + ends
}

/// What a block held at the middle or the foot takes below its lines'
/// boxes in px: with `spc_first_last_para` (`<a:bodyPr @spcFirstLastPara>`)
/// the first paragraph's space before and the last's space after, without
/// it the last line's [`BlockLayout::foot`], each spacing taken of the face line its
/// line is set by where the lines are set by their faces ([`BlockLayout::spacing`]).
/// [`text_block_height`] and
/// [`place_paragraphs`] hold a block by the same figure, so the lines a
/// body is drawn with and the lines it is measured and edited by stand
/// together.
pub(super) fn held_ends(
    spc_first_last_para: bool,
    layout: &BlockLayout,
    paragraphs: &[Paragraph],
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    if !spc_first_last_para {
        return layout.foot;
    }
    let size_of = |para: &Paragraph, face: Option<FaceLine>| {
        face_line_size(
            face,
            get_paragraph_font_size(para, default_font_size, font_scale, measurer) * font_scale,
        )
    };
    let before = paragraphs.first().map_or(0.0, |p| {
        let face = layout.spacing.first().and_then(|s| s.before);
        resolve_spacing_px_opt(p.properties.space_before, size_of(p, face))
    });
    let after = paragraphs.last().map_or(0.0, |p| {
        let face = layout.spacing.last().and_then(|s| s.after);
        resolve_spacing_px_opt(p.properties.space_after, size_of(p, face))
    });
    before + after
}

/// [`text_block_height`] over bare paragraphs, for a caller that has no
/// body around them (a layout engine sizing the box the words go into).
#[must_use]
pub fn paragraphs_height(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    layout_paragraphs(
        paragraphs,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        measurer,
    )
    .height
}

/// One line of a laid-out text block.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockLine {
    /// The paragraph the line is in, 0-based.
    pub paragraph: usize,
    /// Where the line's words start and end in the paragraph's text, in
    /// characters; the space a break consumed is in neither line.
    pub start: usize,
    /// See `start`.
    pub end: usize,
    /// Whether the line breaks at a soft hyphen, its last character, which
    /// it draws as a hyphen.
    pub hyphenated: bool,
    /// The drawn width of the line's words in px, trailing spaces left out.
    pub width: f64,
    /// The room the line takes in the block's height, in px: for the
    /// block's first line, its paragraph's natural line height times its
    /// line spacing; for every line after it, its [`Self::advance`], so the
    /// block grows by exactly what its baselines step by. A block is
    /// anchored by the sum of these.
    pub height: f64,
    /// The distance to the next line's baseline, in px: the line's own font
    /// size (or, with `compat_ln_spc`, its natural line height) times its
    /// line spacing. This is what the drawn lines advance by.
    pub advance: f64,
    /// Space before the line in px: the paragraph spacing above a
    /// paragraph's first line, 0 for every other line.
    pub gap_before: f64,
    /// How much farther than its box the line reaches below its baseline, in
    /// px, when it reaches its single line's descent there: above zero for a
    /// line spaced below single, whose box a quarter of its pitch cuts short
    /// of the descent, and below zero for one whose box a quarter of its
    /// pitch takes past it.
    pub foot: f64,
}

/// A text block laid out in a column.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockLayout {
    /// Every line's advance and every gap between paragraphs, in px.
    pub height: f64,
    /// The last line's [`BlockLine::foot`].
    pub foot: f64,
    /// The widest line, in px.
    pub width: f64,
    /// The lines in order.
    pub lines: Vec<BlockLine>,
    /// The face lines each paragraph's spacing is taken of, in order ([`spacing_faces`]).
    pub spacing: Vec<SpacingFaces>,
}

/// The lines of `paragraphs` in a column, with the height the block takes:
/// every paragraph wrapped by the renderer's wrap, its lines at its natural
/// line height times its line spacing, and between two paragraphs the
/// larger of the space after the first and the space before the second.
///
/// A paragraph without words is one empty line at its end-of-paragraph
/// size. With `should_wrap` false a paragraph breaks only at `<a:br/>`.
#[must_use]
pub fn layout_paragraphs(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> BlockLayout {
    layout_paragraphs_with(
        paragraphs,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        false,
        false,
        measurer,
    )
}

/// [`layout_paragraphs`], with `compat_ln_spc` (`<a:bodyPr compatLnSpc>`)
/// saying how a line's advance follows its line spacing: the font's own
/// line height when set, the font size when not; and with `face_lines`
/// (`BodyProperties::face_lines`) every line set by its face's own line
/// ([`on_face_line`]).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn layout_paragraphs_with(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    face_lines: bool,
    measurer: &dyn TextMeasurer,
) -> BlockLayout {
    let default_ratio = default_line_height_ratio_of(paragraphs, measurer);
    let default_ascender = default_ascender_ratio_of(paragraphs, measurer);
    let mut total = 0.0_f64;
    let mut widest = 0.0_f64;
    let mut lines: Vec<BlockLine> = Vec::new();
    let mut belows: Vec<f64> = Vec::new();
    let mut foot = 0.0_f64;
    let mut prev_space_after_px = 0.0_f64;
    let mut ends: Vec<SpacingFaces> = Vec::with_capacity(paragraphs.len());
    // Each paragraph wraps in the column its own margins, indent and
    // bullet leave it, by the rules the renderer draws it by
    // (`crate::paragraph_room`), so a block measured here is as tall as
    // the block drawn.
    let rooms =
        crate::paragraph_room::paragraph_rooms(paragraphs, default_font_size, font_scale, measurer);
    for (idx, para) in paragraphs.iter().enumerate() {
        let face = paragraph_face_line(para, face_lines, measurer);
        let (mut own, spacing) = paragraph_lines(
            para,
            idx,
            &ParagraphLayout {
                default_font_size,
                should_wrap,
                column: rooms
                    .get(idx)
                    .map_or_else(|| column.clone(), |room| room.wrap_column(column)),
                ln_spc_reduction,
                font_scale,
                compat_ln_spc,
                face,
                face_lines,
                default_ratio,
                default_ascender,
            },
            measurer,
        );
        let size_pt =
            get_paragraph_font_size(para, default_font_size, font_scale, measurer) * font_scale;
        let mut gap = 0.0;
        if idx > 0 {
            let space_before_px = resolve_spacing_px_opt(
                para.properties.space_before,
                face_line_size(spacing.before, size_pt),
            );
            gap = prev_space_after_px.max(space_before_px);
        }
        total += gap;
        if let Some((first, _)) = own.first_mut() {
            first.gap_before = gap;
        }
        ends.push(spacing);
        for (line, below) in own {
            foot = line.foot;
            // A line takes the room of its own box, so the block is the
            // sum of its lines' boxes and its paragraph gaps.
            widest = widest.max(line.width);
            total += line.height;
            lines.push(line);
            belows.push(below);
        }
        prev_space_after_px = resolve_spacing_px_opt(
            para.properties.space_after,
            face_line_size(spacing.after, size_pt),
        );
    }
    // A baseline steps to the next by what lies below it in its own box
    // and what lies above the next baseline in the next line's box, so a
    // smaller line after a larger one comes up by the difference.
    for i in 1..lines.len() {
        let above_next = lines[i].height - belows[i];
        lines[i - 1].advance = belows[i - 1] + above_next;
    }
    BlockLayout {
        height: total,
        foot,
        width: widest,
        lines,
        spacing: ends,
    }
}
