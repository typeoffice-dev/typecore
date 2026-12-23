//! A family no pinned face carries leaves a row saying so.
//!
//! A measurer built from a font set answers for the families its files
//! carry and for nothing else, deliberately, so that the same files
//! wrap the same words on every platform. A run in any other family is
//! still sized: by ratio, which puts its lines a tenth to a seventh out
//! from what a face would have given.
//!
//! Nothing in a measurement says which of the two happened, so a caller
//! comparing two engines meets a difference with no stated cause. The
//! row is that cause.

use crate::common;

use std::sync::Arc;

use typecore_font::{
    FontReport, FontStep, FontStyle, SetFont, TextMeasurer, font_set_measurer,
    font_set_measurer_reporting,
};

/// One measurement, in `family`, as a layout takes it.
fn width(measurer: &impl TextMeasurer, family: &str) -> f64 {
    measurer.measure_text_width("wrap me", 24.0, FontStyle::default(), Some(family), None)
}

/// A face that reports one family of its own.
fn face() -> SetFont {
    SetFont {
        bytes: Arc::new(common::font("DejaVuSans.ttf")),
        family: None,
    }
}

/// The family that face reports.
const KNOWN: &str = "DejaVu Sans";
const MISSING: &str = "A Family Nothing Supplies";

#[test]
fn a_family_the_set_carries_leaves_no_estimate_row() {
    let report = Arc::new(FontReport::new());
    let measurer =
        font_set_measurer_reporting(&[face()], &report).expect("the bundled face parses");
    let _ = width(&measurer, KNOWN);
    assert!(
        !report
            .rows()
            .iter()
            .any(|row| row.step == FontStep::Unresolved),
        "a family the set carries was reported as unmeasured: {:?}",
        report.rows()
    );
}

#[test]
fn a_family_the_set_does_not_carry_is_named() {
    let report = Arc::new(FontReport::new());
    let measurer =
        font_set_measurer_reporting(&[face()], &report).expect("the bundled face parses");
    let _ = width(&measurer, MISSING);
    let named: Vec<String> = report
        .rows()
        .into_iter()
        .filter(|row| row.step == FontStep::Unresolved)
        .map(|row| row.requested)
        .collect();
    assert_eq!(
        named,
        vec![MISSING.to_owned()],
        "the family nothing carries was not named"
    );
}

/// The faces and the answers are what they were: the row is a label and
/// not a change of policy. A set that carries the family measures the
/// same width through either constructor.
#[test]
fn reporting_does_not_change_what_is_measured() {
    let plain = font_set_measurer(&[face()]).expect("the bundled face parses");
    let report = Arc::new(FontReport::new());
    let reporting =
        font_set_measurer_reporting(&[face()], &report).expect("the bundled face parses");
    for family in [KNOWN, MISSING] {
        assert_eq!(
            width(&plain, family),
            width(&reporting, family),
            "the two constructors measured {family} differently"
        );
    }
}
