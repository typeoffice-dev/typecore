//! The extended chart rows the coverage join moved to not drawn: a column's label showing the
//! series' name, a legend over the plot, and a Pareto line's owner, as PowerPoint 16.114 for
//! Mac drew them (`testing/powerpoint-probes/chart-3d`, `g0-chartex`).

use super::Rig;
use super::readings::{TICK_LABELS, VALUE_AXIS, VALUES, columns, data, draw_text};
use crate::chart::rig::{filled, runs};

fn labelled(series_name: &str) -> String {
    let labels = format!(
        r#"<cx:tx><cx:txData><cx:v>Series</cx:v></cx:txData></cx:tx><cx:dataLabels pos="outEnd"><cx:visibility seriesName="{series_name}" categoryName="0" value="1"/></cx:dataLabels>"#
    );
    columns(("", &labels), TICK_LABELS, VALUE_AXIS)
}

/// Slides 1 and 2: a column's label reads `Series, 10` under `seriesName="1"`, `10` under `"0"`.
#[test]
fn a_label_shows_the_series_name_when_asked() {
    let rig = Rig::default();
    let texts = |name: &str| -> Vec<String> {
        runs(&draw_text(&rig, VALUES, &labelled(name)))
            .into_iter()
            .map(|r| r.text)
            .collect()
    };
    let with = texts("1").concat();
    assert!(with.contains("Series, 10"), "{with}");
    let without = texts("0").concat();
    assert!(!without.contains("Series"), "{without}");
}

/// Slides 3 and 4: a legend at the right over the plot leaves the columns the whole width;
/// beside it, the columns give it room.
#[test]
fn a_legend_over_the_plot_takes_no_room() {
    let rig = Rig::default();
    let right_edge = |overlay: &str| -> f64 {
        let chart = columns(("", ""), TICK_LABELS, VALUE_AXIS)
            + &format!(r#"<cx:legend pos="r" align="ctr" overlay="{overlay}"/>"#);
        let space = super::space(&data(VALUES), &chart, "");
        filled(
            &rig.draw(&rig.read(&space), super::readings::FRAME),
            "4472C4",
        )
        .iter()
        .filter(|d| d.bounds.height > 20.0)
        .map(|d| d.bounds.x + d.bounds.width)
        .fold(f64::NEG_INFINITY, f64::max)
    };
    let (beside, over) = (right_edge("0"), right_edge("1"));
    assert!(over > beside + 20.0, "{beside} {over}");
}

/// A Pareto chart draws the columns of the series its line's `@ownerIdx` names: with two
/// column series, `ownerIdx="1"` draws the second one's values, the first one's by default.
#[test]
fn a_pareto_line_draws_its_owners_columns() {
    let rig = Rig::default();
    let second = data([5.0, 60.0, 5.0, 5.0, 5.0]).replace(r#"id="0""#, r#"id="1""#);
    let heights = |owner: &str| -> Vec<f64> {
        let chart = format!(
            concat!(
                r#"<cx:plotArea><cx:plotAreaRegion>"#,
                r#"<cx:series layoutId="clusteredColumn"><cx:dataId val="0"/><cx:layoutPr><cx:aggregation/></cx:layoutPr></cx:series>"#,
                r#"<cx:series layoutId="clusteredColumn"><cx:dataId val="1"/><cx:layoutPr><cx:aggregation/></cx:layoutPr></cx:series>"#,
                r#"<cx:series layoutId="paretoLine"{}><cx:dataId val="0"/><cx:axisId>2</cx:axisId></cx:series>"#,
                r#"</cx:plotAreaRegion><cx:axis id="0"><cx:catScaling gapWidth="0"/>{}</cx:axis>"#,
                r#"<cx:axis id="1"><cx:valScaling/>{}</cx:axis>"#,
                r#"<cx:axis id="2"><cx:valScaling max="1" min="0"/>{}</cx:axis></cx:plotArea>"#,
            ),
            owner, TICK_LABELS, VALUE_AXIS, TICK_LABELS
        );
        let space = super::space(&(data(VALUES) + &second), &chart, "");
        let mut h: Vec<f64> = filled(
            &rig.draw(&rig.read(&space), super::readings::FRAME),
            "4472C4",
        )
        .iter()
        .map(|d| d.bounds.height)
        .collect();
        h.sort_by(f64::total_cmp);
        h
    };
    let first = heights("");
    let owned = heights(r#" ownerIdx="1""#);
    // The second series' one tall column stands twelve times its others; the first's do not.
    let ratio = |h: &[f64]| h.last().copied().unwrap_or(0.0) / h.first().copied().unwrap_or(1.0);
    assert!(ratio(&owned) > 10.0, "{owned:?}");
    assert!(ratio(&first) < 5.0, "{first:?}");
}
