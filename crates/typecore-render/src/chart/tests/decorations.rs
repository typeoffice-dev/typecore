//! Drop lines, high-low lines and up-down bars, error bars, inverted bars, data labels,
//! trendline labels, the legend's overlay and entries, the data table, blanks and the
//! bubble chart's own properties.

use std::sync::Arc;

use typecore_color::Rgb;
use typecore_draw::Item;
use typecore_model::chart::{
    BubbleSizeRepresents, ChartAxis, ChartData, ChartDataLabel, ChartDataLabels, ChartDataPoint,
    ChartDataTable, ChartErrorBars, ChartLegend, ChartLegendEntry, ChartLines, ChartTrendline,
    ChartType, ChartUpDownBars, CrossBetween, DisplayBlanksAs, ErrorBarType, ErrorValueType,
    LegendPosition, ManualLayout, TrendlineType,
};

use super::named;
use crate::chart::rig::{
    Drawn, Rig, body, chart_data, colour, filled_in, fills, hex, line, near, paths, runs, segments,
    settled, stroked, unstate,
};

const W: f64 = 960.0;
const H: f64 = 540.0;

fn two_series_bar<'a>() -> ChartData<'a> {
    chart_data(
        ChartType::Bar,
        vec![
            named("One", &[10.0, 20.0, 30.0], "FF0000"),
            named("Two", &[5.0, 15.0, 25.0], "00FF00"),
        ],
    )
}

fn texts(c: &ChartData<'_>) -> Vec<String> {
    runs(&Rig::default().draw_text(c, W, H))
        .into_iter()
        .map(|r| r.text)
        .collect()
}

#[test]
fn drop_lines_hi_low_lines_and_up_down_bars_are_drawn_when_stated() {
    let base = chart_data(
        ChartType::Line,
        vec![
            named("One", &[10.0, 30.0, 20.0], "FF0000"),
            named("Two", &[20.0, 10.0, 30.0], "00FF00"),
        ],
    );
    let lines = |c: &ChartData<'_>| segments(&Rig::default().draw(c, W, H)).len();
    let filled = |c: &ChartData<'_>| fills(&Rig::default().draw(c, W, H)).len();
    let (before_lines, before_fills) = (lines(&base), filled(&base));
    let black = |c: &ChartData<'_>| stroked(&Rig::default().draw(c, W, H), "000000").len();
    let mut dropped = base.clone();
    dropped.drop_lines = Some(ChartLines::default());
    assert_eq!(lines(&dropped), before_lines + 3);
    assert_eq!(black(&dropped), black(&base) + 3);
    let mut hi_low = base.clone();
    hi_low.hi_low_lines = Some(ChartLines::default());
    assert_eq!(lines(&hi_low), before_lines + 3);
    let mut up_down = base.clone();
    up_down.up_down_bars = Some(ChartUpDownBars::default());
    assert_eq!(filled(&up_down), before_fills + 3);
    let drawn: Vec<String> = fills(&Rig::default().draw(&up_down, W, H))
        .iter()
        .map(hex)
        .collect();
    assert!(drawn.contains(&"F9F9F9".to_owned()) && drawn.contains(&"3F3F3F".to_owned()));
}

/// PowerPoint 16.113 for Mac drew a line chart's up-down bars a category slot wide divided
/// by one plus the gap: the distance from one point to the next over 2.5 at the gap of
/// 150 %, with the points mid-category (`between`) and on the edges (`midCat`) alike, where
/// 16.114 stood the bars of the end points against the sides of the plot.
#[test]
fn up_down_bars_take_the_slot_between_two_points() {
    for cross in [CrossBetween::Between, CrossBetween::MidCat] {
        let mut c = chart_data(
            ChartType::Line,
            vec![
                named("Open", &[42.0, 55.0, 57.0, 48.0], "FF0000"),
                named("Close", &[45.0, 50.0, 43.0, 52.0], "00FF00"),
            ],
        );
        c.categories = ["Q1", "Q2", "Q3", "Q4"].map(str::to_owned).to_vec();
        c.up_down_bars = Some(ChartUpDownBars::default());
        c.value_axis = Some(ChartAxis {
            cross_between: Some(cross),
            ..ChartAxis::default()
        });
        let mut bars: Vec<(f64, f64)> = fills(&Rig::default().draw(&c, W, H))
            .iter()
            .filter(|d| hex(d) == "F9F9F9" || hex(d) == "3F3F3F")
            .map(|d| (d.bounds.x, d.bounds.width))
            .collect();
        bars.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(bars.len(), 4, "{cross:?}");
        let slot = bars[2].0 - bars[1].0;
        // The sides stand on the 0.32 px grid, so a distance of two is as much more or less.
        let grid = 0.33;
        assert!(
            bars.iter().all(|b| near(b.1 * 2.5, slot, 3.5 * grid)),
            "{cross:?} {bars:?}"
        );
        let end = bars[1].0 - bars[0].0;
        let against = if cross == CrossBetween::MidCat {
            slot - bars[0].1 / 2.0
        } else {
            slot
        };
        assert!(near(end, against, 2.5 * grid), "{cross:?} {bars:?}");
    }
}

/// Three points, two directions, a stem and a cap each; a plus-only bar with no end cap is
/// one stem a point.
#[test]
fn error_bars_are_drawn_for_each_value_type() {
    let mut base = chart_data(
        ChartType::Bar,
        vec![named("One", &[10.0, 20.0, 30.0], "FF0000")],
    );
    // The bars do not widen a stated axis, whose gridlines are counted with them.
    base.value_axis = Some(ChartAxis {
        delete: Some(false),
        min: Some(0.0),
        max: Some(40.0),
        ..ChartAxis::default()
    });
    let lines = |c: &ChartData<'_>| segments(&Rig::default().draw(c, W, H)).len();
    let before = lines(&base);
    for value_type in [
        ErrorValueType::FixedValue,
        ErrorValueType::Percentage,
        ErrorValueType::StandardDeviation,
        ErrorValueType::StandardError,
        ErrorValueType::Custom,
    ] {
        let mut c = base.clone();
        c.series[0].error_bars = vec![ChartErrorBars {
            value_type: Some(value_type),
            value: Some(5.0),
            plus: vec![1.0, 2.0, 3.0],
            minus: vec![1.0, 2.0, 3.0],
            ..ChartErrorBars::default()
        }];
        assert_eq!(lines(&c), before + 12, "{value_type:?}");
    }
    let mut plus_only = base.clone();
    plus_only.series[0].error_bars = vec![ChartErrorBars {
        bar_type: Some(ErrorBarType::Plus),
        value_type: Some(ErrorValueType::FixedValue),
        value: Some(5.0),
        no_end_cap: Some(true),
        ..ChartErrorBars::default()
    }];
    assert_eq!(lines(&plus_only), before + 3);
}

#[test]
fn a_negative_bar_takes_the_inverted_fill_unless_told_not_to() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, -10.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        delete: Some(false),
        min: Some(-20.0),
        max: Some(20.0),
        ..ChartAxis::default()
    });
    let reds = |c: &ChartData<'_>| {
        fills(&Rig::default().draw(c, W, H))
            .iter()
            .filter(|d| hex(d) == "FF0000")
            .count()
    };
    c.series[0].invert_if_negative = Some(false);
    assert_eq!(reds(&c), 2);
    c.series[0].invert_if_negative = Some(true);
    assert_eq!(reds(&c), 1);
    c.series[0].invert_if_negative = None;
    assert_eq!(reds(&c), 1);
    let drawn = paths(&Rig::default().draw(&c, W, H));
    let inverted = drawn
        .iter()
        .find(|d| d.fill.is_some() && hex(d) == "FFFFFF");
    let inverted = inverted.expect("an inverted bar").bounds;
    let line = drawn
        .iter()
        .find(|d| d.fill.is_none() && d.bounds == inverted)
        .expect("its line");
    let (color, width) = line.stroke.expect("a stroke");
    assert_eq!((color.rgb, width), (Rgb::new(0, 0, 0), 1.0));
}

#[test]
fn a_point_label_can_differ_from_the_rest_or_be_deleted() {
    let peak = body(r#"<a:txBody><a:bodyPr/><a:p><a:r><a:t>Peak</a:t></a:r></a:p></a:txBody>"#);
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[11.0, 23.0, 37.0], "FF0000")],
    );
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        ..ChartDataLabels::default()
    });
    assert!(texts(&c).contains(&"11".to_owned()));
    if let Some(labels) = c.data_labels.as_mut() {
        labels.per_point = Arc::from([
            ChartDataLabel {
                idx: 0,
                labels: ChartDataLabels {
                    delete: Some(true),
                    ..ChartDataLabels::default()
                },
                ..ChartDataLabel::default()
            },
            ChartDataLabel {
                idx: 2,
                text: Some(&peak),
                ..ChartDataLabel::default()
            },
        ]);
    }
    let after = texts(&c);
    assert!(!after.contains(&"11".to_owned()));
    assert!(after.contains(&"23".to_owned()) && after.contains(&"Peak".to_owned()));
}

#[test]
fn show_bubble_size_puts_the_size_in_the_label() {
    let mut c = chart_data(ChartType::Bubble, vec![named("One", &[10.0], "FF8800")]);
    c.series[0].x_values = Some(vec![1.0]);
    c.series[0].bubble_sizes = Some(vec![120.0]);
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        ..ChartDataLabels::default()
    });
    assert!(!texts(&c).contains(&"10, 120".to_owned()));
    if let Some(labels) = c.data_labels.as_mut() {
        labels.show_bubble_size = Some(true);
    }
    assert!(texts(&c).contains(&"10, 120".to_owned()));
}

/// Its line is the one the chart style joins parts of a plot with, black where neither a style nor a theme
/// says else.
#[test]
fn a_moved_label_takes_a_leader_line_when_asked() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0], "FF0000")]);
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        per_point: Arc::from([ChartDataLabel {
            idx: 0,
            layout: Some(ManualLayout {
                x: Some(0.2),
                y: Some(0.2),
                ..ManualLayout::default()
            }),
            ..ChartDataLabel::default()
        }]),
        ..ChartDataLabels::default()
    });
    // The only line of the chart that is neither level nor upright.
    let leaders = |c: &ChartData<'_>| {
        let lines = stroked(&Rig::default().draw_text(c, W, H), "000000");
        let slanted = |d: &&Drawn| d.bounds.width > 1.0 && d.bounds.height > 1.0;
        lines.iter().filter(slanted).count()
    };
    assert_eq!(leaders(&c), 0);
    if let Some(labels) = c.data_labels.as_mut() {
        labels.show_leader_lines = Some(true);
    }
    assert_eq!(leaders(&c), 1);
}

/// Categories count from 1, so values 1 to 4 fit y = x, whose zero intercept the equation
/// leaves out; a forecast runs the line past the data.
#[test]
fn a_trendline_draws_its_equation_and_runs_past_the_data() {
    let green = line(r#"<a:ln><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill></a:ln>"#);
    let mut s = named("One", &[1.0, 2.0, 3.0, 4.0], "000000");
    s.trendlines = vec![ChartTrendline {
        trendline_type: TrendlineType::Linear,
        line: Some(&green),
        ..ChartTrendline::default()
    }];
    let mut c = chart_data(ChartType::Line, vec![s]);
    c.categories = vec!["A".into(), "B".into(), "C".into(), "D".into()];
    let reach = |c: &ChartData<'_>| {
        stroked(&Rig::default().draw(c, W, H), "00FF00")
            .iter()
            .map(|d| d.bounds.x + d.bounds.width)
            .fold(f64::MIN, f64::max)
    };
    assert!(!texts(&c).iter().any(|t| t.contains("R²")));
    let before = reach(&c);
    {
        let tl = &mut c.series[0].trendlines[0];
        tl.forward = Some(2.0);
        tl.display_equation = Some(true);
        tl.display_r_squared = Some(true);
    }
    let after = texts(&c);
    assert!(after.iter().any(|t| t.starts_with("y = 1x")), "{after:?}");
    assert!(after.iter().any(|t| t.contains("R² = 1")), "{after:?}");
    assert!(reach(&c) > before);
}

#[test]
fn an_overlaid_legend_leaves_the_plot_its_width() {
    let mut c = two_series_bar();
    c.legend = Some(ChartLegend {
        position: LegendPosition::R,
        overlay: Some(false),
        ..ChartLegend::default()
    });
    let width = |c: &ChartData<'_>| fills(&Rig::default().draw(c, W, H))[0].bounds.width;
    let beside = width(&c);
    if let Some(legend) = c.legend.as_mut() {
        legend.overlay = Some(true);
    }
    assert!(width(&c) > beside);
}

#[test]
fn a_deleted_legend_entry_is_left_out() {
    let mut c = two_series_bar();
    c.legend = Some(ChartLegend {
        position: LegendPosition::R,
        ..ChartLegend::default()
    });
    assert!(texts(&c).contains(&"Two".to_owned()));
    if let Some(legend) = c.legend.as_mut() {
        legend.entries = vec![ChartLegendEntry {
            idx: 1,
            delete: Some(true),
            ..ChartLegendEntry::default()
        }];
    }
    let after = texts(&c);
    assert!(!after.contains(&"Two".to_owned()) && after.contains(&"One".to_owned()));
}

/// The table holds the series' names and values, its rows and columns are rules, its keys
/// swatches, and it takes its height off the plot area.
#[test]
fn a_data_table_draws_the_values_under_the_plot() {
    let mut c = two_series_bar();
    // One path holds the rules of a row.
    let rules = |items: &[Item]| -> usize {
        let ruled = paths(items).into_iter().filter(|d| d.fill.is_none());
        ruled.map(|d| d.points.len() / 2).sum()
    };
    let before_lines = rules(&Rig::default().draw(&c, W, H));
    let before_height = fills(&Rig::default().draw(&c, W, H))[0].bounds.height;
    assert!(!texts(&c).contains(&"One".to_owned()));
    c.data_table = Some(ChartDataTable {
        show_legend_keys: Some(true),
        ..ChartDataTable::default()
    });
    let after = texts(&c);
    assert!(after.contains(&"One".to_owned()) && after.contains(&"25".to_owned()));
    let items = Rig::default().draw(&c, W, H);
    assert!(rules(&items) > before_lines + 6);
    assert!(fills(&items).iter().any(|d| d.bounds.width < 15.0));
    assert!(fills(&items)[0].bounds.height < before_height);
}

/// A data table stating no border line draws it as `tx1` at a 75% tint and the theme's
/// first line width, and its foot stands 5 pt above the frame's foot.
#[test]
fn a_data_table_border_takes_the_tint_and_the_foot_its_margin() {
    let mut c = two_series_bar();
    c.data_table = Some(ChartDataTable {
        show_legend_keys: Some(true),
        ..ChartDataTable::default()
    });
    let items = Rig::with_lines(6_350).draw(&c, W, H);
    let borders = stroked(&items, "898989");
    let rules: usize = borders.iter().map(|d| d.points.len() / 2).sum();
    assert!(rules > 6, "{borders:?}");
    let widths: Vec<f64> = borders
        .iter()
        .filter_map(|d| d.stroke.map(|s| (s.1 * 100.0).round() / 100.0))
        .collect();
    assert!(widths.iter().all(|w| *w == 0.67), "{widths:?}");
    let foot = borders
        .iter()
        .map(|d| d.bounds.bottom())
        .fold(f64::MIN, f64::max);
    assert!(near(foot, H - 20.0 / 3.0, 0.02), "{foot}");
}

/// `gap` breaks the line, `zero` draws the point on the axis, `span` joins its neighbours past a
/// point it leaves out, and a chart stating nothing draws the zero of the schema's default.
#[test]
fn display_blanks_as_decides_what_a_gap_draws() {
    let drawn = |blanks: Option<DisplayBlanksAs>| {
        let mut c = chart_data(
            ChartType::Line,
            vec![named("One", &[10.0, f64::NAN, 30.0], "FF0000")],
        );
        c.display_blanks_as = blanks;
        settled(&mut c);
        let items = Rig::default().draw(&c, W, H);
        let line = stroked(&items, "FF0000")
            .into_iter()
            .filter(|d| d.fill.is_none())
            .count();
        let markers = fills(&items);
        let on_axis = markers
            .iter()
            .any(|d| near(d.bounds.y + d.bounds.height / 2.0, 525.2, 0.5));
        (line, markers.len(), on_axis)
    };
    assert_eq!(drawn(None), (1, 3, true));
    // A run of one point draws no line, only its marker.
    assert_eq!(drawn(Some(DisplayBlanksAs::Gap)), (0, 2, false));
    assert_eq!(drawn(Some(DisplayBlanksAs::Zero)), (1, 3, true));
    assert_eq!(drawn(Some(DisplayBlanksAs::Span)), (1, 2, false));
}

#[test]
fn a_point_colour_override_still_wins_over_varied_colours() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, 20.0], "FF0000")]);
    c.vary_colors = Some(true);
    unstate(&mut c.series[0]);
    c.series[0].data_points = vec![ChartDataPoint {
        idx: 1,
        color: Some(colour("00FFFF")),
        look: Some(filled_in(colour("00FFFF"))),
        ..ChartDataPoint::default()
    }];
    let drawn: Vec<String> = fills(&Rig::default().draw(&c, W, H))
        .iter()
        .map(hex)
        .collect();
    assert_eq!(drawn, ["4472C4", "00FFFF"]);
}

/// A bubble chart of two points whose sizes are 100 and 400, which an area reading draws at
/// radii 1:2 and a width reading at 1:4.
fn bubbles<'a>() -> ChartData<'a> {
    let mut c = chart_data(
        ChartType::Bubble,
        vec![named("One", &[10.0, 20.0], "FF8800")],
    );
    c.series[0].x_values = Some(vec![1.0, 2.0]);
    c.series[0].bubble_sizes = Some(vec![100.0, 400.0]);
    c
}

fn radii(c: &ChartData<'_>) -> Vec<f64> {
    fills(&Rig::default().draw(c, W, H))
        .iter()
        .map(|d| d.bounds.width / 2.0)
        .collect()
}

/// The largest bubble is 0.3 of the plot's shorter side for every 100 of `c:bubbleScale` over the whole of
/// that side and what the bubbles stand past it: at 200, 0.6 over 1.6 against 0.3 over 1.3 at 100.
#[test]
fn the_bubble_scale_widens_every_bubble() {
    let small = radii(&bubbles());
    let mut c = bubbles();
    c.bubble_scale = Some(200.0);
    let large = radii(&c);
    assert_eq!((small.len(), large.len()), (2, 2));
    for (s, l) in small.iter().zip(&large) {
        assert!(near(*l, s * 1.625, 0.2), "{s} -> {l}");
    }
}

#[test]
fn a_size_that_represents_a_width_drops_the_square_root() {
    let mut c = bubbles();
    c.bubble_size_represents = Some(BubbleSizeRepresents::Area);
    let a = radii(&c);
    c.bubble_size_represents = Some(BubbleSizeRepresents::Width);
    let w = radii(&c);
    assert!(near(a[0] / a[1], 0.5, 0.01), "{a:?}");
    assert!(near(w[0] / w[1], 0.25, 0.01), "{w:?}");
}

#[test]
fn a_negative_bubble_is_left_out_only_when_the_chart_says_so() {
    let mut c = bubbles();
    c.series[0].bubble_sizes = Some(vec![400.0, -100.0]);
    let drawn = radii(&c);
    c.show_negative_bubbles = Some(false);
    let hidden = radii(&c);
    assert_eq!((drawn.len(), hidden.len()), (2, 1));
    // The one that stays is the positive point, at the full radius.
    assert!(near(hidden[0], drawn[0], 0.01));
}
