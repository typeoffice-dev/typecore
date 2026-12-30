//! The charts of `layers.json`, as `make_deck.py` writes them.

use serde_json::Value;

use super::parts::{
    Axes, Crossing, Drawn, ErrorBars, NO_LINE, NO_MARKER, TITLE, amount, categories, chart_space,
    filled, labels, lined, marker, numbers, series, trendline,
};
use crate::chart::rig::parts::{solid, stated, states, stroke, text};

/// The colour and the values of a series.
type Series = (&'static str, [f64; 4]);

const LINES: [Series; 3] = [
    ("4472C4", [30.0, 12.0, 28.0, 16.0]),
    ("70AD47", [20.0, 22.0, 18.0, 24.0]),
    ("ED7D31", [14.0, 26.0, 10.0, 32.0]),
];
const STOCK: [Series; 4] = [
    ("4472C4", [20.0, 26.0, 16.0, 30.0]),
    ("70AD47", [32.0, 34.0, 28.0, 36.0]),
    ("FFC000", [10.0, 12.0, 8.0, 16.0]),
    ("ED7D31", [27.0, 18.0, 24.0, 20.0]),
];
/// The values of columns lower than their labels, and of some that are higher; on both sides of the axis; and in
/// a stack.
const SHORT: [[f64; 4]; 3] = [
    [0.0, 1.0, 2.0, 3.0],
    [3.5, 4.0, 5.0, 6.0],
    [8.0, 7.0, 4.5, 2.5],
];
const SHORT_SIGNED: [[f64; 4]; 3] = [
    [-1.0, -2.0, -4.0, -6.0],
    [1.0, 2.0, 4.0, 6.0],
    [0.0, -3.0, -8.0, -12.0],
];
const SHORT_STACKED: [[f64; 4]; 3] = [
    [2.0, 3.0, 1.0, 5.0],
    [1.0, 2.0, 8.0, 3.0],
    [6.0, 2.0, 1.0, 4.0],
];
const NAMES: [&str; 4] = ["Open", "High", "Low", "Close"];
/// The series of the columns or the area under a line chart.
const UNDER: Series = ("D9D9D9", [8.0, 38.0, 20.0, 12.0]);
/// The colours of the error bars where every series has its own.
const EVERY: [&str; 4] = ["0070C0", "00B0F0", "002060", "33CCCC"];
/// The colours of a chart over the second pair of axes, by those of the same part over the first.
const SECOND: [(&str, &str); 12] = [
    ("4472C4", "FFC000"),
    ("70AD47", "7F6000"),
    ("ED7D31", "996633"),
    ("7030A0", "C09000"),
    ("000000", "804000"),
    ("BDD7EE", "FFF2CC"),
    ("F8CBAD", "D9D2E9"),
    ("1F4E79", "806000"),
    ("843C0C", "351C75"),
    ("0070C0", "C00000"),
    ("00B0F0", "FF66CC"),
    ("002060", "990033"),
];

/// What the parts of a chart of one kind are written from.
struct Chart<'a> {
    kind: &'a str,
    states: Vec<&'a str>,
    /// What its values are multiplied by.
    times: f64,
}

impl Chart<'_> {
    fn has(&self, state: &str) -> bool {
        self.states.contains(&state)
    }

    /// Whether the series numbered `i` draws its line.
    fn lines(&self, i: usize) -> bool {
        match self.kind {
            "stock" => self.has("lines"),
            "bare lines" => false,
            "one bare line" => i != 1,
            _ => true,
        }
    }

    /// The element its series stand in, without its `Chart`.
    fn element(&self) -> &'static str {
        match self.kind {
            "stock" => "stock",
            "areas" | "stacked areas" => "area",
            "columns" | "stacked columns" | "bars" => "bar",
            _ => "line",
        }
    }

    fn errors(&self, i: usize) -> String {
        let every = self.has("every");
        if !self.has("errors") || (i != 1 && !every) {
            return String::new();
        }
        let rgb = if every { EVERY[i] } else { "00B0F0" };
        let look = match stated(&self.states, "errors ") {
            Some("unstated") => String::new(),
            Some(width) => lined(rgb, width.parse().expect("a width")),
            None => lined(rgb, 3.0),
        };
        let bars = ErrorBars {
            way: (self.element() != "bar").then_some("y"),
            side: "both",
            kind: "fixedVal",
            ended: self.has("caps"),
            amounts: amount(5),
            look,
        };
        bars.xml()
    }

    /// The values of the series numbered `i`, which are `own` where the columns are no shorter ones.
    fn values(&self, i: usize, own: [f64; 4]) -> [f64; 4] {
        if self.has("short") {
            let short = if self.has("signed") {
                SHORT_SIGNED
            } else if self.kind.starts_with("stacked") {
                SHORT_STACKED
            } else {
                SHORT
            };
            return short[i];
        }
        let less = if self.has("under") { 20.0 } else { 0.0 };
        own.map(|value| (value - less) * self.times)
    }

    fn series(&self, i: usize, (rgb, values): Series) -> String {
        let values = self.values(i, values).map(Some);
        let element = self.element();
        let outline = if self.has("outlined") {
            stroke("404040", 6.0)
        } else {
            String::new()
        };
        let solid = format!("<c:spPr>{}{outline}</c:spPr>", solid(rgb));
        let (look, points) = match element {
            "bar" => (solid, r#"<c:invertIfNegative val="0"/>"#.to_owned()),
            "area" => (solid, String::new()),
            _ => {
                let look = if self.lines(i) {
                    lined(rgb, 6.0)
                } else {
                    NO_LINE.to_owned()
                };
                let markers = if self.has("markers") {
                    marker(rgb)
                } else {
                    NO_MARKER.to_owned()
                };
                (look, markers)
            }
        };
        let labels = if self.has("labels") {
            let place = stated(&self.states, "at ").unwrap_or("ctr");
            labels(
                (element != "area").then_some(place),
                self.has("named labels"),
            )
        } else {
            String::new()
        };
        let trend = if i == 0 && self.has("trend") {
            trendline(&self.states)
        } else {
            String::new()
        };
        let errors = self.errors(i);
        let smooth = if matches!(element, "bar" | "area") {
            ""
        } else {
            r#"<c:smooth val="0"/>"#
        };
        let names = if self.has("unnamed") {
            String::new()
        } else {
            categories()
        };
        let data = names + &numbers("val", &values) + smooth;
        let parts = format!("{look}{points}{labels}{trend}{errors}");
        series(i, NAMES[i], &parts, &data)
    }

    /// The lines of the element `tag` where the chart states `state`.
    fn between(&self, state: &str, tag: &str, rgb: &str) -> String {
        if !self.has(state) {
            return String::new();
        }
        let look = if self.has("unstated") {
            String::new()
        } else {
            lined(rgb, 3.0)
        };
        format!("<c:{tag}>{look}</c:{tag}>")
    }

    fn up_down_bars(&self) -> String {
        if !self.has("bars") {
            return String::new();
        }
        let bar = |tag: &str, fill: &str, line: &str| {
            let look = if self.has("unstated") {
                String::new()
            } else {
                format!("<c:spPr>{}{}</c:spPr>", solid(fill), stroke(line, 1.0))
            };
            format!("<c:{tag}>{look}</c:{tag}>")
        };
        let gap = stated(&self.states, "gap ").unwrap_or("150");
        let up = bar("upBars", "BDD7EE", "1F4E79");
        let down = bar("downBars", "F8CBAD", "843C0C");
        format!(r#"<c:upDownBars><c:gapWidth val="{gap}"/>{up}{down}</c:upDownBars>"#)
    }

    /// The plot of its series over the axes `ids`.
    fn plot(&self, ids: &str) -> String {
        let own: &[Series] = if self.kind == "stock" { &STOCK } else { &LINES };
        let series: String = own
            .iter()
            .enumerate()
            .map(|(i, own)| self.series(i, *own))
            .collect();
        let drops = self.between("drops", "dropLines", "7030A0");
        let stacked = self.kind.starts_with("stacked");
        let element = self.element();
        if element == "bar" {
            let way = if self.kind == "bars" { "bar" } else { "col" };
            let (grouping, overlap) = if stacked {
                ("stacked", 100)
            } else {
                ("clustered", 50)
            };
            return format!(
                r#"<c:barChart><c:barDir val="{way}"/><c:grouping val="{grouping}"/><c:varyColors val="0"/>{series}<c:gapWidth val="50"/><c:overlap val="{overlap}"/>{ids}</c:barChart>"#
            );
        }
        let grouping = if stacked { "stacked" } else { "standard" };
        let grouped = format!(r#"<c:grouping val="{grouping}"/><c:varyColors val="0"/>"#);
        if element == "area" {
            return format!("<c:areaChart>{grouped}{series}{drops}{ids}</c:areaChart>");
        }
        let high = self.between("high-low", "hiLowLines", "000000");
        let between = drops + &high + &self.up_down_bars();
        if element == "stock" {
            return format!("<c:stockChart>{series}{between}{ids}</c:stockChart>");
        }
        format!(r#"<c:lineChart>{grouped}{series}{between}<c:marker val="1"/>{ids}</c:lineChart>"#)
    }

    /// The columns or the area that stand under the lines of a combination, over the axes `ids`.
    fn under(&self, ids: &str) -> String {
        let columns = match self.kind {
            "columns and lines" => true,
            "areas and lines" => false,
            _ => return String::new(),
        };
        let number = stated(&self.states, "index ").map_or(9, |at| at.parse().expect("a number"));
        let errors = if self.has("every") || !columns {
            let bars = ErrorBars {
                way: (!columns).then_some("y"),
                side: "both",
                kind: "fixedVal",
                ended: false,
                amounts: amount(5),
                look: lined("C00000", 3.0),
            };
            bars.xml()
        } else {
            String::new()
        };
        let data = categories() + &numbers("val", &UNDER.1.map(Some));
        let look = filled(UNDER.0);
        if columns {
            let parts = format!(r#"{look}<c:invertIfNegative val="0"/>{errors}"#);
            let series = series(number, "S", &parts, &data);
            return format!(
                r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{series}<c:gapWidth val="20"/>{ids}</c:barChart>"#
            );
        }
        let series = series(number, "S", &format!("{look}{errors}"), &data);
        let drops = self.between("drops", "dropLines", "C09000");
        format!(
            r#"<c:areaChart><c:grouping val="standard"/><c:varyColors val="0"/>{series}{drops}{ids}</c:areaChart>"#
        )
    }
}

/// `plot` once more over the second pair of axes, in colours and under numbers of its own.
fn again(plot: &str) -> String {
    let mut out = plot.to_owned();
    // Each colour is marked first, so that none is changed twice.
    for (i, (first, _)) in SECOND.iter().enumerate() {
        out = out.replace(first, &format!("\u{1}{i}\u{2}"));
    }
    for (i, (_, second)) in SECOND.iter().enumerate() {
        out = out.replace(&format!("\u{1}{i}\u{2}"), second);
    }
    for i in (0..NAMES.len()).rev() {
        for tag in ["idx", "order"] {
            let number = |i: usize| format!(r#"<c:{tag} val="{i}"/>"#);
            out = out.replace(&number(i), &number(i + 3));
        }
    }
    out
}

const FIRST: &str = r#"<c:axId val="1"/><c:axId val="2"/>"#;
const FAR: &str = r#"<c:axId val="3"/><c:axId val="4"/>"#;

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let (states, kind) = (states(slide), text(&slide["kind"]));
    let twice = kind.strip_prefix("two ");
    let mut chart = Chart {
        kind: twice.unwrap_or(kind),
        states,
        times: 1.0,
    };
    let far = twice.is_some() || chart.has("second axes");
    let under = chart.under(if chart.has("second axes") { FAR } else { FIRST });
    let mut plots = under + &chart.plot(FIRST);
    let axes = axes(&chart);
    let mut drawn = axes.first();
    if far {
        let least = if chart.has("under") { -40.0 } else { 0.0 };
        let values = if chart.has("second drawn") {
            Drawn::Labels
        } else {
            Drawn::Nothing
        };
        let second = Axes {
            ends: Some((least, 80.0)),
            drawn: [Drawn::Nothing, values],
            lying: axes.lying,
            between: axes.between,
            ..Axes::to(80.0)
        };
        drawn += &second.second();
    }
    if twice.is_some() {
        if chart.has("larger") {
            chart.times = 3.0;
        }
        plots += &again(&chart.plot(FAR));
    }
    chart_space(slide, &plots, &drawn)
}

/// The first pair of axes of `chart`.
fn axes(chart: &Chart<'_>) -> Axes {
    let stacked = chart.kind.starts_with("stacked");
    let most = if stacked && !chart.has("short") {
        100.0
    } else {
        40.0
    };
    let mut axes = Axes::to(most);
    axes.lying = chart.kind == "bars";
    axes.ticked = chart.has("ticked");
    axes.dated = chart.has("dated");
    axes.skip = stated(&chart.states, "skip ").map(|skip| skip.parse().expect("a number"));
    if chart.has("on ticks") {
        axes.between[1] = Some("midCat");
    }
    if chart.has("under") || chart.has("signed") {
        axes.ends = Some((-40.0, most));
    }
    if let Some(ends) = stated(&chart.states, "ends ") {
        let mut ends = ends.split(' ').map(|end| end.parse().expect("an end"));
        axes.ends = ends.next().zip(ends.next());
    }
    if chart.has("automatic") {
        axes.ends = None;
        axes.drawn[1] = Drawn::Labels;
    }
    if chart.has("past") {
        axes.ends = Some(if stacked { (25.0, 60.0) } else { (12.0, 28.0) });
    }
    axes.turn = stated(&chart.states, "turned ").map(|turn| turn.parse().expect("a turn"));
    if let Some(category) = stated(&chart.states, "crossing ") {
        axes.crosses[1] = Crossing::At(category.parse().expect("a category"));
    }
    for (place, name) in ["names", "values"].into_iter().enumerate() {
        let has = |how: &str| chart.has(&format!("{name} {how}"));
        axes.turned[place] = has("turned");
        if has("drawn") {
            axes.drawn[place] = Drawn::Labels;
        }
        for side in ["low", "high"] {
            if has(side) {
                axes.labels[place] = side;
            }
        }
        if has("far") {
            axes.crosses[place] = Crossing::Far;
        }
        if has("titled") {
            axes.titles[place] = TITLE;
        }
        if chart.has("axes") {
            axes.drawn[place] = if has("deleted") {
                Drawn::Grid
            } else if has("unpainted") {
                Drawn::Unpainted
            } else {
                Drawn::Whole
            };
        }
    }
    axes
}
