//! The line, stock, area, bar, column and scatter charts of `testing/powerpoint-probes/chart-drawing`,
//! drawn again from what each slide states, against what PowerPoint drew of it, part by part in the order the
//! parts stand in.

use crate::chart::rig::against::every_slide;

mod errors;
mod layers;
mod parts;
mod scatters;
mod ties;

const ADVANCES: &str =
    include_str!("../../../../../testing/powerpoint-probes/chart-drawing/advances.json");

#[test]
fn the_parts_of_every_chart_of_categories_stand_as_powerpoint_drew_them() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/layers.json");
    every_slide(readings, ADVANCES, layers::chart_part);
}

#[test]
fn the_parts_of_every_scatter_chart_stand_as_powerpoint_drew_them() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/scatters.json");
    every_slide(readings, ADVANCES, scatters::chart_part);
}

#[test]
fn what_stands_between_two_lines_of_the_grid_takes_the_one_powerpoint_drew_it_on() {
    let readings = include_str!("../../../../../testing/powerpoint-probes/chart-drawing/ties.json");
    every_slide(readings, ADVANCES, ties::chart_part);
}

#[test]
fn error_bars_reach_as_far_as_powerpoint_drew_them() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/errors.json");
    every_slide(readings, ADVANCES, errors::chart_part);
}
