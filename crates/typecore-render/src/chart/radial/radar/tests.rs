//! The radar charts of `testing/powerpoint-probes/chart-drawing`, laid out and drawn again from what each
//! slide states, against what PowerPoint drew of it.

use crate::chart::rig::against::every_slide;

mod deck;

const READINGS: &str =
    include_str!("../../../../../../testing/powerpoint-probes/chart-drawing/radars.json");
const ADVANCES: &str =
    include_str!("../../../../../../testing/powerpoint-probes/chart-drawing/advances.json");

#[test]
fn every_radar_chart_is_drawn_as_powerpoint_drew_it() {
    every_slide(READINGS, ADVANCES, deck::chart_part);
}
