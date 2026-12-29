//! Data labels, where they stand and how they wrap, the 3D bubble's dome and the legend's rows
//! (`chart-text.pptx`).

use std::sync::Arc;

use typecore_draw::{Item, Primitive};
use typecore_model::chart::{
    ChartData, ChartDataLabel, ChartDataLabels, ChartDataPoint, ChartLegend, ChartType,
    LabelPosition, LegendPosition, ManualLayout,
};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::named;
use crate::chart::rig::{
    Rig, body, chart_data, fills, hex, last_width, near, runs, runs_of, sized, stroked,
};
use crate::test_support::xml;

const W: f64 = 960.0;
const H: f64 = 540.0;

fn bubbles<'a>() -> ChartData<'a> {
    let mut c = chart_data(
        ChartType::Bubble,
        vec![named("One", &[10.0, 20.0], "FF8800")],
    );
    c.series[0].x_values = Some(vec![1.0, 2.0]);
    c.series[0].bubble_sizes = Some(vec![100.0, 400.0]);
    c
}

/// The filled paths of `c` but for the domed bubbles, and its domed bubbles: the groups a
/// lit face's filter shades.
fn bubble_kinds(c: &ChartData<'_>) -> (usize, usize) {
    fn lit(items: &[Item]) -> usize {
        items
            .iter()
            .map(|i| match i {
                Item::Group(g) => {
                    let own = g.filter.as_ref().is_some_and(|f| {
                        f.primitives()
                            .iter()
                            .any(|p| matches!(p, Primitive::ComponentTransfer { .. }))
                    });
                    usize::from(own) + lit(&g.items)
                }
                _ => 0,
            })
            .sum()
    }
    let items = Rig::default().draw(c, W, H);
    let domed = lit(&items);
    (fills(&items).len() - domed, domed)
}

/// PowerPoint 16.114 for Mac drew a `c:bubble3D` bubble as an ellipse domed by a circle
/// bevel as deep as its radius, lit by a three-point rig in `warmMatte`
/// (`testing/powerpoint-probes/unprobed-rows`, `bubble-3d` and `bubble-match`): each 3D
/// bubble is a lit face, the flat ones plain circles.
#[test]
fn a_three_d_bubble_is_domed_and_lit_the_flat_one_is_not() {
    let mut c = bubbles();
    assert_eq!(bubble_kinds(&c), (2, 0));
    c.series[0].bubble_3d = Some(true);
    assert_eq!(bubble_kinds(&c).1, 2);
}

/// Two domed bubbles against one.
#[test]
fn a_points_own_bubble_3d_answers_for_that_point_over_the_series() {
    let mut c = bubbles();
    c.series[0].bubble_3d = Some(true);
    assert_eq!(bubble_kinds(&c).1, 2);
    c.series[0].data_points = vec![ChartDataPoint {
        idx: 1,
        bubble_3d: Some(false),
        ..ChartDataPoint::default()
    }];
    assert_eq!(bubble_kinds(&c).1, 1);
}

fn labelled_columns<'a>(
    position: Option<LabelPosition>,
    size: Option<&'a a::TextBody>,
) -> ChartData<'a> {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("S", &[33.0, 47.0, 19.0], "2E75B6")],
    );
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        position,
        text_properties: size,
        ..ChartDataLabels::default()
    });
    c
}

/// The baseline of the last run of `c` saying `text`, drawn in DejaVu Sans.
fn text_y(c: &ChartData<'_>, text: &str) -> f64 {
    runs_of(&Rig::default().draw_text(c, W, H), text)
        .last()
        .map_or(f64::NAN, |r| r.y)
}

/// `chart-text.pptx` slide 5: a 10 pt label of a clustered column stood 8.7 px over the
/// column's end at `outEnd` and 19.5 px under it at `inEnd`, whatever its text said;
/// `inBase` mirrors `outEnd` at the foot and `ctr` stands in the middle.
#[test]
fn the_label_position_places_a_column_label_by_its_box() {
    let out = text_y(&labelled_columns(Some(LabelPosition::OutEnd), None), "33");
    let inside = text_y(&labelled_columns(Some(LabelPosition::InEnd), None), "33");
    let base = text_y(&labelled_columns(Some(LabelPosition::InBase), None), "33");
    let ctr = text_y(&labelled_columns(Some(LabelPosition::Ctr), None), "33");
    let default = text_y(&labelled_columns(None, None), "33");
    assert!(near(inside - out, 28.5, 1.5), "{out} {inside}");
    assert!(near(default, out, 1e-9));
    let tip = out + 8.9;
    let foot = base + 8.9;
    assert!(foot > tip + 100.0);
    assert!(
        near(ctr - f64::midpoint(tip, foot), 4.6, 1.0),
        "{ctr} {tip} {foot}"
    );
}

/// The offsets grow with the label: a 24 pt one stood 14.3 px over the column, a 10 pt one
/// 8.9.
#[test]
fn a_larger_label_stands_further_from_its_mark() {
    let ten = sized(10);
    let twenty_four = sized(24);
    let by = text_y(
        &labelled_columns(Some(LabelPosition::OutEnd), Some(&ten)),
        "19",
    ) - text_y(
        &labelled_columns(Some(LabelPosition::OutEnd), Some(&twenty_four)),
        "19",
    );
    assert!(near(by, 5.4, 0.8), "{by}");
}

/// Bold and italic come from the label's own text, and the size too.
#[test]
fn a_label_draws_in_the_weight_and_posture_its_text_states() {
    let styled = body(
        r#"<a:txBody><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1400" b="1" i="1"/></a:pPr><a:endParaRPr/></a:p></a:txBody>"#,
    );
    let c = labelled_columns(Some(LabelPosition::OutEnd), Some(&styled));
    let look = Rig::default().with(&c, |chart| chart.body_look(Some(&styled)).expect("a look"));
    assert!(look.bold && look.italic && near(look.size_pt, 14.0, 1e-9));
    assert!(near(
        runs_of(&Rig::default().draw_text(&c, W, H), "33")
            .last()
            .map_or(0.0, |r| r.size),
        18.67,
        0.01
    ));
}

/// `chart-text.pptx` slide 14: a label's fill and outline are drawn behind its text, 4 px
/// wider each side.
#[test]
fn a_label_fill_is_drawn_behind_the_text() {
    let yellow = xml::<a::SolidColorFillProperties>(
        r#"<a:solidFill><a:srgbClr val="FFF2CC"/></a:solidFill>"#,
    );
    let mut c = labelled_columns(Some(LabelPosition::OutEnd), None);
    if let Some(labels) = c.data_labels.as_mut() {
        labels.look.fill = Some(Fill::Solid(&yellow));
    }
    let items = Rig::default().draw_text(&c, W, H);
    let boxes: Vec<_> = fills(&items)
        .into_iter()
        .filter(|d| hex(d) == "FFF2CC")
        .collect();
    assert_eq!(boxes.len(), 3);
    let text = last_width(&items, "19");
    assert!(
        near(boxes[2].bounds.width, text + 8.0, 3.0),
        "{:?} {text}",
        boxes[2].bounds
    );
}

/// `chart-text.pptx` slide 12: a label wraps where its line would pass a fifth of the
/// chart's width, and a wrapped label's lines stand one line apart.
#[test]
fn a_long_label_wraps_into_lines() {
    let long = "Alpha beta gamma delta epsilon zeta eta theta iota kappa lambda";
    let text = body(&format!(
        r#"<a:txBody><a:bodyPr/><a:p><a:r><a:t>{long}</a:t></a:r></a:p></a:txBody>"#
    ));
    let mut c = labelled_columns(Some(LabelPosition::OutEnd), None);
    if let Some(labels) = c.data_labels.as_mut() {
        labels.per_point = Arc::from([ChartDataLabel {
            idx: 0,
            text: Some(&text),
            labels: ChartDataLabels {
                show_value: Some(true),
                ..ChartDataLabels::default()
            },
            ..ChartDataLabel::default()
        }]);
    }
    let drawn = runs(&Rig::default().draw_text(&c, W, H));
    assert!(!drawn.iter().any(|r| r.text == long));
    let lines: Vec<f64> = drawn
        .iter()
        .filter(|r| {
            !r.text.is_empty() && r.text.split(' ').all(|w| long.split(' ').any(|l| l == w))
        })
        .map(|r| r.y)
        .collect();
    assert!(lines.len() >= 2, "{drawn:?}");
    assert!(lines[1] > lines[0], "{lines:?}");
}

fn pie_with_labels<'a>(position: Option<LabelPosition>) -> ChartData<'a> {
    let mut c = chart_data(
        ChartType::Pie,
        vec![named("S", &[30.0, 42.0, 18.0, 36.0], "2E75B6")],
    );
    c.categories = vec!["A".into(), "B".into(), "C".into(), "D".into()];
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        position,
        ..ChartDataLabels::default()
    });
    c
}

/// `chart-text.pptx` slide 10: a pie whose labels may stand outside it keeps 13/15 of its
/// radius; one whose labels stand in it keeps all.
#[test]
fn a_pie_with_labels_outside_is_smaller() {
    let radius = |c: &ChartData<'_>| {
        let slice = &fills(&Rig::default().draw(c, W, H))[0];
        let (cx, cy) = slice.points[0];
        let (x, y) = slice.points[1];
        libm::hypot(x - cx, y - cy)
    };
    let ctr = radius(&pie_with_labels(Some(LabelPosition::Ctr)));
    let best = radius(&pie_with_labels(None));
    let out = radius(&pie_with_labels(Some(LabelPosition::OutEnd)));
    assert!(near(best / ctr, 13.0 / 15.0, 1e-3), "{ctr} {best}");
    assert!(near(best, out, 1e-9));
}

/// Slide 10: `ctr` puts a pie label half way along its slice's middle, `outEnd` outside the
/// rim; the first slice leans up and right, so its outside label is higher.
#[test]
fn a_pie_label_stands_by_its_position() {
    let ctr = text_y(&pie_with_labels(Some(LabelPosition::Ctr)), "30");
    let out = text_y(&pie_with_labels(Some(LabelPosition::OutEnd)), "30");
    assert!(out < ctr - 20.0, "{out} {ctr}");
}

/// Slide 13: a label dragged off its slice is joined to it by a black polyline that ends
/// level with the label.
#[test]
fn a_moved_pie_label_has_a_two_stroke_leader_line() {
    let mut c = pie_with_labels(Some(LabelPosition::OutEnd));
    if let Some(labels) = c.data_labels.as_mut() {
        labels.show_leader_lines = Some(true);
        labels.per_point = Arc::from([ChartDataLabel {
            idx: 0,
            layout: Some(ManualLayout {
                x: Some(0.12),
                y: Some(-0.10),
                ..ManualLayout::default()
            }),
            labels: ChartDataLabels {
                show_value: Some(true),
                position: Some(LabelPosition::OutEnd),
                ..ChartDataLabels::default()
            },
            ..ChartDataLabel::default()
        }]);
    }
    let leaders: Vec<_> = stroked(&Rig::default().draw_text(&c, W, H), "000000")
        .into_iter()
        .filter(|d| d.fill.is_none() && d.points.len() == 3)
        .collect();
    assert_eq!(leaders.len(), 1);
    let p = &leaders[0].points;
    assert!(near(p[1].1, p[2].1, 1e-9), "{p:?}");
}

/// The labels of a doughnut, an area and a radar: `chart-text.pptx` slide 11 drew each.
#[test]
fn doughnut_area_and_radar_charts_draw_their_labels() {
    for chart_type in [ChartType::Doughnut, ChartType::Area, ChartType::Radar] {
        let mut c = chart_data(chart_type, vec![named("S", &[33.0, 47.0, 19.0], "2E75B6")]);
        c.data_labels = Some(ChartDataLabels {
            show_value: Some(true),
            ..ChartDataLabels::default()
        });
        let drawn: Vec<String> = runs(&Rig::default().draw_text(&c, W, H))
            .into_iter()
            .map(|r| r.text)
            .collect();
        for value in ["33", "47", "19"] {
            assert!(
                drawn.contains(&value.to_owned()),
                "{chart_type:?}: {drawn:?}"
            );
        }
    }
}

/// `chart-text.pptx` slides 9 and 11: scatter, bubble and combo series draw their labels
/// too.
#[test]
fn scatter_bubble_and_combo_charts_draw_their_labels() {
    let labels = || {
        Some(ChartDataLabels {
            show_value: Some(true),
            ..ChartDataLabels::default()
        })
    };
    let mut scatter = chart_data(
        ChartType::Scatter,
        vec![named("S", &[33.0, 47.0, 19.0], "2E75B6")],
    );
    scatter.series[0].x_values = Some(vec![1.0, 2.0, 3.0]);
    scatter.data_labels = labels();
    let mut bubble = chart_data(
        ChartType::Bubble,
        vec![named("S", &[33.0, 47.0, 19.0], "2E75B6")],
    );
    bubble.series[0].x_values = Some(vec![1.0, 2.0, 3.0]);
    bubble.series[0].bubble_sizes = Some(vec![10.0, 20.0, 15.0]);
    bubble.data_labels = labels();
    let mut combo = chart_data(
        ChartType::Bar,
        vec![
            named("Bars", &[33.0, 47.0, 19.0], "2E75B6"),
            named("Line", &[12.0, 28.0, 36.0], "ED7D31"),
        ],
    );
    combo.is_combo = true;
    combo.series[0].sub_chart_type = Some(ChartType::Bar);
    combo.series[1].sub_chart_type = Some(ChartType::Line);
    combo.data_labels = labels();
    for (name, c, values) in [
        ("scatter", scatter, vec!["33", "47", "19"]),
        ("bubble", bubble, vec!["33", "47", "19"]),
        ("combo", combo, vec!["33", "47", "19", "28", "36"]),
    ] {
        let drawn: Vec<String> = runs(&Rig::default().draw_text(&c, W, H))
            .into_iter()
            .map(|r| r.text)
            .collect();
        for value in values {
            assert!(drawn.contains(&value.to_owned()), "{name}: {drawn:?}");
        }
    }
}

/// A legend row is 0.99 of its text's line and 6 pt tall: PowerPoint 16.114 for Mac stood the keys of
/// a legend in Calibri 24.11 px apart at 10 pt, 46.67 at 24 and 78.89 at 44
/// (`testing/powerpoint-probes/side-legend`).
#[test]
fn a_legend_row_is_as_tall_as_its_text() {
    let pitch = |size: u32| {
        let text = sized(size);
        let mut c = chart_data(
            ChartType::Bar,
            vec![
                named("First", &[33.0, 47.0, 19.0], "2E75B6"),
                named("Second", &[12.0, 28.0, 36.0], "ED7D31"),
            ],
        );
        c.legend = Some(ChartLegend {
            position: LegendPosition::R,
            text_properties: Some(&text),
            ..ChartLegend::default()
        });
        let keys = fills(&Rig::default().draw(&c, W, H));
        let middle = |hex_: &str| {
            let key = keys.iter().rfind(|d| hex(d) == hex_).expect("a key").bounds;
            key.y + key.height / 2.0
        };
        middle("ED7D31") - middle("2E75B6")
    };
    for (size, apart) in [(10, 24.11), (24, 46.67), (44, 78.89)] {
        assert!(near(pitch(size), apart, 0.02), "{size} pt: {}", pitch(size));
    }
}

/// A label's legend key, as PowerPoint 16.113.4 for Mac drew a column chart's 14 pt labels
/// (`testing/powerpoint-probes/ppt-findings`, `label-key-14`): a square 0.549 of the size in
/// the series' colour, centred on the line, the label placed as a box of the key, 1.5 pt and
/// its text, the text starting half a key and 2.25 pt past the key.
#[test]
fn a_label_shows_its_key_before_its_text() {
    let fourteen = sized(14);
    let keyed = |key: bool| {
        let mut c = labelled_columns(None, Some(&fourteen));
        if let Some(labels) = c.data_labels.as_mut() {
            labels.show_legend_key = Some(key);
        }
        Rig::default().draw_text(&c, W, H)
    };
    let (with, without) = (keyed(true), keyed(false));
    let side = 0.549 * 14.0 * 96.0 / 72.0;
    let squares: Vec<_> = fills(&with)
        .into_iter()
        .filter(|d| hex(d) == "2E75B6" && near(d.bounds.width, side, 1e-6))
        .collect();
    assert_eq!(squares.len(), 3, "a key for each point");
    assert!(near(squares[0].bounds.height, side, 1e-6));
    assert!(
        !fills(&without)
            .iter()
            .any(|d| hex(d) == "2E75B6" && near(d.bounds.width, side, 1e-6))
    );
    let text = runs_of(&with, "33")[0].clone();
    let plain = runs_of(&without, "33")[0].clone();
    let width = last_width(&with, "33");
    let key = &squares[0].bounds;
    assert!(
        near(text.x - key.x, 1.5 * side + 3.0, 1e-6),
        "{} {}",
        text.x,
        key.x
    );
    let centre = plain.x + width / 2.0;
    assert!(
        near(key.x + (side + 2.0 + width) / 2.0, centre, 1e-6),
        "{key:?} {centre}"
    );
    assert!(
        key.y < text.y && key.y + side < text.y + 1.0,
        "{key:?} {}",
        text.y
    );
}
