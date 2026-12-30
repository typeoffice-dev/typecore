//! The line, stock, area, bar, column, scatter and bubble charts of `testing/powerpoint-probes/chart-drawing`,
//! drawn again from what each slide states, against what PowerPoint drew of it, part by part in the order the
//! parts stand in.

use serde_json::Value;

use crate::chart::rig::against::{Compared, every_slide, every_slide_by};
use crate::chart::rig::parts::states;

mod bubbles;
mod dates;
mod errors;
mod forecasts;
mod layers;
mod pairs;
mod parts;
mod scales;
mod scatters;
mod tiers;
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
fn every_bubble_is_as_large_as_powerpoint_drew_it() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/bubbles.json");
    every_slide(readings, ADVANCES, bubbles::chart_part);
}

#[test]
fn an_automatic_axis_is_divided_as_powerpoint_divided_it() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/scales.json");
    // The data table takes its own room under the plot; the axis over it is divided as if it took none.
    let compared = |slide: &Value| match states(slide).contains(&"table") {
        true => Compared::Numbers,
        false => Compared::Whole,
    };
    every_slide_by(readings, ADVANCES, scales::chart_part, compared);
}

#[test]
fn dates_and_numbers_stand_and_are_written_as_powerpoint_drew_them() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/dates.json");
    // Of a data table and a pie these slides are there for what the names say, not for where they stand.
    let compared = |slide: &Value| {
        let pie = slide["kind"] == "dated pie";
        match pie || states(slide).contains(&"table") {
            true => Compared::Texts,
            false => Compared::Whole,
        }
    };
    every_slide_by(readings, ADVANCES, dates::chart_part, compared);
}

#[test]
fn a_line_runs_past_its_dates_as_far_as_powerpoint_drew_it() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/forecasts.json");
    every_slide(readings, ADVANCES, forecasts::chart_part);
}

#[test]
fn error_bars_reach_as_far_as_powerpoint_drew_them() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/errors.json");
    every_slide(readings, ADVANCES, errors::chart_part);
}

#[test]
fn the_axes_of_a_second_pair_stand_where_powerpoint_drew_them() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/pairs.json");
    every_slide(readings, ADVANCES, pairs::chart_part);
}

#[test]
fn the_levels_of_categories_stand_as_powerpoint_drew_them() {
    let readings =
        include_str!("../../../../../testing/powerpoint-probes/chart-drawing/tiers.json");
    // Of names on one line for all levels, one of a group that starts in the first of two outer levels only stood
    // 8.4 pt further out than its widest line reaches; how far is not known from that one slide.
    let compared = |slide: &Value| {
        let states = states(slide);
        match states.contains(&"flat") && states.contains(&"three") {
            true => Compared::Numbers,
            false => Compared::Whole,
        }
    };
    every_slide_by(readings, ADVANCES, tiers::chart_part, compared);
}
