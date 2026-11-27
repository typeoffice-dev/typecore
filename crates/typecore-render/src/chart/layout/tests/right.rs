//! The title and the labels of the second pair's value axis up the right side, laid out
//! again from every page of `testing/powerpoint-probes/chart-plot-area`'s `right-title`,
//! `right-title-narrow` and `right-labels` documents and compared with the boxes and the text
//! PowerPoint 16.114 for Mac drew.

use serde_json::{Value, json};

use typecore_model::chart::AxisGroup;

use super::chart_layout;
use super::probe::{
    ProbeFaces, READINGS, SEAT_TOLERANCE, TOLERANCE, WIDTH_TOLERANCE, span_width, title,
};
use crate::chart::frame::chart_items;
use crate::chart::layout_metrics::{INSET, TITLE_PAD_Y};
use crate::chart::rig::{Rig, runs};

/// `make_decks.py`'s `right_title_chart` for `spec`, its fills left out.
fn right_title_chart(spec: &Value) -> String {
    let right = spec.get("right").map_or_else(String::new, |stated| {
        let mut part = json!({"face": "Calibri", "bold": false, "text": stated["text"].as_str().unwrap_or("")});
        for key in ["size", "lines"] {
            if !stated[key].is_null() {
                part[key] = stated[key].clone();
            }
        }
        let turned = r#"<a:bodyPr rot="-5400000" vert="horz"/>"#;
        let body = match stated.get("turn") {
            None => turned,
            Some(Value::Null) => "<a:bodyPr/>",
            Some(turn) if turn.as_i64() == Some(90) => r#"<a:bodyPr rot="5400000" vert="horz"/>"#,
            Some(turn) => panic!("a turn of {turn}"),
        };
        title(&part, true).replacen(turned, body, 1)
    });
    let left = spec["left"].as_str().map_or_else(String::new, |text| {
        title(
            &json!({"face": "Calibri", "bold": false, "text": text, "size": 18}),
            true,
        )
    });
    let labels_of = |size: u64, face: &str| {
        format!(
            r#"<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{}"><a:latin typeface="{face}"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#,
            size * 100
        )
    };
    let labels = labels_of(10, "Calibri");
    let right_labels = match spec["right_labels"].as_array() {
        Some(stated) => labels_of(
            stated[0].as_u64().expect("a label size"),
            stated[1].as_str().expect("a label face"),
        ),
        None => labels.clone(),
    };
    let right_labels = if spec["no_labels"].as_bool() == Some(true) {
        right_labels.replace(
            r#"<c:tickLblPos val="nextTo"/>"#,
            r#"<c:tickLblPos val="none"/>"#,
        )
    } else {
        right_labels
    };
    let cat = r#"<c:cat><c:strRef><c:f>C</c:f><c:strCache><c:ptCount val="4"/><c:pt idx="0"><c:v>Q1</c:v></c:pt><c:pt idx="1"><c:v>Q2</c:v></c:pt><c:pt idx="2"><c:v>Q3</c:v></c:pt><c:pt idx="3"><c:v>Q4</c:v></c:pt></c:strCache></c:strRef></c:cat>"#;
    let val = |values: [u32; 4]| {
        let pts: String = values
            .iter()
            .enumerate()
            .map(|(j, v)| format!(r#"<c:pt idx="{j}"><c:v>{v}</c:v></c:pt>"#))
            .collect();
        format!(
            r#"<c:val><c:numRef><c:f>V</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{pts}</c:numCache></c:numRef></c:val>"#
        )
    };
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:invertIfNegative val="0"/>{cat}{north}</c:ser><c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/><c:ser><c:idx val="1"/><c:order val="1"/><c:marker><c:symbol val="none"/></c:marker>{cat}{south}<c:smooth val="0"/></c:ser><c:marker val="1"/><c:axId val="3"/><c:axId val="4"/></c:lineChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{labels}<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/>{left}<c:numFmt formatCode="General" sourceLinked="1"/>{labels}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx><c:catAx><c:axId val="3"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="4"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="4"/><c:scaling><c:orientation val="minMax"/><c:max val="40"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="r"/>{right}<c:numFmt formatCode="General" sourceLinked="1"/>{right_labels}<c:crossAx val="3"/><c:crosses val="max"/><c:crossBetween val="between"/><c:majorUnit val="10"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>"#,
        north = val([18, 24, 21, 30]),
        south = val([12, 9, 15, 11]),
    )
}

/// What one page lays out: the plot's right edge, the right title's box, the widest label
/// of the second value axis and the title's lines.
struct Laid {
    plot_right: f64,
    title: (f64, f64, f64, f64),
    label_width: f64,
    lines: usize,
}

fn lay_out(spec: &Value, (w, h): (f64, f64)) -> Laid {
    let space = Rig::chart_space(&right_title_chart(spec));
    let rig = Rig::default();
    let data = rig.read(&space);
    rig.with_text(&data, &ProbeFaces, None, |chart| {
        let layout = chart_layout(chart, w, h).expect("a layout");
        let placed = layout.second_title.expect("the right title's box");
        let axis = chart
            .secondary_value_axis
            .as_ref()
            .expect("a second value axis");
        let texts =
            chart.label_texts_of(axis, true, &|s| s.axis_group == Some(AxisGroup::Secondary));
        let label_width = chart.label_extent_of(axis, &texts).expect("labels").0;
        let (_, text) = chart
            .axis_title_turned(axis, axis.title.as_ref().expect("a title"), (w, h), -90.0)
            .expect("a title");
        Laid {
            plot_right: layout.plot.x + layout.plot.w,
            title: (placed.x, placed.y, placed.w, placed.h),
            label_width,
            lines: text.lines.len(),
        }
    })
}

/// How far the baseline of the title's first line, drawn, stands in from its box's left
/// edge, and in from its right edge less the seat ([`TITLE_PAD_Y`] and the line's ascent):
/// a title read bottom to top faces its tops left, one read top to bottom right. Drawn with
/// the rig's fonts, which put glyphs on the page.
fn drawn_seats(spec: &Value, (w, h): (f64, f64)) -> (f64, f64) {
    let space = Rig::chart_space(&right_title_chart(spec));
    let rig = Rig::default();
    let data = rig.read(&space);
    rig.with_fonts(&data, |chart| {
        let placed = chart_layout(chart, w, h)
            .expect("a layout")
            .second_title
            .expect("the right title's box");
        let axis = chart
            .secondary_value_axis
            .as_ref()
            .expect("a second value axis");
        let (_, text) = chart
            .axis_title_turned(axis, axis.title.as_ref().expect("a title"), (w, h), -90.0)
            .expect("a title");
        let seat = TITLE_PAD_Y + chart.title_ascent(&text);
        let items = chart_items(chart, w, h).expect("a chart");
        let first = runs(&items)
            .into_iter()
            .find(|r| r.turned && r.text.starts_with("Rate"))
            .expect("the title drawn turned");
        (
            first.x - placed.x - seat,
            placed.x + placed.w - seat - first.x,
        )
    })
}

#[test]
fn the_right_value_axis_title_stands_as_the_left_one_mirrored() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    let mut misses = Vec::new();
    let mut slides = 0;
    for (deck, frame) in [
        ("right-title", (864.0, 384.0)),
        ("right-title-narrow", (480.0, 384.0)),
    ] {
        for (i, slide) in readings[deck]
            .as_array()
            .expect("slides")
            .iter()
            .enumerate()
        {
            slides += 1;
            let what = |part: &str| format!("{deck} slide {} {part}", i + 1);
            let mut near = |got: f64, want: f64, part: &str, tolerance: f64| {
                if (got - want).abs() > tolerance {
                    misses.push(format!("{}: {got:.2}, PowerPoint {want:.2}", what(part)));
                }
            };
            let read = |b: &Value, k: &str| b[k].as_f64().expect("a reading");
            let spec = &slide["spec"];
            let laid = lay_out(spec, frame);
            let (plot, right) = (&slide["boxes"]["plot"], &slide["boxes"]["right"]);
            let read_plot_right = read(plot, "x") + read(plot, "w");
            let (x, y, bw, bh) = laid.title;
            near(
                x + bw,
                read(right, "x") + read(right, "w"),
                "title box right",
                TOLERANCE,
            );
            near(bw, read(right, "w"), "title box width", TOLERANCE);
            near(
                y + bh / 2.0,
                read(right, "y") + read(right, "h") / 2.0,
                "title box middle",
                TOLERANCE,
            );
            // The labels' band less the widest label, whose width here is the heuristic
            // measurer's and in the PDF its span's; PowerPoint lays the band out by its own
            // label widths, which part from the PDF's advances as up the left
            // ([`WIDTH_TOLERANCE`]).
            let spans = slide["spans"].as_array().expect("spans");
            let read_label = spans
                .iter()
                .filter(|s| read(s, "x") > read_plot_right && s["text"] == "40")
                .map(span_width)
                .next();
            let (got_band, want_band) = match read_label {
                Some(read_width) => (
                    x - laid.plot_right - laid.label_width,
                    read(right, "x") - read_plot_right - read_width,
                ),
                None => (x - laid.plot_right, read(right, "x") - read_plot_right),
            };
            near(got_band, want_band, "label band", WIDTH_TOLERANCE);
            let read_lines: Vec<&Value> = spans
                .iter()
                .filter(|s| {
                    s["text"].as_str().is_some_and(|t| t.starts_with("Rate"))
                        && s["dir"][0].as_f64() == Some(0.0)
                })
                .collect();
            near(laid.lines as f64, read_lines.len() as f64, "lines", 0.5);
            // The side the text's tops face, from the PDF's direction of the first line.
            let up = read_lines
                .first()
                .and_then(|s| s["dir"][1].as_f64())
                .expect("the title's direction");
            let (from_left, from_right) = drawn_seats(spec, frame);
            near(
                if up < 0.0 { from_left } else { from_right },
                0.0,
                "baseline seat",
                SEAT_TOLERANCE,
            );
        }
    }
    assert_eq!(slides, 14);
    assert!(
        misses.is_empty(),
        "{} misses:\n{}",
        misses.len(),
        misses.join("\n")
    );
}

/// Where one `right-labels` page stands: the plot's top and right edge, the right title's
/// box where there is one, and the widest label of the second value axis where it draws
/// labels.
struct Sided {
    plot_top: f64,
    plot_right: f64,
    title: Option<(f64, f64)>,
    label_width: Option<f64>,
}

fn lay_out_sided(spec: &Value, (w, h): (f64, f64)) -> Sided {
    let space = Rig::chart_space(&right_title_chart(spec));
    let rig = Rig::default();
    let data = rig.read(&space);
    rig.with_text(&data, &ProbeFaces, None, |chart| {
        let layout = chart_layout(chart, w, h).expect("a layout");
        let axis = chart
            .secondary_value_axis
            .as_ref()
            .expect("a second value axis");
        let label_width = (spec["no_labels"].as_bool() != Some(true)).then(|| {
            let texts =
                chart.label_texts_of(axis, true, &|s| s.axis_group == Some(AxisGroup::Secondary));
            chart.label_extent_of(axis, &texts).expect("labels").0
        });
        Sided {
            plot_top: layout.plot.y,
            plot_right: layout.plot.x + layout.plot.w,
            title: layout.second_title.map(|t| (t.x, t.w)),
            label_width,
        }
    })
}

/// A value axis up the right with labels of 18 and 24 pt, with labels and no title, and
/// with a title and no labels: the plot's top stands clear of the taller of the two sides'
/// labels, the band between the plot and the title (or the frame's inset) is the labels'
/// band up the left, and with neither labels nor title the plot runs to the inset.
#[test]
fn the_right_value_axis_labels_stand_as_the_left_ones_mirrored() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    let (w, h) = (864.0, 384.0);
    let mut misses = Vec::new();
    let slides = readings["right-labels"].as_array().expect("slides");
    for (i, slide) in slides.iter().enumerate() {
        let what = |part: &str| format!("right-labels slide {} {part}", i + 1);
        let mut near = |got: f64, want: f64, part: &str, tolerance: f64| {
            if (got - want).abs() > tolerance {
                misses.push(format!("{}: {got:.2}, PowerPoint {want:.2}", what(part)));
            }
        };
        let read = |b: &Value, k: &str| b[k].as_f64().expect("a reading");
        let spec = &slide["spec"];
        let laid = lay_out_sided(spec, (w, h));
        let plot = &slide["boxes"]["plot"];
        let read_plot_right = read(plot, "x") + read(plot, "w");
        near(laid.plot_top, read(plot, "y"), "plot top", TOLERANCE);
        let right = &slide["boxes"]["right"];
        let (edge, read_edge) = match (laid.title, right.is_null()) {
            (Some((x, bw)), false) => {
                near(
                    x + bw,
                    read(right, "x") + read(right, "w"),
                    "title box right",
                    TOLERANCE,
                );
                near(bw, read(right, "w"), "title box width", TOLERANCE);
                (x, read(right, "x"))
            }
            (None, true) => (w - INSET, w - INSET),
            _ => {
                misses.push(what(
                    "title drawn where PowerPoint drew none, or none where it drew one",
                ));
                continue;
            }
        };
        let read_label = slide["spans"]
            .as_array()
            .expect("spans")
            .iter()
            .filter(|s| read(s, "x") > read_plot_right && s["text"] == "40")
            .map(span_width)
            .next();
        match (laid.label_width, read_label) {
            (Some(lw), Some(read_width)) => near(
                edge - laid.plot_right - lw,
                read_edge - read_plot_right - read_width,
                "label band",
                WIDTH_TOLERANCE,
            ),
            (None, None) => near(laid.plot_right, read_plot_right, "plot right", TOLERANCE),
            _ => misses.push(what("labels")),
        }
    }
    assert_eq!(slides.len(), 8);
    assert!(
        misses.is_empty(),
        "{} misses:\n{}",
        misses.len(),
        misses.join("\n")
    );
}
