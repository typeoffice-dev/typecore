//! What a document can ask of an extended chart drawing is bounded: a chart that states very
//! many points, categories, levels or per-point properties is drawn less, in time that does
//! not grow with the product of those counts, and never panics (SlideGlance 1's chartex
//! `limits.rs`).

use std::time::{Duration, Instant};

use typecore_draw::Item;

use super::{Rig, data_of, plot, space};
use crate::chart::chartex::{MAX_BARS, MAX_DOTS, MAX_LEAVES};
use crate::chart::rig::paths;
use crate::test_support::drawn::runs;
use crate::text::PAGE_CHARACTERS;

/// A bound on a whole draw that the unbounded passes miss by orders of magnitude (they
/// take minutes), generous enough for a loaded machine.
const BUDGET: Duration = Duration::from_secs(10);

fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("c{i}")).collect()
}

fn values(n: usize) -> Vec<f64> {
    (0..n).map(|i| 1.0 + (i % 97) as f64).collect()
}

/// Every point stating its own properties, which a draw that looked each point's up in
/// the list would pay for once per point.
fn data_points(n: usize) -> String {
    (0..n)
        .map(|i| format!(r#"<cx:dataPt idx="{i}"/>"#))
        .collect()
}

/// What a series of `layout` over `levels` and `values` draws, stating `inner` (its data
/// points and layout properties) after its data id; asserted drawn in the budget.
fn drawn(layout: &str, levels: &[Vec<String>], values: &[f64], inner: &str) -> Vec<Item> {
    let rig = Rig::default();
    let space = space(&data_of(levels, values), &plot(layout, inner, ""), "");
    let data = rig.read(&space);
    let start = Instant::now();
    let items = rig.draw(&data, (576.0, 384.0));
    let elapsed = start.elapsed();
    assert!(elapsed < BUDGET, "drawn in {elapsed:?}");
    items
}

/// How many filled paths `items` draw.
fn filled(items: &[Item]) -> usize {
    paths(items).iter().filter(|d| d.fill.is_some()).count()
}

#[test]
fn a_hierarchy_of_very_many_levels_is_drawn_to_the_cap() {
    for layout in ["treemap", "sunburst"] {
        let levels: Vec<Vec<String>> = (0..50_000).map(|d| vec![format!("l{d}")]).collect();
        let items = drawn(layout, &levels, &[5.0], "");
        assert!(
            paths(&items).len() < 100,
            "{layout}: {}",
            paths(&items).len()
        );
    }
}

#[test]
fn a_hierarchy_of_very_many_leaves_is_drawn_to_the_cap() {
    let n = 100_000;
    let points = data_points(n);
    for layout in ["treemap", "sunburst"] {
        let items = drawn(layout, &[names(n)], &values(n), &points);
        assert!(
            filled(&items) <= MAX_LEAVES + 2,
            "{layout}: {}",
            filled(&items)
        );
    }
}

#[test]
fn a_waterfall_of_very_many_points_is_drawn_to_the_cap() {
    let n = 100_000;
    let subtotals: String = (0..n)
        .step_by(2)
        .map(|i| format!(r#"<cx:idx val="{i}"/>"#))
        .collect();
    let inner = format!(
        "{}<cx:layoutPr><cx:subtotals>{subtotals}</cx:subtotals></cx:layoutPr>",
        data_points(n)
    );
    let items = drawn("waterfall", &[names(n)], &values(n), &inner);
    assert!(filled(&items) <= MAX_BARS + 4, "{}", filled(&items));
}

#[test]
fn a_funnel_of_very_many_stages_is_drawn_to_the_cap() {
    let n = 100_000;
    let items = drawn("funnel", &[names(n)], &values(n), &data_points(n));
    assert!(filled(&items) <= MAX_BARS + 4, "{}", filled(&items));
}

#[test]
fn aggregated_categories_of_every_kind_are_drawn_to_the_cap() {
    let n = 100_000;
    let items = drawn(
        "clusteredColumn",
        &[names(n)],
        &values(n),
        "<cx:layoutPr><cx:aggregation/></cx:layoutPr>",
    );
    assert!(filled(&items) <= MAX_BARS + 4, "{}", filled(&items));
}

#[test]
fn a_box_and_whisker_of_very_many_categories_is_drawn_to_the_cap() {
    let n = 100_000;
    let items = drawn("boxWhisker", &[names(n)], &values(n), "");
    let boxes = paths(&items)
        .iter()
        .filter(|d| d.fill.is_some() && !d.curved)
        .count();
    assert!(boxes <= MAX_BARS + 4, "{boxes}");
}

#[test]
fn the_dots_of_a_box_and_whisker_are_capped() {
    let n = 100_000;
    // One category holding every point, each point an inner point.
    let items = drawn(
        "boxWhisker",
        &[vec!["all".to_owned(); n]],
        &values(n),
        r#"<cx:layoutPr><cx:visibility nonoutliers="1"/></cx:layoutPr>"#,
    );
    let dots = paths(&items).iter().filter(|d| d.curved).count();
    assert!(dots <= MAX_DOTS, "{dots}");
    assert!(dots > 0, "the inner points are drawn");
}

/// A series' name stands in the label of every point, so the labels end where the characters
/// of the page do, and none is measured past them.
#[test]
fn labels_naming_their_series_end_with_the_characters_of_the_page() {
    let n = 2_000;
    let name = "n".repeat(1_000);
    let named = concat!(
        r#"<cx:dataLabels><cx:visibility seriesName="1" value="1"/></cx:dataLabels>"#,
        r#"<cx:dataId val="0"/>"#
    );
    let inner = format!("<cx:tx><cx:txData><cx:v>{name}</cx:v></cx:txData></cx:tx>");
    let plot =
        plot("waterfall", &inner, "").replace(r#"<cx:dataLabels/><cx:dataId val="0"/>"#, named);
    let rig = Rig::default();
    let space = space(&data_of(&[names(n)], &values(n)), &plot, "");
    let items = rig.draw_text(&rig.read(&space), (576.0, 384.0));
    let drawn: usize = runs(&items).iter().map(|run| run.text.len()).sum();
    let page = usize::try_from(PAGE_CHARACTERS).expect("a count");
    assert!((page / 2..=page).contains(&drawn), "{drawn}");
}
