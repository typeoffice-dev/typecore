use super::tests::make_paragraph_with_props;
use super::*;
use slideglance_font::text_measurer::HeuristicTextMeasurer;
use slideglance_font::text_model::{RunProperties, TextRun};
use slideglance_units::Pt;

/// The advance the stub gives a run it measures itself.
const OWN_ADVANCE: f64 = 40.0;

/// A measurer that answers for one shape of run the font metrics do
/// not describe: any run carrying `<a:rPr>` math markup occupies a
/// fixed box, however many characters its text holds.
///
/// This is the shape of the answer the renderer's equation measurer
/// gives, without an equation engine behind it: the wrap's contract
/// is that such a run is one unbreakable unit of the width it
/// answered, and this crate never asks what is in it.
struct BoxedRunMeasurer;

impl TextMeasurer for BoxedRunMeasurer {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        HeuristicTextMeasurer.measure_text_width(
            text,
            font_size_pt,
            style,
            font_family,
            font_family_ea,
        )
    }

    fn get_line_height_ratio(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        HeuristicTextMeasurer.get_line_height_ratio(font_family, font_family_ea)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        HeuristicTextMeasurer.get_ascender_ratio(font_family, font_family_ea)
    }

    fn atomic_run_box(&self, props: &RunProperties, _font_size_pt: f64) -> Option<AtomicRunBox> {
        props.math.as_ref().map(|_| AtomicRunBox {
            advance: OWN_ADVANCE,
            ascent: 40.0,
            descent: 12.0,
        })
    }
}

/// A paragraph of `(text, measures_itself)` runs at 18pt.
fn paragraph(runs: &[(&str, bool)]) -> Paragraph {
    let mut para = make_paragraph_with_props(&[], &RunProperties::default());
    para.runs = runs
        .iter()
        .map(|(text, own)| TextRun {
            text: (*text).to_string(),
            properties: RunProperties {
                font_size: Some(Pt::new(18.0)),
                math: own.then(|| "<m:oMath/>".to_string()),
                ..RunProperties::default()
            },
            field_type: None,
        })
        .collect();
    para
}

fn wrap(para: &Paragraph, width: f64) -> Vec<WrappedLine> {
    wrap_paragraph_with_first_line(
        para,
        &WrapColumn::new(width),
        18.0,
        1.0,
        &BoxedRunMeasurer,
        &|_| None,
    )
}

/// An equation asks its line for its ascent and the room PowerPoint
/// leaves above it, 0.144 of its size, and for its descent below.
#[test]
fn an_equation_asks_its_room_above_and_its_descent_below() {
    let lines = wrap(&paragraph(&[("stand-in", true)]), 400.0);
    let line = crate::text_block::AtomicLine::of(&lines[0].segments, 18.0, 1.0, &BoxedRunMeasurer);
    let px = crate::text_block::PX_PER_PT;
    assert!(
        (line.above_pt - (40.0 / px + 0.144 * 18.0)).abs() < 1e-9,
        "{line:?}"
    );
    assert!((line.below_pt - 12.0 / px).abs() < 1e-9, "{line:?}");
    let text = wrap(&paragraph(&[("words", false)]), 400.0);
    assert!(
        crate::text_block::AtomicLine::of(&text[0].segments, 18.0, 1.0, &BoxedRunMeasurer)
            .is_empty()
    );
}

/// A line holding an equation is set with an ascender ratio no lower
/// than `EQUATION_LINE_ASCENDER_RATIO`: at 24 pt, single spacing,
/// Calibri's 0.936 leaves 6.336 pt below the baseline of a text line
/// and 6.2616 below an equation's (PowerPoint draws a lone equation's
/// first baseline 23 pt below the top, where 0.936 gives 22.464), and
/// Arial's 0.9724 is kept as it is.
#[test]
fn a_line_holding_an_equation_takes_at_least_the_equation_ratio() {
    use crate::text_block::{AtomicLine, EQUATION_LINE_ASCENDER_RATIO};
    let equation = AtomicLine {
        above_pt: 10.0,
        below_pt: 2.0,
        size_pt: 24.0,
    };
    let (above, below) = equation.line_box_pt(24.0 * 1.2, 24.0, 0.936);
    assert!((below - 6.2616).abs() < 1e-9, "{below}");
    assert!((above - 22.5384).abs() < 1e-9, "{above}");
    let (_, text_below) = AtomicLine::default().line_box_pt(24.0 * 1.2, 24.0, 0.936);
    assert!((text_below - 6.336).abs() < 1e-9, "{text_below}");
    assert!((equation.ascender_ratio(0.936) - EQUATION_LINE_ASCENDER_RATIO).abs() < 1e-12);
    assert!((equation.ascender_ratio(0.9724) - 0.9724).abs() < 1e-12);
    assert!((AtomicLine::default().ascender_ratio(0.936) - 0.936).abs() < 1e-12);
}

/// An equation set larger than its line's text makes the line the
/// single-spaced line of text at the equation's size, although the
/// equation's own box reaches less far: a 24 pt equation on a 20 pt
/// line takes 28.8 pt, 6.2616 below the baseline and 22.5384 above, and
/// the block's first baseline drops by what the text part above grew.
#[test]
fn an_equation_larger_than_its_text_takes_the_line_of_its_size() {
    use crate::text_block::AtomicLine;
    let equation = AtomicLine {
        above_pt: 15.0,
        below_pt: 2.0,
        size_pt: 24.0,
    };
    let (above, below) = equation.line_box_pt(20.0 * 1.2, 20.0, 0.936);
    assert!((below - 6.2616).abs() < 1e-9, "{below}");
    assert!((above - 22.5384).abs() < 1e-9, "{above}");
    let first = equation.first_offset_pt(18.782, 24.0, 20.0, 0.936);
    assert!((first - 22.5384).abs() < 1e-9, "{first}");
    // At the text's size or below, the text's line is kept.
    let small = AtomicLine {
        size_pt: 16.0,
        ..equation
    };
    let (above, below) = small.line_box_pt(20.0 * 1.2, 20.0, 0.936);
    assert!((below - 5.218).abs() < 1e-9, "{below}");
    assert!((above - 18.782).abs() < 1e-9, "{above}");
    assert!((small.first_offset_pt(18.782, 24.0, 20.0, 0.936) - 18.782).abs() < 1e-9);
}

/// An equation reaching further below the baseline than its size's
/// share sets the line's part below, and the text keeps the rest of the
/// pitch above, but no less than `EQUATION_DEEP_LINE_ABOVE_EM` of the
/// equation's size: 7 pt deep at 20 pt, 19.01 above where the text
/// alone takes 18.782; 5.9 deep at 17 pt beside 20 pt text, 18.1 above,
/// and the block's first baseline raised by as much.
#[test]
fn an_equation_reaching_below_the_text_sets_the_part_below() {
    use crate::text_block::{AtomicLine, EQUATION_DEEP_LINE_ABOVE_EM};
    let deep = AtomicLine {
        above_pt: 12.0,
        below_pt: 7.0,
        size_pt: 20.0,
    };
    let (above, below) = deep.line_box_pt(20.0 * 1.2, 20.0, 0.936);
    assert!((below - 7.0).abs() < 1e-9, "{below}");
    assert!(
        (above - EQUATION_DEEP_LINE_ABOVE_EM * 20.0).abs() < 1e-9,
        "{above}"
    );
    let smaller = AtomicLine {
        above_pt: 10.5,
        below_pt: 5.9,
        size_pt: 17.0,
    };
    let (above, below) = smaller.line_box_pt(20.0 * 1.2, 20.0, 0.936);
    assert!((below - 5.9).abs() < 1e-9, "{below}");
    assert!((above - 18.1).abs() < 1e-9, "{above}");
    let first = smaller.first_offset_pt(18.782, 24.0, 20.0, 0.936);
    assert!((first - 18.1).abs() < 1e-9, "{first}");
    // Short of the equation size's share, the text's line is kept.
    let shallow = AtomicLine {
        below_pt: 4.0,
        ..smaller
    };
    assert!((shallow.line_box_pt(24.0, 20.0, 0.936).0 - 18.782).abs() < 1e-9);
}

/// A line whose equation reaches higher above the baseline than the
/// text keeps `EQUATION_SET_LINE_BELOW_EM` below it, not the 0.2609 of
/// a line the text sets: at 24 pt, 6.1248 pt, and the equation's own
/// part above.
#[test]
fn a_line_its_equation_sets_above_keeps_the_smaller_share_below() {
    use crate::text_block::{AtomicLine, EQUATION_SET_LINE_BELOW_EM};
    let equation = AtomicLine {
        above_pt: 24.0,
        below_pt: 2.0,
        size_pt: 24.0,
    };
    let (above, below) = equation.line_box_pt(24.0 * 1.2, 24.0, 0.936);
    assert!(
        (below - EQUATION_SET_LINE_BELOW_EM * 24.0).abs() < 1e-9,
        "{below}"
    );
    assert!((above - 24.0).abs() < 1e-9, "{above}");
    // An equation passing the text's part above by less than the
    // margin leaves the text its own share below.
    let barely = AtomicLine {
        above_pt: 22.5384 + 0.1,
        below_pt: 2.0,
        size_pt: 24.0,
    };
    let (_, below) = barely.line_box_pt(24.0 * 1.2, 24.0, 0.936);
    assert!((below - 6.2616).abs() < 1e-9, "{below}");
    // Its own depth still wins where it reaches further.
    let deep = AtomicLine {
        above_pt: 24.0,
        below_pt: 9.0,
        size_pt: 24.0,
    };
    assert!((deep.line_box_pt(24.0 * 1.2, 24.0, 0.936).1 - 9.0).abs() < 1e-9);
}

/// A block whose first line holds only an equation shorter than the
/// line puts its first baseline where the floor ratio puts it: at 40
/// pt with a face of ratio 0.936 (Calibri in the heuristic table),
/// 37.564 pt drawn at 38 where the face's own ratio gives 37.44, drawn
/// at 37; the equation's own 30 pt and its room stay under both.
#[test]
fn a_block_sets_an_equation_larger_than_its_text_as_text_of_its_size() {
    // A 40 pt equation whose box reaches 35.76 pt up, its room included,
    // on a 20 pt line: the line is 40 pt text's, 48 pt with 10.436 below
    // the baseline, so the first baseline is 37.564 pt down, drawn at 38.
    let mut para = paragraph(&[("H", false), ("x", true)]);
    para.runs[0].properties.font_size = Some(Pt::new(20.0));
    para.runs[0].properties.font_family = Some("Calibri".to_string());
    para.runs[1].properties.font_size = Some(Pt::new(40.0));
    let at = crate::text_block::BlockBox {
        width: 400.0,
        height: 400.0,
        margin_left: 0.0,
        margin_right: 0.0,
        margin_top: 0.0,
        margin_bottom: 0.0,
        anchor: crate::text_block::BlockAnchor::Top,
        is_table_cell: false,
        spc_first_last_para: false,
        face_lines: false,
    };
    let placed = crate::text_block::place_paragraphs(
        &[para],
        at,
        18.0,
        true,
        0.0,
        1.0,
        false,
        &slideglance_font::kinsoku::Kinsoku::default(),
        &BoxedRunMeasurer,
    );
    let px = crate::text_block::PX_PER_PT;
    assert!(
        (placed[0].baseline / px - 38.0).abs() < 1e-6,
        "{}",
        placed[0].baseline / px
    );
}

#[test]
fn a_block_sets_a_line_of_only_an_equation_at_the_floor_ratio() {
    let mut para = paragraph(&[("x", true)]);
    para.runs[0].properties.font_size = Some(Pt::new(40.0));
    para.runs[0].properties.font_family = Some("Calibri".to_string());
    let at = crate::text_block::BlockBox {
        width: 400.0,
        height: 400.0,
        margin_left: 0.0,
        margin_right: 0.0,
        margin_top: 0.0,
        margin_bottom: 0.0,
        anchor: crate::text_block::BlockAnchor::Top,
        is_table_cell: false,
        spc_first_last_para: false,
        face_lines: false,
    };
    let placed = crate::text_block::place_paragraphs(
        &[para],
        at,
        18.0,
        true,
        0.0,
        1.0,
        false,
        &slideglance_font::kinsoku::Kinsoku::default(),
        &BoxedRunMeasurer,
    );
    let px = crate::text_block::PX_PER_PT;
    assert!(BoxedRunMeasurer.get_ascender_ratio(Some("Calibri"), None) < 0.937);
    assert!(
        (placed[0].baseline / px - 38.0).abs() < 1e-6,
        "{}",
        placed[0].baseline / px
    );
}

/// A line of text after an equation steps by the equation's descent
/// and the text's ascent, and the block's first baseline sits the
/// equation's ascent and room below its top, as PowerPoint sets a
/// fraction and the line after it.
#[test]
fn a_block_places_an_equation_line_by_its_parts_above_and_below() {
    let paras = [
        paragraph(&[("stand-in", true)]),
        paragraph(&[("words", false)]),
    ];
    let at = crate::text_block::BlockBox {
        width: 400.0,
        height: 400.0,
        margin_left: 0.0,
        margin_right: 0.0,
        margin_top: 0.0,
        margin_bottom: 0.0,
        anchor: crate::text_block::BlockAnchor::Top,
        is_table_cell: false,
        spc_first_last_para: false,
        face_lines: false,
    };
    let placed = crate::text_block::place_paragraphs(
        &paras,
        at,
        18.0,
        true,
        0.0,
        1.0,
        false,
        &slideglance_font::kinsoku::Kinsoku::default(),
        &BoxedRunMeasurer,
    );
    let px = crate::text_block::PX_PER_PT;
    let on_point = crate::text_block::baseline_on_whole_point_pt;
    let above = 40.0 / px + 0.144 * 18.0;
    assert!(
        (placed[0].baseline - on_point(above) * px).abs() < 1e-6,
        "{:?}",
        placed[0].baseline
    );
    // The next baseline steps by the equation's descent and the
    // text's ascent from where the first one fell, not from the point
    // it was drawn on.
    let ratio = BoxedRunMeasurer.get_ascender_ratio(None, None);
    let step = 12.0 / px + ratio * 18.0;
    assert!(
        (placed[1].baseline - on_point(above + step) * px).abs() < 1e-6,
        "{} {}",
        placed[0].baseline,
        placed[1].baseline
    );
}

/// Every segment of `lines` that came from a run measuring itself.
fn own_segments(lines: &[WrappedLine]) -> Vec<&LineSegment> {
    lines
        .iter()
        .flat_map(|line| line.segments.iter())
        .filter(|seg| seg.properties.math.is_some())
        .collect()
}

#[test]
fn a_run_that_measures_itself_is_one_segment_however_long_its_text() {
    let text = "a stand-in long enough to fill several lines of this column";
    let lines = wrap(&paragraph(&[(text, true)]), OWN_ADVANCE * 1.5);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let own = own_segments(&lines);
    assert_eq!(own.len(), 1, "{lines:?}");
    assert_eq!(own[0].text, text, "{lines:?}");
}

#[test]
fn a_run_that_measures_itself_keeps_its_segment_with_no_text_at_all() {
    let lines = wrap(&paragraph(&[("", true)]), 200.0);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(own_segments(&lines).len(), 1, "{lines:?}");
}

#[test]
fn a_run_that_measures_itself_moves_whole_when_it_does_not_fit() {
    // Room for the word and half the box: the run that measures
    // itself has to leave the line, and it is the only thing that
    // can.
    let filler =
        HeuristicTextMeasurer.measure_text_width("filler", 18.0, FontStyle::default(), None, None);
    let lines = wrap(
        &paragraph(&[("filler", false), ("stand-in", true)]),
        OWN_ADVANCE.mul_add(0.5, filler),
    );
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(own_segments(&lines[..1]).is_empty(), "{lines:?}");
    assert_eq!(own_segments(&lines).len(), 1, "{lines:?}");
}

#[test]
fn a_run_wider_than_the_column_is_still_never_split() {
    let lines = wrap(&paragraph(&[("stand-in", true)]), OWN_ADVANCE / 8.0);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(own_segments(&lines).len(), 1, "{lines:?}");
}

#[test]
fn the_line_takes_the_box_the_run_answered_and_not_its_text() {
    let lines = wrap(&paragraph(&[("stand-in", true)]), 400.0);
    let width = crate::text_block::compute_line_natural_height(
        &lines[0].segments,
        18.0,
        1.0,
        &BoxedRunMeasurer,
    );
    // 52 px of box is 39 pt, taller than 18 pt of text at any of the
    // ratios the fallback metrics answer.
    assert!(width > 18.0 * 1.2, "got {width}");
    assert!(
        crate::text_block::atomic_line_extent_pt(&lines[0].segments, 18.0, 1.0, &BoxedRunMeasurer)
            > 0.0
    );
}

#[test]
fn a_paragraph_of_one_self_measuring_run_names_that_runs_size() {
    // `<a:spcBef>` and `<a:spcAft>` percentages scale the size this
    // answers, so a paragraph that is one self-measuring run has to
    // reach that run's size rather than fall through to the body's
    // default.
    let para = paragraph(&[("", true)]);
    assert!(
        (crate::text_block::get_paragraph_font_size(&para, 11.0, 1.0, &BoxedRunMeasurer) - 18.0)
            .abs()
            < f64::EPSILON
    );
    // A measurer that answers for nothing sees a run with no text
    // and falls through, which is what every caller had before.
    assert!(
        (crate::text_block::get_paragraph_font_size(&para, 11.0, 1.0, &HeuristicTextMeasurer)
            - 11.0)
            .abs()
            < f64::EPSILON
    );
}

#[test]
fn a_measurer_that_answers_for_nothing_wraps_the_text_as_before() {
    let text = "a stand-in long enough to fill several lines of this column";
    let lines = wrap_paragraph_with_first_line(
        &paragraph(&[(text, true)]),
        &WrapColumn::new(OWN_ADVANCE * 1.5),
        18.0,
        1.0,
        &HeuristicTextMeasurer,
        &|_| None,
    );
    assert!(lines.len() > 1, "{lines:?}");
}
