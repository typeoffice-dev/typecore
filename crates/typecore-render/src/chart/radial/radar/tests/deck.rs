//! The chart parts of the radar charts of `testing/powerpoint-probes/chart-drawing` as its `make_deck.py`
//! writes them, from what `radars.json` says each slide states.

use serde_json::{Value, json};

use crate::chart::rig::parts::{points, solid, stated, states, stroke, text};

/// The colours of the lines the axes state.
const LINES: [(&str, &str); 5] = [
    ("cat line", "FF0000"),
    ("cat grid", "00B050"),
    ("val line", "0070C0"),
    ("val grid", "7F7F7F"),
    ("val minor", "FFC000"),
];
const SERIES: [&str; 2] = ["4472C4", "ED7D31"];

/// The box a manual layout states where the slide says no other, in shares of the frame.
const BOX: [f64; 4] = [0.3, 0.2, 0.5, 0.6];

/// The text of a part, `size` pt in `face`, turned by `turn` where it states one.
fn body(size: &Value, face: &str, turn: Option<&str>) -> String {
    let size = size.as_f64().expect("a size") * 100.0;
    let turn = turn.map_or_else(String::new, |turn| {
        let turn: f64 = turn.parse().expect("a turn");
        format!(r#" rot="{}""#, turn * 60_000.0)
    });
    format!(
        r#"<c:txPr><a:bodyPr{turn}/><a:p><a:pPr><a:defRPr sz="{size}"><a:latin typeface="{face}"/></a:defRPr></a:pPr></a:p></c:txPr>"#
    )
}

/// What the axes of a slide state.
struct Axes<'s> {
    slide: &'s Value,
    states: Vec<&'s str>,
}

impl Axes<'_> {
    fn has(&self, state: &str) -> bool {
        self.states.contains(&state)
    }

    /// The line `name`, stated where the slide names it.
    fn line(&self, name: &str) -> String {
        if name == "val line" && self.has("val no line") {
            return "<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>".to_owned();
        }
        let line = LINES.iter().find(|line| line.0 == name && self.has(name));
        line.map_or_else(String::new, |(_, rgb)| {
            format!("<c:spPr>{}</c:spPr>", stroke(rgb, 1.0))
        })
    }

    /// The gridlines `name`, `plain` ones without a line of their own.
    fn grid(&self, which: &str, name: &str) -> String {
        let plain = self.has(&format!("plain {name}"));
        if !plain && !self.has(name) {
            return String::new();
        }
        let line = if plain {
            String::new()
        } else {
            self.line(name)
        };
        format!("<c:{which}Gridlines>{line}</c:{which}Gridlines>")
    }

    /// What the axis `axis` states after its gridlines, its labels `size` pt.
    fn labels(&self, axis: &str, size: &Value) -> String {
        let place = stated(&self.states, &format!("{axis} labels ")).unwrap_or("nextTo");
        let mark = |which: &str| {
            let name = format!("{axis} {which}ticks ");
            stated(&self.states, &name).unwrap_or("none").to_owned()
        };
        let face = self.slide["face"].as_str().unwrap_or("Calibri");
        let turn = stated(&self.states, &format!("{axis} turn "));
        format!(
            r#"<c:majorTickMark val="{}"/><c:minorTickMark val="{}"/><c:tickLblPos val="{place}"/>{}{}"#,
            mark(""),
            mark("minor "),
            self.line(&format!("{axis} line")),
            body(size, face, turn),
        )
    }

    /// The label of the display unit, none where it is to have no name.
    fn unit_label(&self) -> String {
        let turned = r#"<a:bodyPr rot="-5400000" vert="horz"/>"#;
        let typed = |body: &str| {
            let size = format!("{}00", self.slide["size"]);
            format!(
                r#"<c:dispUnitsLbl><c:tx><c:rich>{body}<a:p><a:pPr><a:defRPr sz="{size}"/></a:pPr><a:r><a:rPr lang="en-US" sz="{size}"/><a:t>Hundreds</a:t></a:r></a:p></c:rich></c:tx></c:dispUnitsLbl>"#
            )
        };
        if self.has("unit unnamed") {
            String::new()
        } else if self.has("unit typed") {
            typed("<a:bodyPr/>")
        } else if self.has("unit typed turned") {
            typed(turned)
        } else if self.has("unit turned") {
            let turned = body(&self.slide["size"], "Calibri", Some("-90"));
            format!("<c:dispUnitsLbl>{turned}</c:dispUnitsLbl>")
        } else {
            "<c:dispUnitsLbl/>".to_owned()
        }
    }

    fn deleted(&self, axis: &str) -> u8 {
        u8::from(self.has(&format!("{axis} hidden")))
    }

    fn part(&self) -> String {
        let size = &self.slide["size"];
        let way = |state: &str| if self.has(state) { "maxMin" } else { "minMax" };
        let skip = stated(&self.states, "cat skip ").map_or_else(String::new, |step| {
            format!(r#"<c:tickLblSkip val="{step}"/>"#)
        });
        let none = Vec::new();
        let scale = self.slide["scale"].as_array().unwrap_or(&none);
        let number = |at: usize, name: &str| {
            scale
                .get(at)
                .map_or_else(String::new, |value| format!(r#"<c:{name} val="{value}"/>"#))
        };
        let log = if self.has("log") {
            r#"<c:logBase val="10"/>"#
        } else {
            ""
        };
        let code = if self.has("format") {
            "#,##0.00"
        } else {
            "General"
        };
        let title = |axis: &str| {
            if self.has(&format!("{axis} title")) {
                "<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Title</a:t></a:r></a:p></c:rich></c:tx></c:title>"
            } else {
                ""
            }
        };
        let unit = if self.has("unit") {
            format!(
                r#"<c:dispUnits><c:builtInUnit val="hundreds"/>{}</c:dispUnits>"#,
                self.unit_label()
            )
        } else {
            String::new()
        };
        let offset = stated(&self.states, "cat offset ").unwrap_or("100");
        format!(
            r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="{}"/></c:scaling><c:delete val="{}"/><c:axPos val="b"/>{}{}{}<c:crossAx val="2"/><c:lblOffset val="{offset}"/>{skip}<c:noMultiLvlLbl val="{}"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling>{log}<c:orientation val="{}"/>{}{}</c:scaling><c:delete val="{}"/><c:axPos val="l"/>{}{}{}<c:numFmt formatCode="{code}" sourceLinked="0"/>{}<c:crossAx val="1"/>{}{}{unit}</c:valAx>"#,
            way("cat turned"),
            self.deleted("cat"),
            self.grid("major", "cat grid"),
            title("cat"),
            self.labels("cat", size),
            u8::from(self.has("one level")),
            way("turned"),
            number(1, "max"),
            number(0, "min"),
            self.deleted("val"),
            self.grid("major", "val grid"),
            self.grid("minor", "val minor"),
            title("val"),
            self.labels("val", self.slide.get("val_size").unwrap_or(size)),
            number(2, "majorUnit"),
            number(3, "minorUnit"),
        )
    }
}

/// The categories of `slide`, their names under those of groups of two where it states some.
fn across(slide: &Value) -> String {
    if states(slide).contains(&"no names") {
        return String::new();
    }
    let list = |value: &Value| -> Vec<String> {
        let names = value.as_array().expect("names");
        names.iter().map(|name| text(name).to_owned()).collect()
    };
    let names = points(&list(&slide["names"]));
    if slide["over"].is_null() {
        return format!(
            "<c:cat><c:strRef><c:f>A</c:f><c:strCache>{names}</c:strCache></c:strRef></c:cat>"
        );
    }
    let groups: String = list(&slide["over"])
        .iter()
        .enumerate()
        .map(|(i, name)| format!(r#"<c:pt idx="{}"><c:v>{name}</c:v></c:pt>"#, 2 * i))
        .collect();
    let (count, under) = names.split_once("/>").expect("a count");
    format!(
        "<c:cat><c:multiLvlStrRef><c:f>A</c:f><c:multiLvlStrCache>{count}/><c:lvl>{under}</c:lvl><c:lvl>{groups}</c:lvl></c:multiLvlStrCache></c:multiLvlStrRef></c:cat>"
    )
}

/// The series numbered `i` of `slide`, its values `values`.
fn series(slide: &Value, i: usize, values: &Value) -> String {
    let (rgb, style) = (SERIES[i], text(&slide["style"]));
    let (look, marker) = match style {
        "filled" => (solid(rgb), String::new()),
        "marker" => (
            stroke(rgb, 1.5),
            format!(
                r#"<c:marker><c:symbol val="circle"/><c:size val="5"/><c:spPr>{}</c:spPr></c:marker>"#,
                solid(rgb)
            ),
        ),
        _ => (
            stroke(rgb, 1.5),
            r#"<c:marker><c:symbol val="none"/></c:marker>"#.to_owned(),
        ),
    };
    let labels = if states(slide).contains(&"labels") {
        format!(
            r#"<c:dLbls>{}<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#,
            body(&slide["size"], "Calibri", None)
        )
    } else {
        String::new()
    };
    let values = values.as_array().expect("values");
    let held: String = values
        .iter()
        .enumerate()
        .filter(|(_, value)| !value.is_null())
        .map(|(at, value)| format!(r#"<c:pt idx="{at}"><c:v>{value}</c:v></c:pt>"#))
        .collect();
    format!(
        r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:strRef><c:f>N</c:f><c:strCache>{}</c:strCache></c:strRef></c:tx><c:spPr>{look}</c:spPr>{marker}{labels}{}<c:val><c:numRef><c:f>V</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{held}</c:numCache></c:numRef></c:val></c:ser>"#,
        points(&[["Sales", "Costs"][i]]),
        across(slide),
        values.len(),
    )
}

/// The chart part of `slide`.
pub(super) fn chart_part(slide: &Value) -> String {
    let states = states(slide);
    let style = match text(&slide["style"]) {
        "standard" => "marker",
        style => style,
    };
    let rows = slide["values"].as_array().expect("series");
    let drawn: String = rows
        .iter()
        .enumerate()
        .map(|(i, values)| series(slide, i, values))
        .collect();
    let title = if states.contains(&"title") {
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Title</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#
    } else {
        r#"<c:autoTitleDeleted val="1"/>"#
    };
    let legend = stated(&states, "legend ").map_or_else(String::new, |side| {
        format!(
            r#"<c:legend><c:legendPos val="{side}"/><c:overlay val="0"/>{}</c:legend>"#,
            body(&slide["size"], "Calibri", None)
        )
    });
    let target = ["inner", "outer"]
        .into_iter()
        .find(|target| states.contains(&format!("{target} box").as_str()));
    let layout = target.map_or_else(String::new, |target| {
        let stated = slide["box"].as_array();
        let share = |at: usize| stated.map_or(json!(BOX[at]), |shares| shares[at].clone());
        let shares: String = ["x", "y", "w", "h"]
            .into_iter()
            .enumerate()
            .map(|(at, name)| format!(r#"<c:{name} val="{}"/>"#, share(at)))
            .collect();
        format!(
            r#"<c:layout><c:manualLayout><c:layoutTarget val="{target}"/><c:xMode val="edge"/><c:yMode val="edge"/>{shares}</c:manualLayout></c:layout>"#
        )
    });
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart>{title}<c:plotArea>{layout}<c:radarChart><c:radarStyle val="{style}"/><c:varyColors val="0"/>{drawn}<c:axId val="1"/><c:axId val="2"/></c:radarChart>{axes}</c:plotArea>{legend}<c:dispBlanksAs val="gap"/></c:chart>{space}</c:chartSpace>"#,
        space = body(&slide["size"], "Calibri", None),
        axes = Axes {
            slide,
            states: states.clone()
        }
        .part(),
    )
}
