//! Whole charts drawn by the rig: SlideGlance 1's chart renderer tests, their SVG
//! assertions read off the display list's paths and glyph runs.

use typecore_model::chart::{ChartAxis, ChartSeries};

use crate::chart::rig::series;

mod basics;
mod boxes;
mod cartesian;
mod category_axis;
mod common;
mod decorations;
mod faces;
mod flags;
mod grouping;
mod kinds;
mod label_ranges;
mod labels;
mod lines;
mod marks;
mod order;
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
