//! Where the second pair's value axis stands and the room it takes, laid out again from the
//! charts of `testing/powerpoint-probes/axis-readings`' `side`, `side-room` and `side-step`
//! documents and compared with the plot edges, the axis line and the title boxes PowerPoint
//! 16.114 for Mac drew.

use serde_json::{Value, json};

use super::chart_layout;
use super::probe::{ProbeFaces, title};
use crate::chart::common::axis::axis_text;
use crate::chart::frame::chart_items;
use crate::chart::rig::{Rig, last_width, runs};

const READINGS: &str =
    include_str!("../../../../../../testing/powerpoint-probes/axis-readings/readings.json");

/// The probe charts' frame, px: 648 by 333 pt.
const FRAME: (f64, f64) = (864.0, 444.0);

/// The widest label differs from the PDF's by a pixel or so.
const TOLERANCE: f64 = 2.0;

/// A title's glyph box stands this far in from its layout box, pt, turned to read upward
/// (left) and downward (right).
const SEAT_LEFT: f64 = 1.17;
const SEAT_RIGHT: f64 = 1.82;

/// What `make_decks.py` states for one page.
#[derive(Clone, Copy)]
struct Spec {
    /// The first category axis runs `maxMin`, which puts the first value axis on the right.
    first_reversed: bool,
    /// The second category axis runs `maxMin`.
    second_reversed: bool,
    /// The second value axis's `c:crosses`: `max`, `autoZero`, `min`, or `omit` for none.
    crosses: &'static str,
    /// `c:crossesAt` on the second value axis.
    crosses_at: Option<f64>,
    first_size: u32,
    first_top: u32,
    first_labels: bool,
    first_title: bool,
    second_size: u32,
    second_top: u32,
    second_labels: &'static str,
    second_title: bool,
    /// The titles of the pairs on the right read downward.
    titles_down: bool,
    /// The second value axis states `c:axPos` `l`, not `r`.
    axpos_left: bool,
}

const BASE: Spec = Spec {
    first_reversed: false,
    second_reversed: false,
    crosses: "max",
    crosses_at: None,
    first_size: 10,
    first_top: 40,
    first_labels: true,
    first_title: false,
    second_size: 10,
    second_top: 80,
    second_labels: "nextTo",
    second_title: false,
    titles_down: false,
    axpos_left: false,
};

fn labels(size: u32, position: &str, colour: &str) -> String {
    format!(
        r#"<c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="{position}"/><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{}"><a:solidFill><a:srgbClr val="{colour}"/></a:solidFill><a:latin typeface="Calibri"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#,
        size * 100
    )
}

fn axis_title(text: &str, down: bool) -> String {
    let up = title(
        &json!({"face": "Calibri", "bold": false, "text": text, "size": 14}),
        true,
    );
    if down {
        up.replacen("-5400000", "5400000", 1)
    } else {
        up
    }
}

/// `make_decks.py`'s `combo` chart for `spec`.
fn chart(spec: &Spec) -> String {
    let cat = r#"<c:cat><c:strRef><c:f>C</c:f><c:strCache><c:ptCount val="5"/><c:pt idx="0"><c:v>Q1</c:v></c:pt><c:pt idx="1"><c:v>Q2</c:v></c:pt><c:pt idx="2"><c:v>Q3</c:v></c:pt><c:pt idx="3"><c:v>Q4</c:v></c:pt><c:pt idx="4"><c:v>Q5</c:v></c:pt></c:strCache></c:strRef></c:cat>"#;
    let val = |values: [u32; 5]| {
        let pts: String = values
            .iter()
            .enumerate()
            .map(|(j, v)| format!(r#"<c:pt idx="{j}"><c:v>{v}</c:v></c:pt>"#))
            .collect();
        format!(
            r#"<c:val><c:numRef><c:f>V</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="5"/>{pts}</c:numCache></c:numRef></c:val>"#
        )
    };
    let orientation = |reversed: bool| if reversed { "maxMin" } else { "minMax" };
    let crosses = match (spec.crosses_at, spec.crosses) {
        (Some(at), _) => format!(r#"<c:crossesAt val="{at}"/>"#),
        (None, "omit") => String::new(),
        (None, stated) => format!(r#"<c:crosses val="{stated}"/>"#),
    };
    let first_title = if spec.first_title {
        axis_title("FIRST", spec.titles_down)
    } else {
        String::new()
    };
    let second_title = if spec.second_title {
        axis_title("SECOND", spec.titles_down)
    } else {
        String::new()
    };
    let first_labels = labels(
        spec.first_size,
        if spec.first_labels { "nextTo" } else { "none" },
        "404040",
    );
    let second_labels = labels(spec.second_size, spec.second_labels, "00A000");
    let plain = labels(10, "nextTo", "000000");
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:invertIfNegative val="0"/>{cat}{north}</c:ser><c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/><c:ser><c:idx val="1"/><c:order val="1"/><c:marker><c:symbol val="none"/></c:marker>{cat}{south}<c:smooth val="0"/></c:ser><c:marker val="1"/><c:axId val="3"/><c:axId val="4"/></c:lineChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="{first_orientation}"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{plain}<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="{first_top}"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/>{first_title}<c:numFmt formatCode="General" sourceLinked="1"/>{first_labels}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="{first_unit}"/></c:valAx><c:catAx><c:axId val="3"/><c:scaling><c:orientation val="{second_orientation}"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="4"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/><c:max val="{second_top}"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="{second_pos}"/>{second_title}<c:numFmt formatCode="General" sourceLinked="1"/>{second_labels}<c:crossAx val="3"/>{crosses}<c:crossBetween val="between"/><c:majorUnit val="{second_unit}"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>"#,
        north = val([18, 30, 12, 26, 20]),
        south = val([60, 20, 70, 40, 50]),
        first_orientation = orientation(spec.first_reversed),
        second_orientation = orientation(spec.second_reversed),
        first_top = spec.first_top,
        first_unit = spec.first_top / 4,
        second_top = spec.second_top,
        second_unit = spec.second_top / 4,
        second_pos = if spec.axpos_left { "l" } else { "r" },
    )
}

/// The plot's left and right edges, the second axis's line and the second title's box x,
/// px, as laid out.
struct Laid {
    plot: (f64, f64),
    line: f64,
    second_title: Option<f64>,
    first_title: Option<f64>,
}

fn lay_out(spec: &Spec) -> Laid {
    let space = Rig::chart_space(&chart(spec));
    let rig = Rig::default();
    let data = rig.read(&space);
    rig.with_text(&data, &ProbeFaces, None, |chart| {
        let layout = chart_layout(chart, FRAME.0, FRAME.1).expect("a layout");
        let place = layout.second_axis;
        let line = match place.inside {
            Some(ratio) => layout.plot.x + ratio * layout.plot.w,
            None if place.right => layout.plot.x + layout.plot.w + place.step,
            None => layout.plot.x - place.step,
        };
        Laid {
            plot: (layout.plot.x, layout.plot.x + layout.plot.w),
            line,
            second_title: layout.second_title.map(|t| t.x),
            first_title: layout.left_title.map(|t| t.x),
        }
    })
}

/// pt in the probe's frame to px.
fn px(pt: f64) -> f64 {
    pt * 4.0 / 3.0
}

struct Reading {
    plot: (f64, f64),
    line: f64,
    titles: Vec<(String, f64)>,
}

fn read(deck: &str, slide: usize) -> Reading {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    let slide = &readings[deck][slide - 1];
    let plot = slide["plot"].as_array().expect("a plot");
    let line = slide["strokes"]
        .as_array()
        .expect("strokes")
        .iter()
        .find(|s| s[0] == "green" && s[1] == "v")
        .expect("the second axis's line")[2]
        .as_f64()
        .expect("a position");
    let titles = slide["spans"]
        .as_array()
        .expect("spans")
        .iter()
        .filter(|s| s["text"] == "FIRST" || s["text"] == "SECOND")
        .map(|s| {
            (
                s["text"].as_str().expect("a text").to_owned(),
                s["x0"].as_f64().expect("a position"),
            )
        })
        .collect();
    Reading {
        plot: (
            px(plot[0].as_f64().expect("a position")),
            px(plot[2].as_f64().expect("a position")),
        ),
        line: px(line),
        titles,
    }
}

/// `(document, page, what the page states)`.
fn slides() -> Vec<(&'static str, usize, Spec)> {
    let left = Spec {
        second_reversed: true,
        ..BASE
    };
    let titled = Spec {
        second_title: true,
        ..left
    };
    let right_pair = Spec {
        first_reversed: true,
        ..BASE
    };
    let slides = vec![
        ("side", 1, BASE),
        ("side", 2, left),
        (
            "side",
            3,
            Spec {
                crosses: "autoZero",
                ..BASE
            },
        ),
        (
            "side",
            4,
            Spec {
                crosses: "autoZero",
                ..left
            },
        ),
        (
            "side",
            5,
            Spec {
                crosses: "min",
                ..BASE
            },
        ),
        (
            "side",
            6,
            Spec {
                crosses: "min",
                ..left
            },
        ),
        (
            "side",
            15,
            Spec {
                crosses: "omit",
                ..BASE
            },
        ),
        (
            "side",
            16,
            Spec {
                crosses: "omit",
                ..left
            },
        ),
        (
            "side-room",
            1,
            Spec {
                second_labels: "none",
                ..left
            },
        ),
        (
            "side-room",
            2,
            Spec {
                second_size: 18,
                ..left
            },
        ),
        (
            "side-room",
            3,
            Spec {
                first_labels: false,
                second_size: 18,
                ..left
            },
        ),
        ("side-room", 4, titled),
        (
            "side-room",
            5,
            Spec {
                second_size: 18,
                ..titled
            },
        ),
        (
            "side-room",
            6,
            Spec {
                first_title: true,
                ..titled
            },
        ),
        (
            "side-room",
            7,
            Spec {
                second_size: 18,
                second_title: true,
                titles_down: true,
                ..BASE
            },
        ),
        ("side-room", 8, right_pair),
        (
            "side-room",
            9,
            Spec {
                first_reversed: true,
                ..left
            },
        ),
        (
            "side-room",
            10,
            Spec {
                second_labels: "high",
                ..left
            },
        ),
        (
            "side-step",
            1,
            Spec {
                first_size: 18,
                ..left
            },
        ),
        (
            "side-step",
            2,
            Spec {
                first_top: 4000,
                ..left
            },
        ),
        (
            "side-step",
            3,
            Spec {
                second_top: 8000,
                ..left
            },
        ),
        (
            "side-step",
            6,
            Spec {
                first_title: true,
                ..left
            },
        ),
        (
            "side-step",
            7,
            Spec {
                first_title: true,
                first_labels: false,
                ..left
            },
        ),
        (
            "side-step",
            8,
            Spec {
                second_labels: "none",
                ..titled
            },
        ),
        (
            "side-step",
            9,
            Spec {
                first_title: true,
                second_size: 18,
                second_title: true,
                titles_down: true,
                ..right_pair
            },
        ),
        // Labels across the plot, and the axis inside it.
        (
            "side-more",
            9,
            Spec {
                second_labels: "low",
                ..BASE
            },
        ),
        (
            "side-more",
            10,
            Spec {
                crosses: "autoZero",
                second_labels: "low",
                ..BASE
            },
        ),
        (
            "side-more",
            11,
            Spec {
                crosses: "autoZero",
                second_labels: "low",
                ..left
            },
        ),
        (
            "side-more",
            12,
            Spec {
                second_size: 18,
                second_title: true,
                second_labels: "low",
                ..left
            },
        ),
        (
            "side-more",
            13,
            Spec {
                first_labels: false,
                second_labels: "low",
                ..BASE
            },
        ),
        (
            "side-more",
            14,
            Spec {
                first_size: 18,
                second_labels: "low",
                ..left
            },
        ),
        (
            "side-high",
            1,
            Spec {
                crosses: "autoZero",
                second_labels: "high",
                ..BASE
            },
        ),
        (
            "side-high",
            2,
            Spec {
                crosses: "autoZero",
                second_labels: "high",
                ..left
            },
        ),
        (
            "side-high",
            3,
            Spec {
                second_labels: "low",
                second_title: true,
                ..BASE
            },
        ),
        (
            "side-high",
            4,
            Spec {
                crosses: "autoZero",
                second_labels: "high",
                second_title: true,
                ..BASE
            },
        ),
        (
            "side-high",
            5,
            Spec {
                second_labels: "low",
                second_title: true,
                second_size: 18,
                ..BASE
            },
        ),
        (
            "side",
            7,
            Spec {
                crosses_at: Some(1.0),
                ..BASE
            },
        ),
        (
            "side",
            9,
            Spec {
                crosses_at: Some(1.0),
                ..left
            },
        ),
        (
            "side-more",
            1,
            Spec {
                crosses_at: Some(6.0),
                ..BASE
            },
        ),
        (
            "side-more",
            3,
            Spec {
                crosses_at: Some(0.0),
                ..BASE
            },
        ),
        (
            "side",
            8,
            Spec {
                crosses_at: Some(5.0),
                ..BASE
            },
        ),
        (
            "side",
            10,
            Spec {
                crosses_at: Some(5.0),
                ..left
            },
        ),
        (
            "side-more",
            2,
            Spec {
                crosses_at: Some(3.5),
                ..BASE
            },
        ),
        (
            "side-more",
            5,
            Spec {
                crosses_at: Some(3.0),
                ..left
            },
        ),
        (
            "side-more",
            4,
            Spec {
                crosses_at: Some(6.0),
                ..left
            },
        ),
        (
            "side-at",
            1,
            Spec {
                crosses_at: Some(1.0),
                second_size: 18,
                ..BASE
            },
        ),
        (
            "side-at",
            2,
            Spec {
                crosses_at: Some(1.0),
                second_title: true,
                ..BASE
            },
        ),
        (
            "side-at",
            3,
            Spec {
                crosses_at: Some(2.0),
                second_size: 18,
                second_title: true,
                ..BASE
            },
        ),
        (
            "side-at",
            4,
            Spec {
                crosses_at: Some(7.0),
                ..BASE
            },
        ),
        (
            "side-at",
            5,
            Spec {
                crosses_at: Some(7.0),
                ..left
            },
        ),
        (
            "side-at",
            8,
            Spec {
                crosses_at: Some(6.0),
                second_size: 18,
                second_title: true,
                ..BASE
            },
        ),
        (
            "side-at",
            9,
            Spec {
                crosses_at: Some(100.0),
                ..BASE
            },
        ),
        (
            "side-at",
            10,
            Spec {
                crosses_at: Some(1.0),
                first_labels: false,
                ..BASE
            },
        ),
        (
            "side-at",
            11,
            Spec {
                crosses_at: Some(1.5),
                ..BASE
            },
        ),
        (
            "side-at",
            12,
            Spec {
                crosses_at: Some(1.01),
                ..BASE
            },
        ),
        (
            "side-at",
            13,
            Spec {
                crosses_at: Some(5.5),
                ..BASE
            },
        ),
        (
            "side-at",
            14,
            Spec {
                crosses_at: Some(6.0),
                first_labels: false,
                ..BASE
            },
        ),
        (
            "side-at",
            15,
            Spec {
                crosses_at: Some(2.0),
                ..left
            },
        ),
        (
            "side-at2",
            2,
            Spec {
                crosses_at: Some(1.0),
                second_size: 11,
                ..BASE
            },
        ),
        (
            "side-at2",
            6,
            Spec {
                crosses_at: Some(1.0),
                first_size: 12,
                ..BASE
            },
        ),
        (
            "side-at2",
            9,
            Spec {
                crosses_at: Some(1.0),
                first_title: true,
                ..BASE
            },
        ),
        (
            "side-at2",
            12,
            Spec {
                crosses_at: Some(1.0),
                second_top: 8000,
                ..BASE
            },
        ),
    ];
    slides
        .into_iter()
        .map(|(deck, slide, spec)| {
            let axpos_left = deck.starts_with("side-at");
            (deck, slide, Spec { axpos_left, ..spec })
        })
        .collect()
}

/// A second value axis crossing `max` on a `minMax` category axis stands on the right and
/// on a `maxMin` one on the left, `autoZero`, `min` and no `c:crosses` the other way round;
/// on the first pair's side it stands between the first axis's labels and its own, the plot
/// giving up both bands, and the two titles stand outside, the second outermost.
#[test]
fn the_second_value_axis_stands_where_it_crosses_beside_the_first() {
    let mut misses = Vec::new();
    for (deck, slide, spec) in slides() {
        let laid = lay_out(&spec);
        let want = read(deck, slide);
        let mut check = |part: &str, got: Option<f64>, want: f64| match got {
            Some(got) if (got - want).abs() <= TOLERANCE => {}
            Some(got) => misses.push(format!(
                "{deck} slide {slide} {part}: {got:.2}, PowerPoint {want:.2}"
            )),
            None => misses.push(format!("{deck} slide {slide} {part}: not laid out")),
        };
        check("plot left", Some(laid.plot.0), want.plot.0);
        check("plot right", Some(laid.plot.1), want.plot.1);
        check("second axis line", Some(laid.line), want.line);
        let seat = px(if spec.titles_down {
            SEAT_RIGHT
        } else {
            SEAT_LEFT
        });
        for (name, x0) in &want.titles {
            let got = if name == "SECOND" {
                laid.second_title
            } else {
                laid.first_title
            };
            check(&format!("{name} title box"), got, px(*x0) - seat);
        }
    }
    assert!(
        misses.is_empty(),
        "{} misses:\n{}",
        misses.len(),
        misses.join("\n")
    );
}

/// The line the second axis's labels stand beside and the offset between them, as laid out,
/// px.
fn label_reference(spec: &Spec) -> (f64, f64, bool) {
    let space = Rig::chart_space(&chart(spec));
    let rig = Rig::default();
    let data = rig.read(&space);
    rig.with_text(&data, &ProbeFaces, None, |chart| {
        let layout = chart_layout(chart, FRAME.0, FRAME.1).expect("a layout");
        let (plot, place) = (layout.plot, layout.second_axis);
        let line = match place.inside {
            Some(ratio) => plot.x + ratio * plot.w,
            None if place.labels_right => plot.x + plot.w + place.label_step,
            None => plot.x - place.label_step,
        };
        let axis = chart.secondary_value_axis.as_ref().expect("a second axis");
        let offset = axis_text(chart, Some(axis)).expect("a text").side_offset();
        (line, offset, place.labels_right)
    })
}

/// The second axis's labels stand beside their line, across the plot when `c:tickLblPos` says
/// so and inside the plot beside a line that crosses a category: the PDF's label edge nearer
/// the line stands the label offset from it.
#[test]
fn the_second_value_axis_labels_stand_where_the_readings_put_them() {
    let mut misses = Vec::new();
    for (deck, slide, spec) in slides() {
        if spec.second_labels == "none" {
            continue;
        }
        let label = (spec.second_top / 2).to_string();
        let readings: Value = serde_json::from_str(READINGS).expect("the readings");
        let Some(span) = readings[deck][slide - 1]["spans"]
            .as_array()
            .expect("spans")
            .iter()
            .find(|s| s["text"] == label.as_str() && s["colour"] == "#00A000")
        else {
            continue;
        };
        let (line, offset, right) = label_reference(&spec);
        // A label beside its line on the right starts the offset from it; on the left it
        // ends the offset before it.
        let (got, want) = if right {
            (line + offset, px(span["x0"].as_f64().expect("a position")))
        } else {
            (line - offset, px(span["x1"].as_f64().expect("a position")))
        };
        if (got - want).abs() > TOLERANCE {
            misses.push(format!(
                "{deck} slide {slide} label edge: {got:.2}, PowerPoint {want:.2}"
            ));
        }
    }
    assert!(
        misses.is_empty(),
        "{} misses:\n{}",
        misses.len(),
        misses.join("\n")
    );
}

/// The labels are drawn at the edge the layout names.
#[test]
fn the_second_value_axis_labels_are_drawn_beside_their_line() {
    let specs = [
        Spec {
            first_reversed: true,
            crosses: "autoZero",
            second_labels: "high",
            ..BASE
        },
        BASE,
        Spec {
            second_labels: "low",
            ..BASE
        },
        Spec {
            second_reversed: true,
            second_labels: "low",
            ..BASE
        },
        Spec {
            crosses_at: Some(3.5),
            ..BASE
        },
        Spec {
            second_reversed: true,
            crosses_at: Some(3.0),
            ..BASE
        },
    ];
    for spec in specs {
        let space = Rig::chart_space(&chart(&spec));
        let rig = Rig::default();
        let data = rig.read(&space);
        let text = (spec.second_top / 2).to_string();
        rig.with_fonts(&data, |chart| {
            let layout = chart_layout(chart, FRAME.0, FRAME.1).expect("a layout");
            let (plot, place) = (layout.plot, layout.second_axis);
            let line = match place.inside {
                Some(ratio) => plot.x + ratio * plot.w,
                None if place.labels_right => plot.x + plot.w + place.label_step,
                None => plot.x - place.label_step,
            };
            let axis = chart.secondary_value_axis.as_ref().expect("a second axis");
            let offset = axis_text(chart, Some(axis)).expect("a text").side_offset();
            let items = chart_items(chart, FRAME.0, FRAME.1).expect("a chart");
            let run = runs(&items)
                .into_iter()
                .find(|r| {
                    r.text == text
                        && r.fill
                            .is_some_and(|c| c.rgb.r == 0 && c.rgb.g == 0xA0 && c.rgb.b == 0)
                })
                .expect("the label drawn");
            let width = last_width(&items, &text);
            let (edge, want) = if place.labels_right {
                (run.x, line + offset)
            } else {
                (run.x + width, line - offset)
            };
            assert!(
                (edge - want).abs() < 0.5,
                "{edge} against {want} for labels right {}",
                place.labels_right
            );
        });
    }
}
