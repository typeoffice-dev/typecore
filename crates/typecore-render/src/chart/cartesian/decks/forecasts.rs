//! The charts of `forecasts.json`, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{ErrorBars, NO_MARKER, amount, chart_space, lined, numbers, series, trendline};
use crate::chart::rig::parts::{stated, states, text};

/// The days of the points, by what the axis counts, as a sheet counts them from 1900.
const DAYS: [f64; 4] = [45292.0, 45293.0, 45294.0, 45296.0];
const MONTHS: [f64; 4] = [45292.0, 45323.0, 45352.0, 45413.0];
const VALUES: [f64; 4] = [18.0, 24.0, 21.0, 30.0];
const IDS: &str = r#"<c:axId val="1"/><c:axId val="2"/>"#;

/// The dates of the points, written as a day and a month.
fn dates(days: [f64; 4]) -> String {
    let held = numbers("cat", &days.map(Some));
    held.replace("General", r"d\ mmm")
}

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let (states, kind) = (states(slide), text(&slide["kind"]));
    let has = |state: &str| states.contains(&state);
    let unit = kind.strip_prefix("forecast ").expect("a line over dates");
    let trend = if has("trend") {
        trendline(&states)
    } else {
        String::new()
    };
    let amounts = ["fixedVal", "percentage", "stdDev"];
    let errors = amounts
        .into_iter()
        .find_map(|kind| Some((kind, stated(&states, &format!("{kind} "))?)));
    let errors = errors.map_or_else(String::new, |(kind, value)| {
        let bars = ErrorBars {
            way: Some("x"),
            side: "both",
            kind,
            ended: false,
            amounts: amount(value),
            look: lined("00B0F0", 1.5),
        };
        bars.xml()
    });
    let days = if unit == "days" { DAYS } else { MONTHS };
    let data = dates(days) + &numbers("val", &VALUES.map(Some));
    let grouped = |grouping: &str, parts: &str, more: &str| {
        let own = series(0, "S1", &format!("{parts}{trend}{errors}"), &data);
        format!(r#"<c:grouping val="{grouping}"/><c:varyColors val="0"/>{own}{more}{IDS}"#)
    };
    let plot = if has("columns") {
        let parts = r#"<c:invertIfNegative val="0"/>"#;
        let held = grouped("clustered", parts, r#"<c:gapWidth val="50"/>"#);
        format!(r#"<c:barChart><c:barDir val="col"/>{held}</c:barChart>"#)
    } else {
        let parts = lined("4472C4", 2.25) + NO_MARKER;
        let held = grouped("standard", &parts, r#"<c:marker val="1"/>"#);
        format!("<c:lineChart>{held}</c:lineChart>")
    };
    let base = if has("automatic") {
        String::new()
    } else {
        format!(r#"<c:baseTimeUnit val="{unit}"/>"#)
    };
    let on = if has("on ticks") { "midCat" } else { "between" };
    let marks =
        r#"<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>"#;
    let axes = format!(
        r#"<c:dateAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:numFmt formatCode="d\ mmm" sourceLinked="1"/>{marks}<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblOffset val="100"/>{base}</c:dateAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/>{marks}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="{on}"/></c:valAx>"#
    );
    chart_space(slide, &plot, &axes)
}
