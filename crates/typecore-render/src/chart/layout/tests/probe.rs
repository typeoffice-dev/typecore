//! The plot area, title boxes and label bands PowerPoint 16.113.4 for Mac drew on every slide
//! of `testing/powerpoint-probes/chart-plot-area`, laid out again from the chart each slide
//! states. The faces' vertical metrics are the ones PowerPoint drew with (its own fonts'
//! `OS/2` and `hhea` tables); widths come from the heuristic measurer, so only what stands
//! by the faces' heights is compared: the plot's top and foot, each title box's height and
//! the edge it stands on, and the plot's left edge where no tick labels take room.

use serde_json::Value;
use slideglance_font::text_measurer::{
    FaceExtents, FontStyle, HeuristicTextMeasurer, TextMeasurer,
};

use typecore_model::chart::ChartAxis;
use typecore_text::chart::ChartText;

use super::chart_layout;
use crate::chart::common::axis::side_label_offset;
use crate::chart::layout::axes::CHART_TITLE_WRAP_SHARE;
use crate::chart::layout_metrics::{SIDE_LABEL_LEFT, TITLE_PAD_X, TITLE_PAD_Y};
use crate::chart::rig::Rig;

pub(super) const READINGS: &str =
    include_str!("../../../../../../testing/powerpoint-probes/chart-plot-area/readings.json");

/// The chart frame of every probe slide, px.
const FRAME: (f64, f64) = (864.0, 384.0);

/// PowerPoint's PDF states positions on a grid of 0.24 pt; the boxes are read from its fills.
pub(super) const TOLERANCE: f64 = 0.05;

/// A text's origin is stated on that grid, so a baseline reads within 0.24 pt of where it is.
pub(super) const SEAT_TOLERANCE: f64 = 0.33;

/// Each face's em, single-line ascent and descent (`usWinAscent` and `usWinDescent`, or the
/// `hhea` pair where `fsSelection` bit 7 asks for the typographic metrics), `hhea` ascender,
/// descender and line gap together, in font units, and whether its `OS/2` code pages name a
/// Japanese, Chinese or Korean one.
const FACES: [(&str, f64, f64, f64, f64, bool); 20] = [
    ("Calibri", 2048.0, 1950.0, 550.0, 2500.0, false),
    ("Arial", 2048.0, 1854.0, 434.0, 2355.0, false),
    ("Times New Roman", 2048.0, 1825.0, 443.0, 2268.0, false),
    ("Corbel", 2048.0, 1950.0, 550.0, 2473.0, false),
    ("Consolas", 2048.0, 1884.0, 514.0, 2398.0, false),
    ("Aptos", 2048.0, 1923.0, 577.0, 2500.0, false),
    ("Verdana", 2048.0, 2059.0, 430.0, 2489.0, false),
    ("Cambria", 2048.0, 1946.0, 455.0, 2401.0, false),
    ("Malgun Gothic", 2048.0, 2229.0, 495.0, 2724.0, true),
    ("Batang", 1024.0, 879.0, 145.0, 1176.0, true),
    ("Gulim", 1024.0, 879.0, 145.0, 1176.0, true),
    ("Meiryo", 2048.0, 2171.0, 901.0, 3072.0, true),
    ("MingLiU", 1024.0, 820.0, 204.0, 1228.0, true),
    ("MS Gothic", 256.0, 220.0, 36.0, 256.0, true),
    ("MS PGothic", 256.0, 220.0, 36.0, 256.0, true),
    ("MS Mincho", 256.0, 220.0, 36.0, 256.0, true),
    ("SimHei", 256.0, 220.0, 36.0, 292.0, true),
    ("SimSun", 256.0, 220.0, 36.0, 292.0, true),
    ("Yu Gothic", 2048.0, 2017.0, 619.0, 3281.0, true),
    ("Yu Mincho", 2048.0, 2038.0, 598.0, 3281.0, true),
];

/// The heuristic measurer, answering each probe face's vertical metrics from [`FACES`].
pub(super) struct ProbeFaces;

impl ProbeFaces {
    fn metrics(family: Option<&str>) -> FaceExtents {
        let (_, em, ascent, descent, hhea, east_asian) = FACES
            .iter()
            .find(|f| Some(f.0) == family)
            .copied()
            .unwrap_or_else(|| panic!("no metrics for {family:?}"));
        FaceExtents {
            ascent: ascent / em,
            descent: descent / em,
            hhea_line: hhea / em,
            east_asian,
        }
    }
}

impl TextMeasurer for ProbeFaces {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        HeuristicTextMeasurer.measure_text_width(
            text,
            font_size_pt,
            style,
            font_family,
            font_family_ea,
        )
    }

    fn get_line_height_ratio(&self, font_family: Option<&str>, _ea: Option<&str>) -> f64 {
        let m = Self::metrics(font_family);
        m.ascent + m.descent
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, _ea: Option<&str>) -> f64 {
        Self::metrics(font_family).ascent
    }

    fn face_extents(&self, font_family: Option<&str>, _ea: Option<&str>) -> Option<FaceExtents> {
        Some(Self::metrics(font_family))
    }
}

/// The run and paragraph properties `make_decks.py` writes for a size and a face, each left
/// out where the part states none.
fn run_props(size: Option<f64>, face: Option<&str>, bold: Option<bool>) -> (String, String) {
    let mut attrs = String::new();
    if let Some(size) = size {
        attrs.push_str(&format!(r#" sz="{}""#, size * 100.0));
    }
    if let Some(bold) = bold {
        attrs.push_str(&format!(r#" b="{}""#, u8::from(bold)));
    }
    let latin = face.map_or_else(String::new, |f| format!(r#"<a:latin typeface="{f}"/>"#));
    (attrs, latin)
}

/// A title as `part` states it, filled in no colour: its text at its size and face, its
/// paragraphs (`lines`), broken by `a:br` (`br`), or with no paragraph properties (`bare`);
/// its size and face on the paragraph alone (`run_bare`), its paragraph defaults stating a
/// solid fill (`colour`).
pub(super) fn title(part: &Value, turned: bool) -> String {
    let face = part["face"].as_str();
    let bold = part["bold"].as_bool();
    let body = if turned {
        r#"<a:bodyPr rot="-5400000" vert="horz"/>"#
    } else {
        "<a:bodyPr/>"
    };
    let run_bare = part["run_bare"].as_bool() == Some(true);
    let solid = part["colour"].as_str().map_or_else(String::new, |c| {
        format!(r#"<a:solidFill><a:srgbClr val="{c}"/></a:solidFill>"#)
    });
    let run = |text: &str, size: Option<f64>| {
        let (attrs, latin) = if run_bare {
            run_props(None, None, None)
        } else {
            run_props(size, face, bold)
        };
        format!(r#"<a:r><a:rPr lang="en-US"{attrs}>{latin}</a:rPr><a:t>{text}</a:t></a:r>"#)
    };
    let para = |runs: String, size: Option<f64>| {
        let (attrs, latin) = run_props(size, face, bold);
        format!(r#"<a:p><a:pPr><a:defRPr{attrs}>{solid}{latin}</a:defRPr></a:pPr>{runs}</a:p>"#)
    };
    let lines: Vec<(String, Option<f64>)> = match part["lines"].as_array() {
        Some(lines) => lines
            .iter()
            .map(|l| (l[0].as_str().expect("a line").to_owned(), l[1].as_f64()))
            .collect(),
        None => vec![(
            part["text"].as_str().expect("a text").to_owned(),
            part["size"].as_f64(),
        )],
    };
    let paras = if part["bare"].as_bool() == Some(true) {
        format!(
            r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>{}</a:t></a:r></a:p>"#,
            lines[0].0
        )
    } else if part["br"].as_bool() == Some(true) {
        let runs: Vec<String> = lines.iter().map(|(t, z)| run(t, *z)).collect();
        para(
            runs.join(r#"<a:br><a:rPr lang="en-US"/></a:br>"#),
            lines[0].1,
        )
    } else {
        lines.iter().map(|(t, z)| para(run(t, *z), *z)).collect()
    };
    format!(
        r#"<c:title><c:tx><c:rich>{body}<a:lstStyle/>{paras}</c:rich></c:tx><c:overlay val="0"/></c:title>"#
    )
}

/// The text of a title's first line as `part` states it.
fn first_line(part: &Value) -> &str {
    part["lines"]
        .as_array()
        .and_then(|l| l.first())
        .and_then(|l| l[0].as_str())
        .or_else(|| part["text"].as_str())
        .expect("a title text")
}

/// `make_decks.py`'s `scaled`: `v` times the slide's scale, written as an integer where it
/// is one.
fn scaled(v: f64, scale: f64) -> String {
    let v = (v * scale * 1e6).round() / 1e6;
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// The chart part `make_decks.py` wrote for `spec`, its fills left out.
fn chart_part(spec: &Value) -> String {
    let scale = spec["scale"].as_f64().unwrap_or(1.0);
    let categories: Vec<String> = spec["categories"].as_array().map_or_else(
        || ["Q1", "Q2", "Q3", "Q4"].map(str::to_owned).to_vec(),
        |c| {
            c.iter()
                .map(|v| v.as_str().expect("a category").to_owned())
                .collect()
        },
    );
    let series = [
        ("North", [18, 24, 21, 30]),
        ("South", [12, 9, 15, 11]),
        ("East", [6, 8, 5, 9]),
    ]
    .iter()
    .enumerate()
    .map(|(i, (name, values))| {
        let pts = |v: Vec<String>| {
            v.iter()
                .enumerate()
                .map(|(j, x)| format!(r#"<c:pt idx="{j}"><c:v>{x}</c:v></c:pt>"#))
                .collect::<String>()
        };
        format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:strRef><c:f>S</c:f><c:strCache><c:ptCount val="1"/>{}</c:strCache></c:strRef></c:tx><c:invertIfNegative val="0"/><c:cat><c:strRef><c:f>C</c:f><c:strCache><c:ptCount val="4"/>{}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>V</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{}</c:numCache></c:numRef></c:val></c:ser>"#,
            pts(vec![(*name).to_owned()]),
            pts(categories.clone()),
            pts(values.iter().map(|v| scaled(f64::from(*v), scale)).collect()),
        )
    })
    .collect::<String>();
    let labels = &spec["labels"];
    let shown = !labels.is_null();
    let ticks = if shown {
        let (attrs, latin) = run_props(labels["size"].as_f64(), labels["face"].as_str(), None);
        format!(
            r#"<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr{attrs}>{latin}</a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#
        )
    } else {
        r#"<c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>"#
            .to_owned()
    };
    let delete = format!(r#"<c:delete val="{}"/>"#, u8::from(!shown));
    let bar = spec["bar"].as_bool().unwrap_or(false);
    let (cat_pos, val_pos, dir) = if bar {
        ("l", "b", "bar")
    } else {
        ("b", "l", "col")
    };
    let part_title = |key: &str, turned: bool| {
        let part = &spec[key];
        if part.is_null() {
            String::new()
        } else {
            title(part, turned)
        }
    };
    let chart_title = part_title("title", false);
    let (format, linked) = spec["format"].as_str().map_or(("General", 1), |f| (f, 0));
    let space_text = spec["space_size"].as_f64().map_or_else(String::new, |z| {
        format!(
            r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{}"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#,
            z * 100.0
        )
    });
    let auto_deleted = u8::from(chart_title.is_empty());
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:roundedCorners val="0"/><c:chart>{chart_title}<c:autoTitleDeleted val="{auto_deleted}"/><c:plotArea><c:layout/><c:barChart><c:barDir val="{dir}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{series}<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling>{delete}<c:axPos val="{cat_pos}"/>{bottom}{ticks}<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="{max}"/><c:min val="0"/></c:scaling>{delete}<c:axPos val="{val_pos}"/><c:majorGridlines/>{left}<c:numFmt formatCode="{format}" sourceLinked="{linked}"/>{ticks}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/><c:majorUnit val="{unit}"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{space_text}</c:chartSpace>"#,
        bottom = part_title("bottom", false),
        left = part_title("left", true),
        max = scaled(40.0, scale),
        unit = scaled(10.0, scale),
    )
}

fn near(got: f64, want: &Value, what: &str, misses: &mut Vec<String>) {
    let want = want.as_f64().expect("a reading");
    if (got - want).abs() > TOLERANCE {
        misses.push(format!("{what}: {got:.2}, PowerPoint {want:.2}"));
    }
}

/// Whether the slide's parts are what this layout compares: not the feature deck's own
/// charts, which the VRT compares, and no title whose breaks the widths decide, since the
/// widths here are the heuristic measurer's (`title-wrap*` and `multi-line`'s long title;
/// [`a_chart_title_breaks_at_four_fifths_of_the_frame`] holds their breaks).
fn compared(deck: &str, spec: &Value) -> bool {
    !matches!(
        deck,
        "writer-chart"
            | "gradient-chart"
            | "effect-charts"
            | "axis-order"
            | "combo-order"
            | "label-order"
            | "right-title"
            | "right-title-narrow"
            | "right-labels"
            | "second-cat"
            | "scatter-stock"
            | "line-labels"
            | "scatter-labels"
            | "title-wrap"
            | "title-wrap-narrow"
    ) && spec["title"]["text"].as_str().is_none_or(|t| t.len() < 40)
}

/// The chart frame of a deck's slides, px.
fn frame(deck: &str) -> (f64, f64) {
    if matches!(deck, "title-wrap-narrow" | "left-cap-narrow") {
        (480.0, 384.0)
    } else {
        FRAME
    }
}

#[test]
fn every_probe_slide_stands_its_plot_and_titles_where_powerpoint_drew_them() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    let mut misses = Vec::new();
    let mut slides = 0;
    for (deck, deck_slides) in readings.as_object().expect("decks") {
        for (i, slide) in deck_slides.as_array().expect("slides").iter().enumerate() {
            let spec = &slide["spec"];
            // A plot area stating no fill leaves no box to read (`bare-plot`'s second and
            // third slides, whose bars stand where the first slide's do).
            if !compared(deck, spec) || slide["boxes"]["plot"].is_null() {
                continue;
            }
            slides += 1;
            let (w, h) = frame(deck);
            let what = |part: &str| format!("{deck} slide {} {part}", i + 1);
            let space = Rig::chart_space(&chart_part(spec));
            let rig = Rig::default();
            let data = rig.read(&space);
            let (layout, seats) = rig.with_text(&data, &ProbeFaces, None, |chart| {
                let seat = |text: Option<ChartText>| text.map(|t| chart.title_ascent(&t));
                let axis_title = |axis: Option<&ChartAxis<'_>>| {
                    axis.and_then(|a| a.title.as_ref().map(|t| (a, t)))
                        .map(|(a, t)| chart.axis_title_text(a, t).expect("a title"))
                };
                let seats = [
                    (
                        "title",
                        seat(
                            chart
                                .shown_title()
                                .map(|t| chart.chart_title_text(&t, w).expect("a title")),
                        ),
                    ),
                    ("bottom", seat(axis_title(chart.category_axis.as_ref()))),
                    ("left", seat(axis_title(chart.value_axis.as_ref()))),
                ];
                (chart_layout(chart, w, h).expect("a layout"), seats)
            });
            let boxes = &slide["boxes"];
            let plot = &boxes["plot"];
            let read = |b: &Value, k: &str| b[k].as_f64().expect("a reading");
            near(layout.plot.y, &plot["y"], &what("plot top"), &mut misses);
            near(
                layout.plot.y + layout.plot.h,
                &Value::from(read(plot, "y") + read(plot, "h")),
                &what("plot foot"),
                &mut misses,
            );
            if spec["labels"].is_null() {
                near(layout.plot.x, &plot["x"], &what("plot left"), &mut misses);
            }
            for (key, placed) in [
                ("title", layout.title),
                ("bottom", layout.bottom_title),
                ("left", layout.left_title),
            ] {
                let read_box = &boxes[key];
                if read_box.is_null() {
                    continue;
                }
                let Some(placed) = placed else {
                    misses.push(what(&format!("{key} title missing")));
                    continue;
                };
                // The baseline below the box's edge the text's top faces; a first line
                // kept alone ends in an ellipsis.
                let text = first_line(&spec[key]);
                let span = slide["spans"]
                    .as_array()
                    .expect("spans")
                    .iter()
                    .find(|s| s["text"].as_str().is_some_and(|t| t.starts_with(text)))
                    .expect("the title's text");
                let ascent = seats
                    .iter()
                    .find(|(k, _)| *k == key)
                    .and_then(|(_, a)| *a)
                    .expect("a seat");
                let (baseline, edge) = if key == "left" {
                    (read(span, "x"), read(read_box, "x"))
                } else {
                    (read(span, "y"), read(read_box, "y"))
                };
                if (TITLE_PAD_Y + ascent - (baseline - edge)).abs() > SEAT_TOLERANCE {
                    misses.push(format!(
                        "{}: {:.2}, PowerPoint {:.2}",
                        what(&format!("{key} title baseline")),
                        TITLE_PAD_Y + ascent,
                        baseline - edge
                    ));
                }
                if key == "left" {
                    near(
                        placed.x,
                        &read_box["x"],
                        &what("left title left"),
                        &mut misses,
                    );
                    near(
                        placed.w,
                        &read_box["w"],
                        &what("left title width"),
                        &mut misses,
                    );
                } else {
                    near(
                        placed.y,
                        &read_box["y"],
                        &what(&format!("{key} title top")),
                        &mut misses,
                    );
                    near(
                        placed.h,
                        &read_box["h"],
                        &what(&format!("{key} title height")),
                        &mut misses,
                    );
                }
            }
        }
    }
    assert!(slides > 230, "{slides} slides compared");
    assert!(
        misses.is_empty(),
        "{} misses:\n{}",
        misses.len(),
        misses.join("\n")
    );
}

/// The width of `span`'s box, px: the advances of all its glyphs, a trailing space's
/// included.
pub(super) fn span_width(span: &Value) -> f64 {
    span["w"].as_f64().expect("a span width")
}

/// The value labels up the left side start 6.5 pt in from the frame and end their offset
/// short of the plot, measured on their widths in PowerPoint's PDF, for labels of one to
/// six digits and two decimals in four faces at three sizes, a bar chart's category labels,
/// and labels in twelve East Asian faces.
#[test]
fn side_labels_stand_their_face_metric_offset_short_of_the_plot() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    let mut misses = Vec::new();
    let mut slides = 0;
    for deck in ["label-widths", "ea-label-faces"] {
        for (i, slide) in readings[deck]
            .as_array()
            .expect("slides")
            .iter()
            .enumerate()
        {
            let labels = &slide["spec"]["labels"];
            let size = labels["size"].as_f64().expect("a size") * 4.0 / 3.0;
            let metrics = ProbeFaces::metrics(labels["face"].as_str());
            let plot_x = slide["boxes"]["plot"]["x"].as_f64().expect("a plot");
            let left: Vec<&Value> = slide["spans"]
                .as_array()
                .expect("spans")
                .iter()
                .filter(|s| {
                    s["dir"][1].as_f64() == Some(0.0)
                        && s["x"].as_f64().expect("x") + span_width(s) < plot_x
                })
                .collect();
            let start = left
                .iter()
                .map(|s| s["x"].as_f64().expect("x"))
                .fold(f64::INFINITY, f64::min);
            let widest = left.iter().map(|s| span_width(s)).fold(0.0, f64::max);
            slides += 1;
            if (start - SIDE_LABEL_LEFT).abs() > TOLERANCE {
                misses.push(format!("{deck} slide {} start {start:.2}", i + 1));
            }
            let offset = side_label_offset(size, metrics);
            let read = plot_x - start - widest;
            if (offset - read).abs() > WIDTH_TOLERANCE {
                misses.push(format!(
                    "{deck} slide {}: offset {offset:.2}, PowerPoint {read:.2}",
                    i + 1
                ));
            }
        }
    }
    assert_eq!(slides, 80);
    assert!(
        misses.is_empty(),
        "{} misses:\n{}",
        misses.len(),
        misses.join("\n")
    );
}

/// PowerPoint lays labels out by widths of its own, which stand up to this far from the
/// glyph advances its PDF states.
pub(super) const WIDTH_TOLERANCE: f64 = 0.7;

/// A chart title breaks where the next word would take its text past four fifths of the
/// frame less the box's padding: every broken line of `title-wrap` and `title-wrap-narrow`
/// (one-letter words at 10 and 18 pt in 864 and 480 px frames) and `multi-line`'s long title
/// is within the limit, and the line with the next line's first word added is past it.
#[test]
fn a_chart_title_breaks_at_four_fifths_of_the_frame() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    let mut checked = 0;
    for (deck, slide) in [
        ("title-wrap", 0),
        ("title-wrap", 1),
        ("title-wrap-narrow", 0),
        ("title-wrap-narrow", 1),
        ("multi-line", 10),
    ] {
        let reading = &readings[deck][slide];
        let limit = CHART_TITLE_WRAP_SHARE * frame(deck).0 - 2.0 * TITLE_PAD_X;
        let box_w = reading["boxes"]["title"]["w"].as_f64().expect("a box");
        let lines = reading["spans"].as_array().expect("spans");
        // The box is the widest line without its trailing space, padded.
        let text_w = box_w - 2.0 * TITLE_PAD_X;
        assert!(
            text_w <= limit,
            "{deck} {slide}: {text_w:.2} over {limit:.2}"
        );
        // Each line with its trailing space and the next line's first word, at the next
        // line's mean advance per character.
        for pair in lines.windows(2) {
            let next = pair[1]["text"].as_str().expect("text");
            let word = next.split(' ').next().expect("a word");
            let per_char = span_width(&pair[1]) / next.chars().count() as f64;
            let with_word = span_width(&pair[0]) + per_char * word.chars().count() as f64;
            assert!(
                with_word > limit,
                "{deck} {slide}: {with_word:.2} within {limit:.2}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 3 + 5 + 6 + 5 + 2);
}

/// A chart title too long for its frame breaks into lines no wider than four fifths of the
/// frame less the box's padding, and its box stands their lines (`title-wrap`'s slides laid
/// out again, in the heuristic measurer's widths).
#[test]
fn a_long_chart_title_breaks_into_lines_within_the_limit() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    for deck in ["title-wrap", "title-wrap-narrow"] {
        for slide in readings[deck].as_array().expect("slides") {
            let (w, h) = frame(deck);
            let space = Rig::chart_space(&chart_part(&slide["spec"]));
            let rig = Rig::default();
            let data = rig.read(&space);
            let (layout, lines) = rig.with_text(&data, &ProbeFaces, None, |chart| {
                let text = chart
                    .chart_title_text(&chart.shown_title().expect("a title"), w)
                    .expect("a title");
                (
                    chart_layout(chart, w, h).expect("a layout"),
                    text.lines.len(),
                )
            });
            let title = layout.title.expect("a title box");
            assert!(lines > 1, "{deck}: {lines} line");
            assert!(
                title.w <= CHART_TITLE_WRAP_SHARE * w + 1e-9,
                "{deck}: {} wide in {w}",
                title.w
            );
        }
    }
}

/// A title paragraph whose `a:defRPr` states no `b` draws bold whatever else it states (a
/// size, a face, a fill, or all of them on the paragraph alone over a bare run), and one
/// stating `b="0"` regular, as the faces PowerPoint's PDF names for each slide of
/// `defrpr-bold` read.
#[test]
fn a_title_paragraph_stating_defaults_without_b_draws_bold() {
    let readings: Value = serde_json::from_str(READINGS).expect("the readings");
    let mut misses = Vec::new();
    let slides = readings["defrpr-bold"].as_array().expect("slides");
    for (i, slide) in slides.iter().enumerate() {
        let spec = &slide["spec"];
        let space = Rig::chart_space(&chart_part(spec));
        let rig = Rig::default();
        let data = rig.read(&space);
        let bold = rig.with_text(&data, &ProbeFaces, None, |chart| {
            let axis = chart
                .category_axis
                .as_ref()
                .filter(|a| a.title.is_some())
                .or(chart.value_axis.as_ref().filter(|a| a.title.is_some()));
            let typed = match (chart.shown_title(), axis) {
                (Some(t), _) => chart.chart_title_text(&t, FRAME.0),
                (None, Some(a)) => chart.axis_title_text(a, a.title.as_ref().expect("a title")),
                (None, None) => panic!("slide {} states no title", i + 1),
            }
            .expect("a title");
            typed.lines[0][0].run.props.bold.unwrap_or(false)
        });
        let font = slide["spans"][0]["font"].as_str().expect("a span font");
        if bold != font.contains("Bold") {
            misses.push(format!("slide {}: bold {bold}, PowerPoint {font}", i + 1));
        }
    }
    assert_eq!(slides.len(), 28);
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
