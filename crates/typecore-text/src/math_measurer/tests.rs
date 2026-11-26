use std::cell::Cell;

use slideglance_font::text_measurer::HeuristicTextMeasurer;

use super::*;

/// `a` over `b` as the text crate writes an `a14:m` out of a paragraph: no namespace
/// declarations of its own.
const FRACTION: &str = concat!(
    "<a14:m><m:oMath><m:f><m:num><m:r><m:t>a</m:t></m:r></m:num>",
    "<m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:oMath></a14:m>"
);

fn math_props(markup: &str) -> RunProperties {
    RunProperties {
        math: Some(markup.to_owned()),
        ..RunProperties::default()
    }
}

fn measurer<'a>(face: &'a EquationFace<'a>) -> MathMeasurer<'a> {
    MathMeasurer::new(Box::new(HeuristicTextMeasurer), face)
}

#[test]
fn a_math_run_answers_the_box_its_equation_is_typeset_into() {
    let face = EquationFace::of(MathFontSource::bundled());
    let own = measurer(&face)
        .atomic_run_box(&math_props(FRACTION), 24.0)
        .expect("the fraction typesets");
    let source = MathFontSource::bundled();
    let set = typeset_omml_with(
        FRACTION,
        TypesetOptions {
            font_size_pt: 24.0,
            max_width_pt: None,
        },
        &source.face().expect("the bundled face parses"),
    )
    .expect("the fraction typesets");
    assert_eq!(own.advance, set.width * PX_PER_PT);
    assert_eq!(own.ascent, set.ascent * PX_PER_PT);
    assert_eq!(own.descent, set.descent * PX_PER_PT);
    // A fraction reaches above and below the text's baseline.
    assert!(own.advance > 0.0 && own.ascent > 24.0 * 0.5 * PX_PER_PT && own.descent > 0.0);
}

#[test]
fn an_equation_scales_with_its_runs_size() {
    let face = EquationFace::of(MathFontSource::bundled());
    let m = measurer(&face);
    let small = m.atomic_run_box(&math_props(FRACTION), 12.0).unwrap();
    let large = m.atomic_run_box(&math_props(FRACTION), 36.0).unwrap();
    assert!(
        (large.advance / small.advance - 3.0).abs() < 0.05,
        "{small:?} {large:?}"
    );
}

#[test]
fn a_run_with_no_equation_is_answered_by_the_measurer_it_wraps() {
    let found = Cell::new(0);
    let face = EquationFace::new(|| {
        found.set(found.get() + 1);
        MathFontSource::bundled()
    });
    let m = measurer(&face);
    assert_eq!(m.atomic_run_box(&RunProperties::default(), 24.0), None);
    assert_eq!(m.atomic_run_box(&math_props("  "), 24.0), None);
    assert_eq!(
        found.get(),
        0,
        "no face is looked up for a run with no equation"
    );
    assert_eq!(
        m.get_ascender_ratio(Some("Calibri"), None),
        HeuristicTextMeasurer.get_ascender_ratio(Some("Calibri"), None)
    );
}

#[test]
fn broken_markup_takes_no_room_and_markup_that_is_not_xml_is_not_measured() {
    let face = EquationFace::of(MathFontSource::bundled());
    let m = measurer(&face);
    let numerator_only = "<m:oMath><m:f><m:num><m:r><m:t>a</m:t></m:r></m:num></m:f></m:oMath>";
    assert_eq!(
        m.atomic_run_box(&math_props(numerator_only), 24.0),
        Some(AtomicRunBox {
            advance: 0.0,
            ascent: 0.0,
            descent: 0.0
        })
    );
    assert_eq!(m.atomic_run_box(&math_props("<m:oMath>"), 24.0), None);
}

#[test]
fn a_wrap_width_breaks_a_long_equation_into_a_taller_box() {
    let long = format!(
        "<m:oMathPara><m:oMath><m:r><m:t>{}</m:t></m:r></m:oMath></m:oMathPara>",
        "y=a+b-c+d-e+f-g+h-i+j-k+l-m"
    );
    let face = EquationFace::of(MathFontSource::bundled());
    let m = measurer(&face);
    let one_line = m.atomic_run_box(&math_props(&long), 24.0).unwrap();
    let mut narrow = math_props(&long);
    narrow.math_wrap_width = Some(Pt::new(one_line.advance / PX_PER_PT / 3.0));
    let broken = m.atomic_run_box(&narrow, 24.0).unwrap();
    assert!(broken.advance < one_line.advance, "{broken:?} {one_line:?}");
    assert!(
        broken.height() > one_line.height(),
        "{broken:?} {one_line:?}"
    );
}

#[test]
fn the_face_is_found_once_and_an_equation_asked_again_is_remembered() {
    let found = Cell::new(0);
    let face = EquationFace::new(|| {
        found.set(found.get() + 1);
        MathFontSource::bundled()
    });
    let m = measurer(&face);
    let first = m.atomic_run_box(&math_props(FRACTION), 24.0);
    for _ in 0..200 {
        assert_eq!(m.atomic_run_box(&math_props(FRACTION), 24.0), first);
    }
    assert_eq!(found.get(), 1);
    assert_eq!(m.remembered_boxes(), 1);
    m.atomic_run_box(&math_props(FRACTION), 18.0);
    assert_eq!(m.remembered_boxes(), 2, "another size is another box");
}
