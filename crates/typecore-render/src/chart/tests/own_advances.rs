//! The letters of a chart's text advance by their face's own widths on 200ths of a point
//! ([`TEXT_GRID`]): how far apart they stand, and where what they take the room of stands. The text is
//! measured by the measurer a page's charts are, in Carlito, whose letters and lines are as wide and as
//! high as Calibri's, and compared with PowerPoint 16.114 for Mac's PDF of the same charts.
//!
//! [`TEXT_GRID`]: crate::chart::text::TEXT_GRID

use typecore_draw::Item;

use crate::chart::common::pt_px;
use crate::chart::frame::chart_items;
use crate::chart::layout::chart_layout;
use crate::chart::rig::Rig;
use crate::chart::rig::parts::points;

const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

/// How far a place may stand from the page's, pt: the eighths of a point the text of a shape stands on lie
/// farther from the 200ths than this at every place below but the first letters'.
const WITHIN: f64 = 0.005;

/// A series named `name` of `values` in the categories `names`.
fn series(at: usize, name: &str, names: &[&str], values: &[f64]) -> String {
    format!(
        r#"<c:ser><c:idx val="{at}"/><c:order val="{at}"/><c:tx><c:v>{name}</c:v></c:tx><c:cat><c:strLit>{}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode>{}</c:numLit></c:val></c:ser>"#,
        points(names),
        points(values),
    )
}

/// A chart of columns without a title or a legend: `series`, its `labels`, and a value axis that ends as
/// `scaling` states.
fn columns(series: &str, labels: &str, scaling: &str) -> String {
    format!(
        concat!(
            r#"<c:chartSpace {ns}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>"#,
            r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{series}{labels}<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>"#,
            r#"<c:catAx><c:axId val="1"/><c:scaling/><c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/></c:catAx>"#,
            r#"<c:valAx><c:axId val="2"/><c:scaling>{scaling}</c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>"#,
            r#"</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        ),
        ns = NS,
        series = series,
        labels = labels,
        scaling = scaling,
    )
}

/// Where the letters of the first run of `items` that says `text` start from the first of them, pt.
fn letters(items: &[Item], text: &str) -> Option<Vec<f64>> {
    items.iter().find_map(|item| match item {
        Item::Glyphs(run) if run.text() == text => {
            let glyphs = run.glyphs();
            Some(
                glyphs
                    .iter()
                    .map(|g| (g.x - glyphs[0].x) / pt_px(1.0))
                    .collect(),
            )
        }
        Item::Group(group) => letters(&group.items, text),
        _ => None,
    })
}

#[test]
fn the_letters_of_a_label_stand_apart_by_their_own_widths() {
    let quarters = ["Q1", "Q2", "Q3", "Q4"];
    let both = series(0, "Product A", &quarters, &[12.0, 19.0, 14.0, 22.0])
        + &series(1, "Product B", &quarters, &[8.0, 15.0, 21.0, 17.0]);
    let labels = r#"<c:dLbls><c:showVal val="1"/><c:showCatName val="1"/><c:showSerName val="1"/></c:dLbls>"#;
    let space = Rig::chart_space(&columns(&both, labels, ""));
    let rig = Rig::default();
    let data = rig.read(&space);
    let items = rig.with_calibri(&data, |chart| {
        chart_items(chart, pt_px(648.0), pt_px(309.6)).expect("a chart")
    });
    let product = [
        0.0, 5.165, 8.65, 13.925, 19.18, 24.435, 28.665, 32.015, 34.275,
    ];
    for (text, rest) in [
        (
            "Product A, Q1, 12",
            [40.06, 42.555, 44.815, 51.545, 56.615, 59.11, 61.37, 66.44],
        ),
        (
            "Product B, Q2, 15",
            [39.715, 42.21, 44.47, 51.2, 56.27, 58.765, 61.025, 66.095],
        ),
    ] {
        let drawn = letters(&items, text).expect("a label");
        let page = product.into_iter().chain(rest);
        assert_eq!(drawn.len(), text.len(), "{text}");
        for (at, (own, page)) in drawn.iter().zip(page).enumerate() {
            assert!(
                (own - page).abs() < WITHIN,
                "{text}, letter {at}: {own} pt, PowerPoint {page}"
            );
        }
    }
}

#[test]
fn a_plot_area_stands_beside_labels_as_wide_as_their_letters() {
    let names = ["A", "B", "C"];
    let both = series(0, "S1", &names, &[30.0, 42.0, 18.0])
        + &series(1, "S2", &names, &[36.0, 48.0, 24.0]);
    let scaling = r#"<c:max val="60"/><c:min val="0"/>"#;
    let space = Rig::chart_space(&columns(&both, "", scaling));
    let rig = Rig::default();
    let data = rig.read(&space);
    let plot = rig.with_calibri(&data, |chart| {
        chart_layout(chart, pt_px(660.0), pt_px(345.0))
            .expect("a layout")
            .plot
    });
    let edges = [plot.x, plot.y, plot.x + plot.w, plot.y + plot.h].map(|px| px / pt_px(1.0));
    let page = [25.916, 11.1025, 649.0, 319.948];
    for (own, page) in edges.iter().zip(page) {
        assert!(
            (own - page).abs() < WITHIN,
            "{edges:?} pt, PowerPoint {page}"
        );
    }
}
