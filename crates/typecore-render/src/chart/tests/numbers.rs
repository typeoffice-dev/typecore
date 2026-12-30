//! The numbers of a chart as PowerPoint 16.114 for Mac wrote them, in every place a chart writes them in
//! (`testing/powerpoint-probes/number-formats`).

use typecore_draw::Item;

use crate::chart::rig::words::every_chart;
use crate::chart::rig::{Rig, settled};
use crate::ui_language::UiLanguage;

/// What the chart part `part` draws in a frame of `size` px in the language and the region the readings were taken in.
fn draw(part: &str, (w, h): (f64, f64)) -> Vec<Item> {
    let rig = Rig::default().in_language(UiLanguage::Korean);
    let space = Rig::chart_space(part);
    let mut data = rig.read(&space);
    data.language = Some("ko-KR".to_owned());
    settled(&mut data);
    rig.draw_text(&data, w, h)
}

/// Whether the names of an axis are written in more letters than the side of the plot has room for: the longest is cut a
/// point sooner than PowerPoint cut it.
fn has_a_name_as_wide_as_its_room(part: &str) -> bool {
    part.contains(r#"formatCode="General\%""#) && part.contains(r#"<c:barDir val="bar"/>"#)
}

/// Whether a chart is a surface: PowerPoint's legend names its bands by the code of the value axis, `2.0a-4.0a`, and ours
/// its series.
fn is_a_surface(part: &str) -> bool {
    part.contains("<c:surfaceChart>")
}

/// Whether a share of variance is written to its last digits, which are what the sums behind it leave there:
/// PowerPoint's came to 1.0000000000596 where the points stand on their line.
fn writes_the_last_digits(part: &str) -> bool {
    part.contains("<c:trendline>") && part.contains(".0000000000")
}

/// Whether the labels of a chart are wider than its frame, and the page gives the ends of the outer ones to its
/// neighbours.
fn reaches_past_its_frame(part: &str) -> bool {
    let share = part.contains(r#"type="PERCENTAGE""#);
    share && (part.contains("<c:barChart>") || part.contains(r#"formatCode="0.000%""#))
}

/// Whether a typed text of a point stands in a box too narrow for it, where PowerPoint breaks it within a word and
/// cuts it.
fn is_cut_within_a_word(part: &str) -> bool {
    part.contains(r#"type="VALUE""#) && part.contains("0.000\"p\"")
}

#[test]
fn an_axis_writes_its_numbers_as_powerpoint_did() {
    let decks = ["axes", "axes-general", "bands"];
    every_chart(&decks, draw, |part| {
        has_a_name_as_wide_as_its_room(part) || is_a_surface(part)
    });
}

#[test]
fn tables_equations_and_labels_write_their_numbers_as_powerpoint_did() {
    every_chart(&["places"], draw, |part| {
        writes_the_last_digits(part) || reaches_past_its_frame(part)
    });
}

#[test]
fn a_label_is_in_the_colour_of_its_number_as_powerpoint_drew_it() {
    every_chart(&["places-coloured"], draw, writes_the_last_digits);
}

#[test]
fn the_label_of_a_single_point_is_written_as_powerpoint_did() {
    every_chart(&["own-labels"], draw, is_cut_within_a_word);
}
