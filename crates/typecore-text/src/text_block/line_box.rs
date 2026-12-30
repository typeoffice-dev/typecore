//! The size and ascent a line's box is set by when its runs differ in size.

use super::*;

impl<S: SegmentLike> SegmentLike for &S {
    fn properties(&self) -> &RunProperties {
        (*self).properties()
    }
    fn text(&self) -> &str {
        (*self).text()
    }
}

/// How big a segment is set, in pt before scaling: its own size, or
/// `default_font_size` where it states none.
fn size_of<S: SegmentLike>(segment: &S, default_font_size: f64) -> f64 {
    segment
        .properties()
        .line_size()
        .map_or(default_font_size, Pt::raw)
}

/// The size, in pt at `font_scale`, a line holding `segments` and ended by
/// `mark` ([`line_mark`]) sets its box by, and the share of that size its
/// ascent takes: the largest size any segment is set at, and the ascender
/// ratio of the segments set at that size alone with the mark
/// ([`segment_ascender_ratio`], `fallback` for segments naming no face).
///
/// Measured in PowerPoint 16.113.4 for Mac
/// (`testing/powerpoint-probes/ppt-findings`, `mixed-sizes`): Calibri at 20
/// and 24 pt on one line, in either order, stood its baseline 22 pt below
/// the box, where 24 pt alone stands it, and the next line 26 pt below
/// that, as after a 24 pt line; 12 and 36 pt likewise took 36 pt's 34 pt.
/// 12 pt Calibri beside 36 pt Noto Sans CJK KR, the paragraph ending in
/// the Noto run, stood it 35 pt below, where Noto's own ascent puts it,
/// not the 34 pt the two faces mixed give.
#[must_use]
pub fn line_box<S: SegmentLike>(
    segments: &[S],
    mark: Option<&RunProperties>,
    default_font_size: f64,
    font_scale: f64,
    fallback: f64,
    measurer: &dyn TextMeasurer,
) -> (f64, f64) {
    let Some(largest) = segments
        .iter()
        .map(|s| size_of(s, default_font_size))
        .reduce(f64::max)
    else {
        return (default_font_size * font_scale, fallback);
    };
    let at_largest: Vec<&S> = segments
        .iter()
        .filter(|s| size_of(*s, default_font_size) >= largest)
        .collect();
    (
        largest * font_scale,
        segment_ascender_ratio(&at_largest, mark, fallback, measurer),
    )
}

/// The first line of a paragraph: each run's characters on it, and the
/// mark that ends it ([`line_mark`]).
struct FirstLine<'p> {
    pieces: Vec<(String, RunProperties)>,
    mark: Option<&'p RunProperties>,
}

/// The first line of the first paragraph, its lines wrapped in `column`.
#[allow(clippy::too_many_arguments)]
fn first_line<'p>(
    first: &'p Paragraph,
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    measurer: &dyn TextMeasurer,
) -> Option<FirstLine<'p>> {
    let layout = layout_paragraphs_with(
        std::slice::from_ref(first),
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        false,
        measurer,
    );
    let line = layout.lines.first()?;
    let text = ParagraphText::of(first);
    let mark = match line_ending_in(&text, line, layout.lines.get(1)) {
        LineEnding::Paragraph => paragraph_mark(first),
        LineEnding::Wrap => None,
        LineEnding::Break => {
            let from = text.hanging_end(line.end);
            let upto = layout.lines.get(1).map_or(usize::MAX, |next| next.start);
            text.break_run(from, upto)
                .and_then(|index| first.runs.get(index))
                .map(|run| &run.properties)
        }
    };
    let mut at = 0;
    let mut on_line = Vec::new();
    for run in &first.runs {
        let len = run.text.chars().count();
        if len > 0 && at < line.end && at + len > line.start {
            let from = line.start.saturating_sub(at);
            let upto = (line.end - at).min(len);
            let piece: String = run.text.chars().skip(from).take(upto - from).collect();
            on_line.push((piece, run.properties.clone()));
        }
        at += len;
    }
    Some(FirstLine {
        pieces: on_line,
        mark,
    })
}

/// The face line ([`line_face_line`]) the first line of the first paragraph is set by in a
/// body whose `face_lines` is set, its lines wrapped in `column`: the faces of the words on
/// that line, which a paragraph whose later lines are in another script does not share;
/// `None` where `face_lines` is not set or the measurer holds no faces.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn first_line_face(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    face_lines: bool,
    measurer: &dyn TextMeasurer,
) -> Option<FaceLine> {
    let first = paragraphs.first()?;
    let whole = paragraph_face_line(first, face_lines, measurer)?;
    let on_line = first_line(
        first,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        measurer,
    );
    Some(
        on_line
            .and_then(|line| {
                line_face_line(
                    line.pieces
                        .iter()
                        .map(|(text, props)| (text.as_str(), props)),
                    line.mark,
                    face_lines,
                    measurer,
                )
            })
            .unwrap_or(whole),
    )
}

/// The size and ascender ratio ([`line_box`]) the first line of the first
/// paragraph sets its box by, its lines wrapped in `column`; `None` where
/// every run of that paragraph holding text is one size, whose first line
/// the paragraph's own size sets and [`first_line_ascender_ratio`] its
/// ratio.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn first_line_box(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    fallback: f64,
    measurer: &dyn TextMeasurer,
) -> Option<(f64, f64)> {
    let first = paragraphs.first()?;
    let mut sizes = first
        .runs
        .iter()
        .filter(|r| !r.text.is_empty())
        .map(|r| size_of(r, default_font_size));
    let one = sizes.next()?;
    if sizes.all(|s| s == one) {
        return None;
    }
    let FirstLine {
        pieces: on_line,
        mark,
    } = first_line(
        first,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        measurer,
    )?;
    Some(line_box(
        &on_line,
        mark,
        default_font_size,
        font_scale,
        fallback,
        measurer,
    ))
}

/// The ascender ratio the first line of the first paragraph sets its
/// baseline with ([`segment_ascender_ratio`]), its lines wrapped in
/// `column`, or `default` ([`default_ascender_ratio_of`], the paragraph
/// read as one line ended by its paragraph mark) where every face of the
/// paragraph has the one share.
///
/// The mark ending a line joins its faces, so a first line that wraps, or
/// that a break in another face ends, can stand at another share than the
/// paragraph read whole: Han letters in a run naming Calibri and Noto Sans
/// CJK KR wrapped over several lines stood their first line at Noto's
/// share and their last at the share of both (text-metrics probe,
/// `join/wrapped`). A paragraph whose faces all have one share is not laid
/// out, since every line of it sets that share.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn first_line_ascender_ratio(
    paragraphs: &[Paragraph],
    default: f64,
    default_font_size: f64,
    should_wrap: bool,
    column: &WrapColumn,
    ln_spc_reduction: f64,
    font_scale: f64,
    compat_ln_spc: bool,
    measurer: &dyn TextMeasurer,
) -> f64 {
    let Some(first) = paragraphs.first() else {
        return default;
    };
    let Some(named) = first
        .runs
        .iter()
        .position(|run| names_a_face(&run.properties))
    else {
        return default;
    };
    let runs = first.runs.get(named..).unwrap_or_default();
    // A paragraph whose every face, drawn or marking a line's end, has one
    // share sets that share on any line, so it is not laid out.
    let mut shares = drawn_shares(runs, measurer);
    let marks = std::iter::once(paragraph_mark(first)).chain(
        runs.iter()
            .filter(|run| matches!(run.text.as_str(), "\n" | "\r" | "\u{b}"))
            .map(|run| Some(&run.properties)),
    );
    shares.extend(
        marks
            .flatten()
            .filter_map(|mark| mark.font_family.as_deref())
            .map(|family| measurer.get_ascender_ratio(Some(family), None)),
    );
    let first_share = shares.first().copied().unwrap_or(default);
    if shares
        .iter()
        .all(|share| (share - first_share).abs() <= SAME_SHARE)
    {
        return default;
    }
    let Some(FirstLine {
        pieces: on_line,
        mark,
    }) = first_line(
        first,
        default_font_size,
        should_wrap,
        column,
        ln_spc_reduction,
        font_scale,
        compat_ln_spc,
        measurer,
    )
    else {
        return default;
    };
    let from = on_line
        .iter()
        .position(|(_, props)| names_a_face(props))
        .unwrap_or(0);
    segment_ascender_ratio(&on_line[from..], mark, default, measurer)
}

/// The ascender ratio of the first paragraph holding a run that names a
/// face, read over its runs from that one as one line ended by its
/// paragraph mark ([`segment_ascender_ratio`]); 1.0 when none does. The
/// paragraph's runs stand for its first line, which they are wherever the
/// paragraph sets one line; [`first_line_ascender_ratio`] reads the first
/// line where it is not.
#[must_use]
pub fn default_ascender_ratio_of(paragraphs: &[Paragraph], measurer: &dyn TextMeasurer) -> f64 {
    for para in paragraphs {
        let named = para
            .runs
            .iter()
            .position(|run| names_a_face(&run.properties));
        if let Some(first) = named {
            // The paragraph's runs from the first that names a face, so a
            // line mixing faces across runs takes its mixed ratio
            // ([`segment_ascender_ratio`]) whichever run comes first.
            return segment_ascender_ratio(
                &para.runs[first..],
                paragraph_mark(para),
                1.0,
                measurer,
            );
        }
    }
    1.0
}
