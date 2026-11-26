//! Lines set by their face's own line, as the text of a diagram's drawing is set
//! ([`slideglance_font::text_model::BodyProperties::face_lines`]).
//!
//! A text box sets a single-spaced line at 1.2 of its size and divides it by the face's
//! share above the baseline. A diagram's node text takes the face's own line instead
//! ([`FaceExtents::face_line`]): `K` of the size tall with `d` of it below the baseline,
//! its line spacing and its paragraph spacing percents taken of `K` rather than 1.2.
//! Every rule the box sets its lines by (the pitch, the part of a line below its baseline
//! at any spacing, the first baseline, the spacing percents) reads the size only as 1.2
//! of it and the ascender ratio only as the share of that line above the baseline, so a
//! line of the face's own line is the box's line at `K / 1.2` of the size with
//! `1.2 (1 - d / K)` above: [`on_face_line`] hands every such rule those two figures and
//! leaves the size the words are drawn and wrapped at as it is.
//!
//! Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/smartart-lines`):
//! 1652 baselines of process and list SmartArts in fourteen faces, held at the top and the
//! middle, at 80, 90, 100 and 150 % line spacing and 0, 15, 35 and 50 % space after.

use slideglance_font::text_measurer::{FaceExtents, FaceLine, TextMeasurer};
use slideglance_font::text_model::{Paragraph, RunProperties};

use super::SINGLE_LINE_PITCH_EM;
use crate::text_wrap::WrappedLine;

/// The face line `para`'s spacing percents and empty lines are taken of in a body whose
/// `face_lines` is set: the own line of every face its runs' text is drawn in, joined
/// ([`text_face_line`]), else of its paragraph mark; `None` where `face_lines` is not set
/// or the measurer holds no faces, and the box's line then stands.
#[must_use]
pub fn paragraph_face_line(
    para: &Paragraph,
    face_lines: bool,
    measurer: &dyn TextMeasurer,
) -> Option<FaceLine> {
    if !face_lines {
        return None;
    }
    let mark = para
        .end_para_run_properties
        .as_ref()
        .or_else(|| para.runs.first().map(|r| &r.properties));
    text_face_line(
        para.runs.iter().map(|r| (r.text.as_str(), &r.properties)),
        mark,
        measurer,
    )
}

/// The face line one laid-out line of `pieces` (text and run properties) is set by in a
/// body whose `face_lines` is set, else of `mark` where no piece holds text; `None` where
/// `face_lines` is not set or the measurer holds no faces.
#[must_use]
pub fn line_face_line<'a>(
    pieces: impl IntoIterator<Item = (&'a str, &'a RunProperties)>,
    mark: Option<&RunProperties>,
    face_lines: bool,
    measurer: &dyn TextMeasurer,
) -> Option<FaceLine> {
    if !face_lines {
        return None;
    }
    text_face_line(pieces, mark, measurer)
}

/// The face lines a paragraph's space before and space after are taken of in a body whose
/// `face_lines` is set: its first line's and its last line's ([`line_face_line`]), so a
/// paragraph of an East Asian line and a Latin line takes the space after it of the Latin
/// line (`mixed-readings.json`: 「下書き Draft」 in Candara and Yu Gothic, wrapped before
/// 「Draft」, stood the next paragraph 2 pt higher than its East Asian line would). Each is
/// the paragraph's own ([`paragraph_face_line`]) where a line holds no words.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpacingFaces {
    /// The face line the space before is taken of.
    pub before: Option<FaceLine>,
    /// The face line the space after is taken of.
    pub after: Option<FaceLine>,
}

/// The [`SpacingFaces`] of `para` broken into `lines`.
#[must_use]
pub fn spacing_faces(
    para: &Paragraph,
    lines: &[WrappedLine],
    face_lines: bool,
    measurer: &dyn TextMeasurer,
) -> SpacingFaces {
    if !face_lines {
        return SpacingFaces::default();
    }
    let whole = paragraph_face_line(para, face_lines, measurer);
    let of = |line: Option<&WrappedLine>| {
        line.and_then(|line| {
            line_face_line(
                line.segments
                    .iter()
                    .map(|s| (s.text.as_str(), &s.properties)),
                None,
                face_lines,
                measurer,
            )
        })
        .or(whole)
    };
    let worded = |line: &&WrappedLine| line.segments.iter().any(|s| !s.text.is_empty());
    SpacingFaces {
        before: of(lines.iter().find(worded)),
        after: of(lines.iter().rev().find(worded)),
    }
}

/// The line of every face the text of `pieces` is drawn in
/// ([`TextMeasurer::text_face_extents`]) and of each piece's own face (its Latin one),
/// joined: as far above the baseline as the tallest face's line reaches above it, and as
/// far below as the deepest reaches below. A line of East Asian words takes its East Asian
/// face's line joined with its run's Latin face's, and a line of Latin words alone the
/// Latin face's, whatever face its paragraph's other lines take. `mark` answers where no
/// piece holds text.
///
/// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/smartart-lines`,
/// `mixed-readings.json`): node lines of seven pairs of a Latin and an East Asian face
/// with Latin words, East Asian words, both on one line in either order, and the scripts
/// alternating line by line, 290 of 292 baselines within half the grid. In Bauhaus 93 and
/// Gabriola against MingLiU and Batang the Latin face reaches further above the baseline
/// and the East Asian face further below: a line of East Asian words alone stands taller
/// than the East Asian face's line, and a line of both stands by the two joined, where the
/// taller of the two lines alone misses 81 of the 292.
fn text_face_line<'a>(
    pieces: impl IntoIterator<Item = (&'a str, &'a RunProperties)>,
    mark: Option<&RunProperties>,
    measurer: &dyn TextMeasurer,
) -> Option<FaceLine> {
    let mut extents: Vec<FaceExtents> = pieces
        .into_iter()
        .filter(|(text, _)| !text.is_empty())
        .flat_map(|(text, props)| {
            let mut v = measurer.text_face_extents(text, props);
            v.extend(measurer.text_face_extents("", props));
            v
        })
        .collect();
    if extents.is_empty() {
        extents = mark.map_or_else(Vec::new, |props| measurer.text_face_extents("", props));
    }
    extents.iter().map(FaceExtents::face_line).reduce(|a, b| {
        let above = (a.line - a.descent).max(b.line - b.descent);
        let descent = a.descent.max(b.descent);
        FaceLine {
            line: above + descent,
            descent,
        }
    })
}

/// The size and ascender ratio the text box's rules set a line of `size_pt` by: as given
/// where `face` is `None`, else the size and ratio at which a box line is `face`'s own line
/// (`K / 1.2` of the size, `1.2 (1 - d / K)` above the baseline).
#[must_use]
pub fn on_face_line(face: Option<FaceLine>, size_pt: f64, ascender_ratio: f64) -> (f64, f64) {
    match face {
        Some(FaceLine { line, descent }) if line > 0.0 => (
            size_pt * line / SINGLE_LINE_PITCH_EM,
            SINGLE_LINE_PITCH_EM * (1.0 - descent / line),
        ),
        _ => (size_pt, ascender_ratio),
    }
}

/// The size the text box's rules read a paragraph spacing percent and an empty line by
/// ([`on_face_line`]).
#[must_use]
pub fn face_line_size(face: Option<FaceLine>, size_pt: f64) -> f64 {
    on_face_line(face, size_pt, 0.0).0
}
