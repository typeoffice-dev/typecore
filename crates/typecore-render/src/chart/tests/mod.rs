//! Whole charts drawn by the rig: SlideGlance 1's chart renderer tests, their SVG
//! assertions read off the display list's paths and glyph runs.

use typecore_model::chart::{ChartAxis, ChartSeries};

use crate::chart::rig::series;

mod axis_text;
mod basics;
mod boxes;
mod cartesian;
mod category_axis;
mod common;
mod decorations;
mod faces;
mod fills;
mod flags;
mod grouping;
mod kinds;
mod label_ranges;
mod labels;
mod limits;
mod lines;
mod marks;
mod numbers;
mod order;
mod own_advances;
mod own_points;
mod radial;
mod scatter_labels;
mod series_marks;
mod stock;
mod style;
mod theme;
mod theme_readers;
mod units;
mod varying;
mod visibility;

/// How far, px, a major and a minor tick mark run under the rig's 10 pt names, a third and a quarter
/// of their ascent.
const MAJOR_MARK: f64 = 4.16;
const MINOR_MARK: f64 = 3.12;

/// A series of `values` in `colour` named `name`.
fn named<'a>(name: &str, values: &[f64], colour: &str) -> ChartSeries<'a> {
    let mut s = series(values, colour);
    s.name = Some(name.to_owned());
    s
}

/// An axis that states `delete val="0"`, so it is drawn.
fn shown_axis<'a>() -> ChartAxis<'a> {
    ChartAxis {
        delete: Some(false),
        ..ChartAxis::default()
    }
}
