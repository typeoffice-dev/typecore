//! A paragraph's lines: their widths, wrapping for a block, and empty-line advances.

use super::*;
use crate::text_wrap::{SOFT_HYPHEN, WrappedLine, shows, tracked_run_width, wrap_paragraph_in};

/// A paragraph's natural line height in points: the tallest face among
/// its runs, or the `<a:endParaRPr>` size for a paragraph with no words.
pub(super) fn natural_height_of(
    para: &Paragraph,
    is_empty: bool,
    default_font_size: f64,
    font_scale: f64,
    default_ratio: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    if is_empty
        && let Some(size) = para
            .end_para_run_properties
            .as_ref()
            .and_then(|p| p.font_size)
    {
        return size.raw() * font_scale * default_ratio;
    }
    compute_line_natural_height(&para.runs, default_font_size, font_scale, measurer)
}

/// The drawn width of one line's words in px, its character spacing
/// included and its trailing spaces left out (the wrap trimmed them).
pub(super) fn line_width(
    line: &WrappedLine,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> f64 {
    line.segments
        .iter()
        .map(|seg| {
            // A tab draws no glyph and moves the pen to the stop it
            // reached, which is the room it takes on the line.
            if let Some(advance) = seg.tab_advance {
                return advance;
            }
            let pt = seg.properties.font_size.map_or(default_font_size, Pt::raw) * font_scale;
            // A run that measures itself takes its own advance and not
            // the width of the characters standing in for it.
            if let Some(own) = measurer.atomic_run_box(&seg.properties, pt) {
                return own.advance;
            }
            tracked_run_width(
                measurer,
                &seg.text,
                pt,
                typecore_font::text_measurer::FontStyle {
                    bold: seg.properties.bold.unwrap_or(false),
                    italic: seg.properties.italic.unwrap_or(false),
                },
                &seg.properties,
                None,
            )
        })
        .sum()
}

/// What one paragraph's lines are laid out with.
#[derive(Clone)]
pub(super) struct ParagraphLayout {
    pub(super) default_font_size: f64,
    pub(super) should_wrap: bool,
    pub(super) column: WrapColumn,
    pub(super) ln_spc_reduction: f64,
    pub(super) font_scale: f64,
    pub(super) compat_ln_spc: bool,
    /// The paragraph's face line where its lines are set by it
    /// ([`paragraph_face_line`]), which its spacing percents and empty lines take.
    pub(super) face: Option<FaceLine>,
    /// Each line is set by its own faces' line ([`line_face_line`]).
    pub(super) face_lines: bool,
    pub(super) default_ratio: f64,
    /// The body's ascender ratio, for a line that names no face.
    pub(super) default_ascender: f64,
}

/// The advance of a line with no words in `para`, in px: the one line
/// the renderer draws for a paragraph with no words, else the
/// paragraph's own pitch.
pub(super) fn empty_line_advance_px(
    para: &Paragraph,
    is_empty: bool,
    paragraph_size_pt: f64,
    at: &ParagraphLayout,
    measurer: &dyn TextMeasurer,
) -> f64 {
    let ParagraphLayout {
        default_font_size,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        default_ratio,
        ..
    } = *at;
    let natural_height_pt = natural_height_of(
        para,
        is_empty,
        default_font_size,
        font_scale,
        default_ratio,
        measurer,
    );
    let safe_height_pt = if natural_height_pt > 0.0 {
        natural_height_pt
    } else {
        default_font_size * font_scale * default_ratio
    };
    // A paragraph with no words is the one line the renderer draws for it.
    let empty_paragraph_px = is_empty.then(|| {
        empty_paragraph_line_height_pt(para, paragraph_size_pt, default_font_size * font_scale)
            * PX_PER_PT
    });
    let paragraph_pitch_px = pitch_pt(
        para,
        paragraph_size_pt,
        safe_height_pt,
        ln_spc_reduction,
        compat_ln_spc,
    ) * PX_PER_PT;
    empty_paragraph_px.unwrap_or(paragraph_pitch_px)
}

/// A paragraph's lines as the renderer's wrap breaks them, or one empty
/// line for a paragraph that puts nothing on the slide.
pub(super) fn wrap_for_block(
    para: &Paragraph,
    is_empty: bool,
    at: &ParagraphLayout,
    measurer: &dyn TextMeasurer,
) -> Vec<WrappedLine> {
    if is_empty {
        return vec![WrappedLine::default()];
    }
    // Through the column rather than its width and its overhang: the
    // column also carries the deck's own line-breaking sets, and a wrap
    // that rebuilt the column from two of its three figures broke lines
    // the renderer does not break. A block laid out that way reserves
    // room for lines nobody draws.
    let mut column = at.column.clone();
    if !at.should_wrap {
        column.width = f64::INFINITY;
        column.first_line_width = f64::INFINITY;
    }
    wrap_paragraph_in(
        para,
        &column,
        at.default_font_size * at.font_scale,
        at.font_scale,
        measurer,
    )
}

/// The steps the lines of a paragraph are placed in its text within, for each character of the
/// text. Placing them all reads each character a few times.
const STEPS_A_CHARACTER: usize = 16;

/// The lines of a paragraph placed in its text, one after another.
pub(super) struct LineSpans<'t> {
    text: &'t [char],
    /// Where the line before ended.
    cursor: usize,
    /// The comparisons left to looking for lines.
    left: usize,
}

impl<'t> LineSpans<'t> {
    pub(super) fn new(text: &'t [char]) -> Self {
        Self {
            text,
            cursor: 0,
            left: (text.len() + 1).saturating_mul(STEPS_A_CHARACTER),
        }
    }

    /// Where the next line's words sit in the text, in characters; `broken`
    /// says that a line break ends the line, and the line after it then
    /// starts behind that break, with words on it or none.
    ///
    /// The words are looked for rather than counted, because the wrap drops
    /// the whitespace a break consumed: it belongs to neither line. A line
    /// the search cannot place starts where the line before it ended, and so
    /// does every line once the search has taken what the text allows it.
    pub(super) fn next(&mut self, words: &[char], broken: bool) -> (usize, usize) {
        let span = self.place(words);
        if broken && let Some(rest) = self.text.get(span.1..) {
            let line_break = rest.iter().position(|c| *c == '\n');
            self.cursor = line_break.map_or(span.1, |at| span.1 + at + 1);
        }
        span
    }

    fn place(&mut self, words: &[char]) -> (usize, usize) {
        let mut start = self.cursor;
        while let Some(rest) = self.text.get(start..)
            && self.left > 0
        {
            let same = rest
                .iter()
                .zip(words)
                .take_while(|(written, shown)| shows(**shown, **written))
                .count();
            self.left = self.left.saturating_sub(same + 1);
            if same == words.len() {
                self.cursor = start + same;
                return (start, self.cursor);
            }
            start += 1;
        }
        let from = self.cursor;
        self.cursor = (from + words.len()).min(self.text.len());
        (from, self.cursor)
    }
}

/// One paragraph's lines: its wrap, each line's room in the block, its
/// advance to the next baseline, its width and where its words sit in the
/// paragraph's text, each with the part of its box below its baseline and
/// the part a line set at single spacing would reach below it, in px; and the face lines
/// its spacing is taken of ([`spacing_faces`]). Every line's `gap_before` is left zero for
/// the caller to set.
pub(super) fn paragraph_lines(
    para: &Paragraph,
    idx: usize,
    at: &ParagraphLayout,
    measurer: &dyn TextMeasurer,
) -> (Vec<(BlockLine, f64, f64)>, SpacingFaces) {
    let at = at.clone();
    let ParagraphLayout {
        default_font_size,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        face,
        face_lines,
        default_ascender,
        ..
    } = at;
    let is_empty = !para
        .runs
        .iter()
        .any(|r| run_has_content(r, default_font_size, font_scale, measurer));
    let paragraph_size_pt = face_line_size(
        face,
        get_paragraph_font_size(para, default_font_size, font_scale, measurer) * font_scale,
    );
    let empty_advance = empty_line_advance_px(para, is_empty, paragraph_size_pt, &at, measurer);
    let wrapped = wrap_for_block(para, is_empty, &at, measurer);
    let text: Vec<char> = para.runs.iter().flat_map(|r| r.text.chars()).collect();
    let mut spans = LineSpans::new(&text);
    let mut out = Vec::with_capacity(wrapped.len());
    for (k, line) in wrapped.iter().enumerate() {
        // Under `wrap="none"` the column is unbounded, so every line after
        // the first starts at an `<a:br/>`, where PowerPoint breaks too.
        let words: Vec<char> = line.segments.iter().flat_map(|s| s.text.chars()).collect();
        let (start, end) = spans.next(&words, line.broken);
        let (line_font_size, line_ascender) = line_box(
            &line.segments,
            line_mark(para, &wrapped, k),
            default_font_size,
            font_scale,
            default_ascender,
            measurer,
        );
        let line_natural =
            compute_line_natural_height(&line.segments, default_font_size, font_scale, measurer);
        let line_face = if line.segments.is_empty() {
            face
        } else {
            line_face_line(
                line.segments
                    .iter()
                    .map(|s| (s.text.as_str(), &s.properties)),
                None,
                face_lines,
                measurer,
            )
        };
        let (line_font_size, line_ascender) =
            on_face_line(line_face, line_font_size, line_ascender);
        let (size_for_box, ascender) = if line.segments.is_empty() {
            (
                paragraph_size_pt,
                on_face_line(face, 0.0, default_ascender).1,
            )
        } else {
            (line_font_size, line_ascender)
        };
        let advance = if line.segments.is_empty() {
            empty_advance
        } else {
            pitch_pt(
                para,
                line_font_size,
                line_natural,
                ln_spc_reduction,
                compat_ln_spc,
            ) * PX_PER_PT
        };
        // A line holding an equation is at least as tall as the equation
        // was laid out, whatever the paragraph's line spacing gives its
        // font size, so the equation reaches into neither neighbour.
        let atomic = AtomicLine::of(&line.segments, default_font_size, font_scale, measurer);
        let width = line_width(line, default_font_size, font_scale, measurer);
        // A line of text alone keeps the figures it was always given, in px
        // throughout, so no rounding of a unit round trip moves it.
        let (pitch, below, single_below) = if atomic.is_empty() {
            (
                advance,
                below_baseline_pt(size_for_box, ascender, advance / PX_PER_PT) * PX_PER_PT,
                size_for_box * (SINGLE_LINE_PITCH_EM - ascender) * PX_PER_PT,
            )
        } else {
            let (above, below) = atomic.line_box_pt(advance / PX_PER_PT, size_for_box, ascender);
            (
                (above + below) * PX_PER_PT,
                below * PX_PER_PT,
                below * PX_PER_PT,
            )
        };
        out.push((
            BlockLine {
                paragraph: idx,
                start,
                end,
                hyphenated: words.last() == Some(&'-')
                    && end.checked_sub(1).and_then(|last| text.get(last)) == Some(&SOFT_HYPHEN),
                width,
                height: pitch,
                advance: pitch,
                gap_before: 0.0,
            },
            below,
            single_below,
        ));
    }
    let spacing = spacing_faces(para, &wrapped, face_lines, measurer);
    (out, spacing)
}
