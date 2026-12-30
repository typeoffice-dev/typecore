//! Paragraphs placed in a box: baselines and word strips.

use super::*;

/// One line of a block, placed in its box.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedLine {
    /// The line as it was laid out.
    pub line: BlockLine,
    /// The baseline's y in the box, in px from the box's top. It lies a
    /// whole number of points below the block's top
    /// ([`baseline_on_whole_point_pt`]), so two baselines differ by the
    /// lines' steps only to within a point.
    pub baseline: f64,
    /// The top of the room the line takes, in px from the box's top: the
    /// strip the line occupies in the block, `BlockLine::height` tall.
    pub top: f64,
    /// Where the line's words start, in px from the box's left: the left of
    /// the words for a left-aligned paragraph, their middle for a centred
    /// one, their right for a right-aligned one.
    pub anchor_x: f64,
    /// `start`, `middle` or `end`: which end of the words `anchor_x` names.
    pub anchor: &'static str,
    /// What ends the line.
    pub ending: LineEnding,
    /// Every character's own place, from where the line's words start.
    ///
    /// Empty from [`place_paragraphs`] itself: computing them costs one
    /// measurer call per character, which a layout pass pays many times
    /// over for one settled line while probing candidate widths. A
    /// caller that wants them for a *settled* line calls [`line_glyphs`]
    /// once itself, the way `typecore-layout`'s final line-placement
    /// pass does for the editor's model.
    pub glyphs: Vec<LineGlyph>,
}

/// The lines of a block placed in `at`.
///
/// The block is anchored by the room its lines take
/// ([`layout_paragraphs`]), the first baseline sits an ascender below the
/// top of the block, and every line after it follows by its own advance;
/// each baseline is then drawn on the whole point below the block's top
/// nearest to where those steps put it ([`baseline_on_whole_point_pt`]).
/// This is where the renderer draws them, so a layout engine that sizes
/// the box by the same lines knows where every word of the box lands -
/// **as long as it hands over the same line-breaking rules**, which is
/// what `kinsoku` is for and what decides which words are on a line at
/// all.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn place_paragraphs(
    paragraphs: &[Paragraph],
    at: BlockBox,
    default_font_size: f64,
    should_wrap: bool,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    // The deck's line-breaking rules, which decide where a line may be
    // broken and so which words are on it. `WrapColumn` carries the
    // built-in tables on its own, so a caller passing `Kinsoku::default`
    // gets those and differs from a deck that states its own
    // `<p:kinsoku>` sets. Hand over the sets the deck states, as every
    // wrap the renderer runs does, or the lines placed here are not the
    // lines it draws.
    //
    // The rules rather than the whole column: the width the words wrap
    // in is derived from `at` here, as every production caller derives it
    // from its own box. Taking the column instead would move that
    // derivation to each call site, where it can drift; the rules are the
    // one figure a box cannot state.
    kinsoku: &Kinsoku,
    measurer: &dyn TextMeasurer,
) -> Vec<PlacedLine> {
    let text_width = at.width - at.margin_left - at.margin_right;
    let layout = layout_paragraphs_with(
        paragraphs,
        default_font_size,
        should_wrap,
        &WrapColumn::new(text_width).with_kinsoku(kinsoku),
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        at.face_lines,
        measurer,
    );
    let usable_height = at.height - at.margin_top - at.margin_bottom;
    // The height a block held at the middle or the foot is placed by, as
    // `text_block_height` gives it: with `@spcFirstLastPara` the first
    // space before and the last space after, without it the last line
    // reaching its descent.
    let held = layout.height
        + held_ends(
            at.spc_first_last_para,
            &layout,
            paragraphs,
            default_font_size,
            font_scale,
            measurer,
        );
    let mut y = match at.anchor {
        BlockAnchor::Top => at.margin_top,
        BlockAnchor::Centre => at.margin_top + (usable_height - held) / 2.0,
        BlockAnchor::Bottom => at.margin_top + (usable_height - held),
    };
    let first = paragraphs.first();
    let first_font_size = first.map_or(default_font_size, |p| {
        get_paragraph_font_size(p, default_font_size, font_scale, measurer)
    }) * font_scale;
    let ascender = default_ascender_ratio_of(paragraphs, measurer);
    // A first line holding runs of several sizes sets its box by its largest.
    let first_box = first_line_box(
        paragraphs,
        default_font_size,
        should_wrap,
        &WrapColumn::new(text_width).with_kinsoku(kinsoku),
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        ascender,
        measurer,
    );
    let first_font_size = first_box.map_or(first_font_size, |(size, _)| size);
    let first_face = first_line_face(
        paragraphs,
        default_font_size,
        should_wrap,
        &WrapColumn::new(text_width).with_kinsoku(kinsoku),
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        at.face_lines,
        measurer,
    );
    let first_ascender = first_box.map_or_else(
        || {
            first_line_ascender_ratio(
                paragraphs,
                ascender,
                default_font_size,
                should_wrap,
                &WrapColumn::new(text_width).with_kinsoku(kinsoku),
                ln_spc_reduction,
                font_scale,
                compat_ln_spc,
                measurer,
            )
        },
        |(_, ratio)| ratio,
    );
    let (first_font_size, first_ascender) =
        on_face_line(first_face, first_font_size, first_ascender);
    let first_spacing = first.map_or(DEFAULT_LINE_SPACING, |p| {
        first_line_spacing_factor(p, first_font_size, ln_spc_reduction)
    });
    let block_top = y;
    // An equation on the first line drops the baseline until the equation
    // starts its room below the block's top, as the renderer sets it.
    let first_atomic = first.map_or_else(AtomicLine::default, |p| {
        AtomicLine::of(&p.runs, default_font_size, font_scale, measurer)
    });
    let text_offset = first_baseline_offset_pt(
        first_font_size,
        first_atomic.ascender_ratio(first_ascender),
        first_spacing,
        at.is_table_cell,
    );
    let pitch = first_spacing * first_font_size * SINGLE_LINE_PITCH_EM;
    let first_offset = first_atomic.first_offset_pt(text_offset, pitch, first_font_size, ascender);
    y += first_offset * PX_PER_PT;
    let mut placed: Vec<PlacedLine> = Vec::with_capacity(layout.lines.len());
    let mut texts = ParagraphTexts::new(paragraphs);
    // The strip each line takes in the block, from the block's own top.
    let mut top = block_top;
    for (i, line) in layout.lines.iter().enumerate() {
        if i > 0 {
            y += placed[i - 1].line.advance + line.gap_before;
            top += placed[i - 1].line.height + line.gap_before;
        }
        let para = paragraphs.get(line.paragraph);
        let (anchor_x, anchor) = line_anchor(para, at, text_width);
        let ending = texts
            .get(line.paragraph)
            .map_or(LineEnding::Paragraph, |(_, text)| {
                line_ending_in(text, line, layout.lines.get(i + 1))
            });
        placed.push(PlacedLine {
            line: line.clone(),
            baseline: drawn_baseline_px(block_top, y),
            top,
            anchor_x,
            anchor,
            ending,
            glyphs: Vec::new(),
        });
    }
    placed
}

/// Where a line of `para` is anchored in `at`, and how: its start, centre
/// or end, by the paragraph's alignment and its margins.
pub(super) fn line_anchor(
    para: Option<&Paragraph>,
    at: BlockBox,
    text_width: f64,
) -> (f64, &'static str) {
    let margin_left = para
        .and_then(|p| p.properties.margin_left)
        .map_or(0.0, typecore_units::Emu::to_pixels);
    // `<a:pPr @marR>` takes room off the right of the column, so a
    // line has less of it and a right-aligned line ends further in.
    let margin_right = para
        .and_then(|p| p.properties.margin_right)
        .map_or(0.0, typecore_units::Emu::to_pixels);
    let start_x = at.margin_left + margin_left;
    let column = text_width - margin_left - margin_right;
    match para.and_then(|p| p.properties.alignment) {
        Some(ParagraphAlignment::Ctr) => (start_x + column / 2.0, "middle"),
        Some(ParagraphAlignment::R) => (at.width - at.margin_right - margin_right, "end"),
        Some(
            ParagraphAlignment::L
            | ParagraphAlignment::Just
            | ParagraphAlignment::JustLow
            | ParagraphAlignment::Dist
            | ParagraphAlignment::ThaiDist,
        )
        | None => (start_x, "start"),
    }
}

/// The strip a placed line's words occupy, in px from the box's top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WordStrip {
    /// The strip's top.
    pub top: f64,
    /// The strip's height.
    pub height: f64,
}

/// The strip each line of `lines` occupies around its own words, in px
/// from the box's top: what a caret, a hit test, a selection or a
/// character's box is placed in.
///
/// [`PlacedLine::top`] is the strip a line takes **in the block**, and the
/// block's strips advance by each line's height; the drawn words advance
/// by each line's advance and sit on a whole point
/// ([`baseline_on_whole_point_pt`]). So each strip here stands around its
/// own drawn baseline, at the offset the first line's strip has from its
/// own, and its bottom is where the line boxes put it relative to the next strip's
/// top: the next top less the next line's gap and less what the line's
/// advance falls short of its height. The rounding of the two baselines
/// therefore goes into the height, never into a gap or an overlap: two
/// lines whose boxes meet have strips that meet, and two whose advance
/// is less than their height overlap by exactly that much, as the drawing
/// does. The last line keeps its own height.
#[must_use]
pub fn word_strips(lines: &[PlacedLine]) -> Vec<WordStrip> {
    let above_baseline = lines
        .first()
        .map_or(0.0, |first| first.baseline - first.top);
    let tops: Vec<f64> = lines
        .iter()
        .map(|placed| placed.baseline - above_baseline)
        .collect();
    lines
        .iter()
        .enumerate()
        .map(|(i, placed)| {
            let height = match (lines.get(i + 1), tops.get(i + 1)) {
                (Some(next), Some(&next_top)) => {
                    next_top - next.line.gap_before - placed.line.advance + placed.line.height
                        - tops[i]
                }
                _ => placed.line.height,
            };
            WordStrip {
                top: tops[i],
                height,
            }
        })
        .collect()
}

/// Where a baseline the line boxes put at `y` px is drawn, in px from the
/// box's top: on the whole point below `block_top` nearest to it
/// ([`baseline_on_whole_point_pt`]).
pub(super) fn drawn_baseline_px(block_top: f64, y: f64) -> f64 {
    block_top + baseline_on_whole_point_pt((y - block_top) / PX_PER_PT) * PX_PER_PT
}
