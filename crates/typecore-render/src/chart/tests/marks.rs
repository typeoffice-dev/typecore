//! Category gridlines and tick marks, legend keys, the round charts' squares, a source-linked
//! number format, an unstated tick mark and a combo's mid-category points.

use typecore_color::Rgb;
use typecore_model::chart::{
    AxisGroup, BarDirection, ChartAxis, ChartData, ChartDataLabels, ChartLegend, ChartType,
    LegendPosition, NumberFormat, OfPieType, TickMark,
};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::series_marks::run_width;
use super::{MAJOR_MARK, MINOR_MARK, named, shown_axis};
use crate::chart::radial::of_pie::of_pie_geometry;
use crate::chart::rig::{Rig, chart_data, fills, near, runs_of, segments, sized, stroked};
use crate::test_support::xml;

const W: f64 = 960.0;
const H: f64 = 540.0;

fn four_columns<'a>() -> ChartData<'a> {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[3.0, 4.0, 2.0, 5.0], "FF0000")],
    );
    c.categories = vec!["A".into(), "B".into(), "C".into(), "D".into()];
    c
}

/// The category axis's own gridlines, measured in PowerPoint 16.113.2 on four-category
/// column, bar and line charts: the major ones on the five slot boundaries, the plot's ends
/// included, the minor ones in the middle of each slot. Both axes are deleted here so every
/// line drawn is a gridline.
#[test]
fn category_gridlines_stand_on_the_slot_boundaries_and_middles() {
    let mut chart = four_columns();
    chart.value_axis = Some(ChartAxis {
        delete: Some(true),
        ..ChartAxis::default()
    });
    chart.category_axis = Some(ChartAxis {
        delete: Some(true),
        major_gridlines: true,
        minor_gridlines: true,
        ..ChartAxis::default()
    });
    for (bar_direction, chart_type, vertical) in [
        (Some(BarDirection::Col), ChartType::Bar, false),
        (Some(BarDirection::Bar), ChartType::Bar, true),
        (None, ChartType::Line, false),
    ] {
        let mut c = chart.clone();
        c.bar_direction = bar_direction;
        c.chart_type = chart_type;
        let drawn: Vec<_> = segments(&Rig::default().draw(&c, W, H))
            .into_iter()
            .filter(|l| l.4 == "000000" || l.4 == "BCBCBC")
            .collect();
        assert!(
            drawn
                .iter()
                .all(|l| if vertical { l.1 == l.3 } else { l.0 == l.2 })
        );
        let at = |l: &(f64, f64, f64, f64, String)| if vertical { l.1 } else { l.0 };
        let (lo, hi) = drawn.iter().fold((f64::MAX, f64::MIN), |(lo, hi), l| {
            (lo.min(at(l)), hi.max(at(l)))
        });
        let shares = |colour: &str| {
            let mut out: Vec<f64> = drawn
                .iter()
                .filter(|l| l.4 == colour)
                .map(|l| ((at(l) - lo) / (hi - lo) * 8.0).round() / 8.0)
                .collect();
            out.sort_by(f64::total_cmp);
            out
        };
        assert_eq!(
            shares("000000"),
            [0.0, 0.25, 0.5, 0.75, 1.0],
            "{chart_type:?} {bar_direction:?}"
        );
        assert_eq!(
            shares("BCBCBC"),
            [0.125, 0.375, 0.625, 0.875],
            "{chart_type:?} {bar_direction:?}"
        );
    }
}

/// `(share along the axis, from, to)` of each tick mark of `c`, across `vertical` for a bar
/// chart's axis up the side.
fn marks(c: &ChartData<'_>, vertical: bool) -> Vec<(f64, f64, f64)> {
    let lines: Vec<_> = segments(&Rig::default().draw(c, W, H))
        .into_iter()
        .filter(|l| if vertical { l.1 == l.3 } else { l.0 == l.2 })
        // A mark is a few pixels long; the axis lines run the plot.
        .filter(|l| (l.2 - l.0).abs() + (l.3 - l.1).abs() < 20.0)
        .map(|l| {
            if vertical {
                (l.1, l.0, l.2)
            } else {
                (l.0, l.1, l.3)
            }
        })
        .collect();
    let (lo, hi) = lines.iter().fold((f64::MAX, f64::MIN), |(lo, hi), m| {
        (lo.min(m.0), hi.max(m.0))
    });
    let mut out: Vec<(f64, f64, f64)> = lines
        .iter()
        .map(|m| {
            let share = ((m.0 - lo) / (hi - lo) * 24.0).round() / 24.0;
            (if vertical { 1.0 - share } else { share }, m.1, m.2)
        })
        .collect();
    out.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
    out
}

/// The shares of `drawn`'s marks running from `from` to `to` relative to the axis line at
/// `line`.
fn at(drawn: &[(f64, f64, f64)], line: f64, from: f64, to: f64) -> Vec<f64> {
    drawn
        .iter()
        .filter(|m| near(m.1 - line, from, 0.02) && near(m.2 - line, to, 0.02))
        .map(|m| m.0)
        .collect()
}

/// Where the level axis line of `c` stands.
fn line_y(c: &ChartData<'_>) -> f64 {
    segments(&Rig::default().draw(c, W, H))
        .iter()
        .find(|l| l.1 == l.3 && l.0 != l.2)
        .map(|l| l.1)
        .expect("the axis line")
}

/// PowerPoint 16.113.2 drew a category axis's major tick marks on its ticks, every
/// `tickMarkSkip`th from the first, and its minor ones halfway between two ticks and once
/// more at the axis's far end in category order; `out` away from the plot, `in` into it.
/// The value axis is deleted here, so every upright line is a tick mark.
#[test]
fn category_tick_marks_stand_on_the_ticks_and_between() {
    let (major, minor) = (MAJOR_MARK, MINOR_MARK);
    let mut chart = four_columns();
    chart.bar_direction = Some(BarDirection::Col);
    chart.value_axis = Some(ChartAxis {
        delete: Some(true),
        ..ChartAxis::default()
    });
    let axis = ChartAxis {
        delete: Some(false),
        major_tick_mark: Some(TickMark::Out),
        minor_tick_mark: Some(TickMark::In),
        ..ChartAxis::default()
    };
    chart.category_axis = Some(axis.clone());
    let base = line_y(&chart);
    let drawn = marks(&chart, false);
    assert_eq!(
        at(&drawn, base, 0.0, major),
        [0.0, 0.25, 0.5, 0.75, 1.0],
        "{drawn:?}"
    );
    assert_eq!(
        at(&drawn, base, -minor, 0.0),
        [0.125, 0.375, 0.625, 0.875, 1.0],
        "{drawn:?}"
    );
    assert_eq!(drawn.len(), 10);

    // A line chart draws the same marks; an area chart stating no `crossBetween` lays its
    // categories on the ticks, so its major marks stand on the four categories.
    for (chart_type, ticks) in [
        (ChartType::Line, vec![0.0, 0.25, 0.5, 0.75, 1.0]),
        (ChartType::Area, vec![0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]),
    ] {
        let mut other = chart.clone();
        other.chart_type = chart_type;
        other.bar_direction = None;
        let drawn = marks(&other, false);
        let got = at(&drawn, line_y(&other), 0.0, major);
        assert_eq!(got.len(), ticks.len(), "{chart_type:?} {drawn:?}");
        assert!(
            got.iter().zip(&ticks).all(|(a, b)| near(*a, *b, 0.03)),
            "{chart_type:?} {got:?}"
        );
    }

    // Every second major mark; the minor ones stay.
    let mut skipped = chart.clone();
    skipped.category_axis = Some(ChartAxis {
        tick_mark_skip: Some(2),
        ..axis.clone()
    });
    assert_eq!(
        at(&marks(&skipped, false), base, 0.0, major),
        [0.0, 0.5, 1.0]
    );

    // A `maxMin` axis puts the extra minor mark at the drawing's start.
    let mut reversed = chart.clone();
    reversed.category_axis = Some(ChartAxis {
        reverse_order: Some(true),
        ..axis.clone()
    });
    assert_eq!(
        at(&marks(&reversed, false), line_y(&reversed), -minor, 0.0),
        [0.0, 0.125, 0.375, 0.625, 0.875]
    );

    // A bar chart's category axis runs up the left: `out` points left, `cross` runs both
    // ways, and the extra minor mark is at the top.
    let mut bars = chart.clone();
    bars.bar_direction = Some(BarDirection::Bar);
    bars.category_axis = Some(ChartAxis {
        delete: Some(false),
        major_tick_mark: Some(TickMark::Cross),
        minor_tick_mark: Some(TickMark::Out),
        ..ChartAxis::default()
    });
    let drawn = marks(&bars, true);
    let longest = drawn
        .iter()
        .max_by(|p, q| (p.2 - p.1).abs().total_cmp(&(q.2 - q.1).abs()))
        .expect("a mark");
    let left = f64::midpoint(longest.1, longest.2);
    assert_eq!(
        at(&drawn, left, -major, major),
        [0.0, 0.25, 0.5, 0.75, 1.0],
        "{drawn:?}"
    );
    assert_eq!(
        at(&drawn, left, -minor, 0.0),
        [0.125, 0.375, 0.625, 0.875, 1.0],
        "{drawn:?}"
    );

    // A deleted axis draws none; one stating neither mark crosses.
    let mut deleted = chart.clone();
    deleted.category_axis = Some(ChartAxis {
        delete: Some(true),
        ..axis
    });
    assert!(segments(&Rig::default().draw(&deleted, W, H)).is_empty());
    let mut unstated = chart.clone();
    unstated.category_axis = Some(shown_axis());
    let drawn = marks(&unstated, false);
    assert_eq!(at(&drawn, base, -major, major).len(), 5, "{drawn:?}");
    assert_eq!(at(&drawn, base, -minor, minor).len(), 5, "{drawn:?}");
}

/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/side-legend`): the key of a
/// column, area or doughnut legend was a square 0.45 of the line of its names across, 5.49 pt under
/// 10 pt Calibri and 17.58 under 32.
#[test]
fn a_square_legend_key_scales_with_the_legend_text() {
    let large = sized(32);
    let side = |stated: bool| {
        let mut c = chart_data(ChartType::Bar, vec![named("One", &[3.0], "FF0000")]);
        c.legend = Some(ChartLegend {
            position: LegendPosition::R,
            overlay: Some(false),
            text_properties: stated.then_some(&large),
            ..ChartLegend::default()
        });
        fills(&Rig::default().draw(&c, W, H))
            .last()
            .map(|d| d.bounds.width)
            .expect("a key")
    };
    assert!(near(side(false), 7.32, 0.01), "{}", side(false));
    assert!(near(side(true), 23.44, 0.01), "{}", side(true));
}

/// Measured in PowerPoint 16.113 for Mac: a doughnut's ring filled the same centred square a
/// pie does, its hole the stated percentage of it, and a stated plot fill covers the square.
#[test]
fn a_doughnut_ring_fills_the_pie_square() {
    let yellow = xml::<a::SolidColorFillProperties>(
        r#"<a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill>"#,
    );
    let mut c = chart_data(
        ChartType::Doughnut,
        vec![named("One", &[25.0, 75.0], "000000")],
    );
    c.hole_size = Some(50.0);
    let slices = fills(&Rig::default().draw(&c, W, H));
    // The frame is 960 x 540 with no legend: the square is 510.67 px, its top at the
    // 14.667 px inset.
    let start = slices[0].points[0];
    assert!(
        near(start.0, 480.0, 0.01) && near(start.1, 14.67, 0.01),
        "{start:?}"
    );
    let reach = slices
        .iter()
        .map(|d| d.bounds.y + d.bounds.height)
        .fold(0.0, f64::max);
    assert!(near(reach, 525.33, 0.05), "{reach}");
    c.plot_area.fill = Some(Fill::Solid(&yellow));
    let plot = fills(&Rig::default().draw(&c, W, H))[0].bounds;
    assert!(
        near(plot.width, 510.67, 0.01) && near(plot.height, 510.67, 0.01),
        "{plot:?}"
    );
}

/// Measured in PowerPoint 16.113 for Mac: a pie-of-pie with `gapWidth` 100 and
/// `secondPieSize` 75 put the first pie's centre at 211 px with a 196.3 px radius and the
/// second's at 751 px with 147.2 px; a bar-of-pie drew its pie 510.7 px across from x 42 and
/// its bar 191.5 x 383 px at x 679.9. Both pies start their first slices half the other
/// slice's angle below three o'clock.
#[test]
fn an_of_pie_chart_sizes_and_centres_its_two_plots() {
    let mut c = chart_data(
        ChartType::OfPie,
        vec![named("One", &[18.0, 24.0, 21.0, 30.0], "000000")],
    );
    c.split_pos = Some(2.0);
    c.gap_width = Some(100.0);
    c.second_pie_size = Some(75.0);
    let g = of_pie_geometry(&c, (14.7, 14.7, 883.6, 510.7));
    assert!(
        near(g.cx, 211.0, 0.5) && near(g.radius, 196.3, 0.5),
        "{g:?}"
    );
    assert!(near(g.second_x + g.second_w / 2.0, 751.0, 0.5) && near(g.second_w / 2.0, 147.2, 0.5));
    c.of_pie_type = Some(OfPieType::Bar);
    let g = of_pie_geometry(&c, (14.7, 14.7, 883.6, 510.7));
    assert!(
        near(g.cx - g.radius, 42.0, 0.5) && near(g.second_x, 679.9, 0.5),
        "{g:?}"
    );
    assert!(
        near(g.second_w, 191.5, 0.5) && near(g.second_h, 383.0, 0.5),
        "{g:?}"
    );

    // The first slice starts half the other slice's angle below three o'clock: 51 of 93 is
    // 98.7 degrees. The other slice takes the colour after the last point's.
    c.of_pie_type = Some(OfPieType::Pie);
    let slices = fills(&Rig::default().draw(&c, W, H));
    assert_eq!(slices.len(), 5);
    let start = 51.0 / 93.0 * std::f64::consts::PI;
    let g = of_pie_geometry(&c, (14.667, 14.667, 930.667, 510.667));
    let edge = slices[0].points[1];
    assert!(
        near(edge.0, g.cx + g.radius * libm::cos(start), 0.01),
        "{edge:?}"
    );
    assert!(
        near(edge.1, g.cy + g.radius * libm::sin(start), 0.01),
        "{edge:?}"
    );
}

/// The text of the value label of `c`.
pub(super) fn value_label(c: &ChartData<'_>, text: &str) -> usize {
    runs_of(&Rig::default().draw_text(c, W, H), text).len()
}

#[test]
fn a_label_linked_to_its_source_is_written_by_the_format_of_the_cells() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[0.125], "FF0000")]);
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        number_format: Some(NumberFormat {
            format_code: "0.000".to_owned(),
            source_linked: Some(true),
        }),
        ..ChartDataLabels::default()
    });
    assert_eq!(value_label(&c, "0.125"), 1);
    c.series[0].value_formats.shared = Some("0.0%".to_owned());
    assert_eq!(value_label(&c, "12.5%"), 1);
}

/// A value axis that states no `c:majorTickMark` draws its marks across its line, as
/// PowerPoint for Mac 16.113 did; one stating `out` draws them outside only.
#[test]
fn an_unstated_major_tick_mark_crosses_the_axis() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[3.0, 4.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        delete: Some(false),
        minor_tick_mark: Some(TickMark::None),
        ..ChartAxis::default()
    });
    let spans = |c: &ChartData<'_>| -> Vec<f64> {
        segments(&Rig::default().draw(c, W, H))
            .iter()
            .filter(|l| l.1 == l.3)
            .map(|l| l.2 - l.0)
            .filter(|len| near(*len, 2.0 * MAJOR_MARK, 0.02) || near(*len, MAJOR_MARK, 0.01))
            .collect()
    };
    let crossing = spans(&c);
    assert!(
        !crossing.is_empty() && crossing.iter().all(|l| near(*l, 2.0 * MAJOR_MARK, 0.02)),
        "{crossing:?}"
    );
    if let Some(axis) = c.value_axis.as_mut() {
        axis.major_tick_mark = Some(TickMark::Out);
    }
    let outside = spans(&c);
    assert!(
        !outside.is_empty() && outside.iter().all(|l| near(*l, MAJOR_MARK, 0.01)),
        "{outside:?}"
    );
}

/// PowerPoint for Mac 16.113 drew a column-and-line combo with each category label, each
/// line point and each bar's middle at the same x, the middle of the category's slot, and
/// each bar 1 / 2.5 of the slot wide at the default gap of 150 %.
#[test]
fn a_combo_lines_its_points_bars_and_labels_up_mid_category() {
    let mut bar = named("Bars", &[18.0, 24.0, 21.0], "FF0000");
    bar.sub_chart_type = Some(ChartType::Bar);
    let mut trend = named("Line", &[12.0, 9.0, 15.0], "0000FF");
    trend.sub_chart_type = Some(ChartType::Line);
    trend.axis_group = Some(AxisGroup::Secondary);
    let mut c = chart_data(ChartType::Bar, vec![bar, trend]);
    c.is_combo = true;
    let items = Rig::default().draw_text(&c, W, H);
    let points: Vec<f64> = stroked(&items, "0000FF")[0]
        .points
        .iter()
        .map(|p| p.0)
        .collect();
    let bars: Vec<(f64, f64)> = fills(&items)
        .iter()
        .filter(|d| d.fill.is_some_and(|f| f.rgb == Rgb::new(0xFF, 0, 0)))
        .map(|d| (d.bounds.x, d.bounds.width))
        .collect();
    let labels: Vec<f64> = ["A", "B", "C"]
        .iter()
        .map(|t| {
            let run = &runs_of(&items, t)[0];
            // A run's pen starts at its left; the label is centred on its middle.
            run.x + run_width(&items, t) / 2.0
        })
        .collect();
    assert_eq!((points.len(), bars.len()), (3, 3));
    let slot = labels[1] - labels[0];
    for i in 0..3 {
        let (bx, bw) = bars[i];
        assert!(near(points[i], labels[i], 0.5), "{points:?} {labels:?}");
        assert!(near(bx + bw / 2.0, labels[i], 0.5), "{bars:?} {labels:?}");
        assert!(near(bw, slot / 2.5, 0.33), "{bars:?}");
    }
}
