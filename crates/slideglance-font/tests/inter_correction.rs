//! The requests that move when `Inter`'s row is corrected.
//!
//! `Inter`'s x-height and average advance were `Inter Display`'s, and a
//! wrong number in this catalogue is not inert: it decides which face a
//! deck's Latin is set in when the requested one is absent. The two arms
//! below differ in those two numbers and in nothing else, so what
//! changes between them is what the correction did.
//!
//! The rows are asserted rather than printed because the numbers are
//! what a reader of the commit is told, and a figure nothing re-runs is
//! a figure that rots.

use slideglance_font::font_metric::script_of_family;
use slideglance_font::{FontMetricVector, known_metric_fonts, metric_distance, metric_for_family};

/// `Inter`'s row before the correction: `Inter Display`'s x-height and
/// an average advance to match.
const BEFORE: (f32, f32) = (0.521, 0.530);

/// `Inter-Regular.ttf` of the Inter 4.1 release, read through
/// `FontMetricVector::from_face`.
const AFTER: (f32, f32) = (0.546, 0.544);

/// The catalogue with `Inter`'s two numbers set to `inter`.
fn catalogue(inter: (f32, f32)) -> Vec<(&'static str, FontMetricVector)> {
    let mut rows: Vec<(&'static str, FontMetricVector)> = known_metric_fonts()
        .map(|(name, vector)| {
            let mut vector = *vector;
            if name == "Inter" {
                vector.x_height_ratio = inter.0;
                vector.avg_advance_ratio = inter.1;
            }
            (name, vector)
        })
        .collect();
    // The renderer sorts by distance and then by name; sorting the pool
    // by name first makes the second key do the same work here.
    rows.sort_by_key(|(name, _)| *name);
    rows
}

/// The face `family` would be set in, chosen among the faces cut for
/// its own script.
fn nearest(rows: &[(&'static str, FontMetricVector)], family: &str) -> Option<&'static str> {
    let target = rows
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(family))
        .map(|(_, vector)| *vector)?;
    let script = script_of_family(family)?;
    let mut best: Option<(&'static str, f32)> = None;
    for (name, vector) in rows {
        if name.eq_ignore_ascii_case(family) || script_of_family(name) != Some(script) {
            continue;
        }
        let distance = metric_distance(&target, vector);
        if best.is_none_or(|(_, current)| distance < current) {
            best = Some((name, distance));
        }
    }
    best.map(|(name, _)| name)
}

/// Four of the catalogue's requests change the face they would be set
/// in, and these are the four. `nearest` filters by script and not by
/// letterform, so a serif or a monospace can be the nearest here where
/// the renderer's pool (`metric_siblings_of`) would not offer it.
#[test]
fn the_correction_moves_four_requests() {
    let before = catalogue(BEFORE);
    let after = catalogue(AFTER);
    let moved: Vec<(&str, &str, &str)> = before
        .iter()
        .filter_map(|(family, _)| {
            let was = nearest(&before, family)?;
            let now = nearest(&after, family)?;
            (was != now).then_some((*family, was, now))
        })
        .collect();
    assert_eq!(
        moved,
        vec![
            ("DejaVu Sans", "JetBrains Mono", "Inter"),
            ("Inter", "Raleway", "Merriweather"),
            ("Merriweather", "JetBrains Mono", "Inter"),
            ("Raleway", "Inter", "Rubik"),
        ],
    );
}

/// The catalogue's own numbers are the corrected ones, so the arm the
/// test calls `AFTER` is the one that ships.
#[test]
fn the_catalogue_holds_the_corrected_numbers() {
    let inter = metric_for_family("Inter").expect("Inter in catalogue");
    assert!((inter.x_height_ratio - AFTER.0).abs() < 1e-6);
    assert!((inter.avg_advance_ratio - AFTER.1).abs() < 1e-6);
    let display = metric_for_family("Inter Display").expect("Inter Display in catalogue");
    // The x-height that was in Inter's row is Inter Display's.
    assert!((display.x_height_ratio - BEFORE.0).abs() < 0.006);
}
