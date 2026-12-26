//! Where a flat chart's names stand from their axes and how far the axes' marks run, against what
//! PowerPoint 16.114 for Mac drew over `testing/powerpoint-probes/axis-readings`, `seats`.

use typecore_model::chart::{ChartAxis, ChartType, TickMark};

use super::letters::PX;
use super::probe::{ProbeFaces, SEAT_TOLERANCE, TOLERANCE};
use super::turned::stated;
use crate::chart::common::axis::{AxisText, axis_text};
use crate::chart::rig::{Rig, chart_data};

/// The text of a category axis at `size` pt in `face`.
fn text_of(size: u32, face: &str) -> AxisText {
    let props = stated(size, face);
    let mut data = chart_data(ChartType::Bar, Vec::new());
    data.category_axis = Some(ChartAxis {
        text_properties: Some(&props),
        ..ChartAxis::default()
    });
    Rig::default().with_text(&data, &ProbeFaces, None, |chart| {
        axis_text(chart, chart.category_axis.as_ref()).expect("a text")
    })
}

/// Value labels beside their ticks, the baseline so far under the tick. PowerPoint keeps the box of
/// a line nearer the line's own height in the last three faces than in the others.
#[test]
fn names_beside_an_axis_stand_under_their_ticks_by_their_face() {
    let close = SEAT_TOLERANCE;
    let slides = [
        (8, "Calibri", 2.52, close),
        (10, "Calibri", 3.12, close),
        (12, "Calibri", 2.72, close),
        (14, "Calibri", 3.36, close),
        (18, "Calibri", 4.56, close),
        (24, "Calibri", 6.48, close),
        (32, "Calibri", 7.92, close),
        (10, "Arial", 2.94, close),
        (14, "Arial", 4.56, close),
        (18, "Arial", 5.04, close),
        (24, "Arial", 7.44, close),
        (18, "Malgun Gothic", 6.42, close),
        (18, "Verdana", 6.24, 0.55),
        (18, "Times New Roman", 5.42, 0.55),
        (18, "Consolas", 5.76, 0.55),
    ];
    for (size, face, read, within) in slides {
        let under = text_of(size, face).beside(0.0) / PX;
        assert!(
            (under - read).abs() <= within,
            "{size} pt {face}: {under:.2}, PowerPoint {read}"
        );
    }
}

/// Category names over an axis along the top, the baseline so far over its line. PowerPoint keeps
/// the box of an Arial line there nearer the line's own height than beside a tick.
#[test]
fn names_over_an_axis_stand_on_their_place_by_their_face() {
    let slides = [
        (10, "Calibri", 10.17, SEAT_TOLERANCE),
        (18, "Calibri", 19.25, SEAT_TOLERANCE),
        (18, "Arial", 16.58, 0.45),
        (24, "Calibri", 25.35, SEAT_TOLERANCE),
    ];
    for (size, face, read, within) in slides {
        let over = -text_of(size, face).above(0.0) / PX;
        assert!(
            (over - read).abs() <= within,
            "{size} pt {face}: {over:.2}, PowerPoint {read}"
        );
    }
}

/// Major marks run a third of the names' ascent and minor ones a quarter, to each side they are
/// drawn on.
#[test]
fn tick_marks_run_by_the_size_of_the_names() {
    let slides = [
        (8, "Calibri", 2.54),
        (10, "Calibri", 3.17),
        (18, "Calibri", 5.71),
        (32, "Calibri", 10.15),
        (10, "Arial", 3.02),
        (24, "Arial", 7.24),
        (18, "Verdana", 6.03),
        (18, "Times New Roman", 5.35),
        (18, "Malgun Gothic", 6.53),
        (18, "Consolas", 5.52),
    ];
    let near = |(inside, outside): (f64, f64), read: (f64, f64)| {
        (inside / PX - read.0).abs() <= TOLERANCE && (outside / PX - read.1).abs() <= TOLERANCE
    };
    for (size, face, read) in slides {
        let text = text_of(size, face);
        let drawn = text.major_marks(TickMark::Out);
        assert!(
            near(drawn, (0.0, read)),
            "{size} pt {face}: {drawn:?} px, PowerPoint {read}"
        );
    }
    let text = text_of(18, "Calibri");
    assert!(near(text.major_marks(TickMark::In), (5.71, 0.0)));
    assert!(near(text.major_marks(TickMark::Cross), (5.71, 5.71)));
    assert!(near(text.minor_marks(TickMark::Out), (0.0, 4.29)));
    assert!(near(text.minor_marks(TickMark::Cross), (4.29, 4.29)));
    assert!(near(text.minor_marks(TickMark::None), (0.0, 0.0)));
}
