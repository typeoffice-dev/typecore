//! The charts of `ties.json`, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{Axes, NO_MARKER, categories, chart_space, filled, lined, numbers, series};
use crate::chart::rig::parts::text;

const VALUES: [f64; 4] = [32.0, 24.0, 16.0, 8.0];
const RGB: &str = "4472C4";

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let kind = text(&slide["kind"]);
    let kind = kind.strip_prefix("ties ").expect("a chart of ties");
    let data = categories() + &numbers("val", &VALUES.map(Some));
    let ids = r#"<c:axId val="1"/><c:axId val="2"/>"#;
    let plot = if kind == "lines" {
        let look = lined(RGB, 2.25) + NO_MARKER;
        let series = series(0, "S1", &look, &(data + r#"<c:smooth val="0"/>"#));
        format!(
            r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{series}<c:marker val="1"/>{ids}</c:lineChart>"#
        )
    } else {
        let look = filled(RGB) + r#"<c:invertIfNegative val="0"/>"#;
        let series = series(0, "S1", &look, &data);
        let way = if kind == "bars" { "bar" } else { "col" };
        format!(
            r#"<c:barChart><c:barDir val="{way}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{series}<c:gapWidth val="100"/>{ids}</c:barChart>"#
        )
    };
    let axes = Axes {
        lying: kind == "bars",
        ..Axes::to(40.0)
    };
    let grid = lined("7F7F7F", 0.75);
    let grid = format!("<c:majorGridlines>{grid}</c:majorGridlines><c:numFmt");
    let axes = axes
        .first()
        .replace("<c:numFmt", &grid)
        .replace("</c:valAx>", r#"<c:majorUnit val="8"/></c:valAx>"#);
    chart_space(slide, &plot, &axes)
}
