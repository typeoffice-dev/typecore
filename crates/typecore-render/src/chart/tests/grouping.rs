//! Grouping, gap width and overlap, the first slice's angle, varied colours and where
//! categories sit on the axis: SlideGlance 1's chart fidelity tests, each drawing a chart
//! with a property unstated and stated.

use typecore_color::Rgb;
use typecore_model::chart::{
    BarDirection, ChartAxis, ChartData, ChartGrouping, ChartMarker, ChartType, CrossBetween,
    MarkerSymbol, RadarStyle,
};

use super::named;
use crate::chart::common::within::{cut_box, series_box};
use crate::chart::layout::chart_layout;
use crate::chart::rig::{
    Drawn, Rig, chart_data, dealt, filled_radar, fills, hex, near, paths, series, stroked, unstate,
};

const W: f64 = 960.0;
const H: f64 = 540.0;

/// A series named `name` stating its colour.
fn two_series_bar<'a>() -> ChartData<'a> {
    chart_data(
        ChartType::Bar,
        vec![
            named("One", &[10.0, 20.0, 30.0], "FF0000"),
            named("Two", &[5.0, 15.0, 25.0], "00FF00"),
        ],
    )
}

fn bars(c: &ChartData<'_>) -> Vec<Drawn> {
    fills(&Rig::default().draw(c, W, H))
}

/// A theme that is not Office's.
fn non_office_theme() -> Vec<Rgb> {
    [
        (0xC0, 0x00, 0x00),
        (0x00, 0xB0, 0x50),
        (0x70, 0x30, 0xA0),
        (0x00, 0xB0, 0xF0),
        (0xFF, 0xC0, 0x00),
        (0xFF, 0x66, 0xCC),
    ]
    .iter()
    .map(|&(r, g, b)| Rgb::new(r, g, b))
    .collect()
}

#[test]
fn an_empty_series_list_draws_no_plot() {
    let c = chart_data(ChartType::Bar, vec![]);
    assert!(fills(&Rig::default().draw(&c, W, H)).is_empty());
}

#[test]
fn a_chart_of_zeros_draws_no_bars() {
    let c = chart_data(ChartType::Bar, vec![series(&[0.0, 0.0], "000000")]);
    assert!(fills(&Rig::default().draw(&c, W, H)).is_empty());
}

#[test]
fn stacked_bars_at_full_overlap_share_one_column_per_category() {
    let before = bars(&two_series_bar());
    let mut c = two_series_bar();
    c.grouping = Some(ChartGrouping::Stacked);
    c.overlap = Some(100.0);
    let after = bars(&c);
    // Clustered: the two series sit side by side; stacked: they share the category's column.
    assert!(!near(before[0].bounds.x, before[3].bounds.x, 1e-6));
    assert!(near(after[0].bounds.x, after[3].bounds.x, 1e-6));
}

#[test]
fn stacked_bars_without_an_overlap_stand_one_bar_apart() {
    let mut c = two_series_bar();
    c.grouping = Some(ChartGrouping::Stacked);
    let b = bars(&c);
    assert!(near(b[3].bounds.x - b[0].bounds.x, b[0].bounds.width, 0.05));
}

#[test]
fn a_stacked_segment_starts_where_the_one_below_it_ended() {
    let mut c = two_series_bar();
    c.grouping = Some(ChartGrouping::Stacked);
    c.overlap = Some(100.0);
    let b = bars(&c);
    // The second series' bar ends exactly where the first begins.
    assert!(near(
        b[3].bounds.y + b[3].bounds.height,
        b[0].bounds.y,
        0.05
    ));
}

#[test]
fn percent_stacking_fills_every_category_to_the_top() {
    let mut c = two_series_bar();
    c.grouping = Some(ChartGrouping::PercentStacked);
    let ys: Vec<f64> = bars(&c).iter().map(|d| d.bounds.y).collect();
    // The topmost series reaches the same height in every category; the one below it does
    // not.
    assert!(
        ys[3..6].windows(2).all(|w| near(w[0], w[1], 0.05)),
        "{ys:?}"
    );
    assert!(
        ys[0..3].windows(2).any(|w| !near(w[0], w[1], 0.05)),
        "{ys:?}"
    );
}

#[test]
fn stacked_lines_accumulate_and_stacked_areas_close_on_the_band_below() {
    let line = |grouping: Option<ChartGrouping>| {
        let mut c = chart_data(
            ChartType::Line,
            vec![
                named("One", &[10.0, 10.0, 10.0], "FF0000"),
                named("Two", &[10.0, 10.0, 10.0], "00FF00"),
            ],
        );
        c.grouping = grouping;
        let items = Rig::default().draw(&c, W, H);
        (
            stroked(&items, "FF0000")[0].points.clone(),
            stroked(&items, "00FF00")[0].points.clone(),
        )
    };
    let (a, b) = line(None);
    assert_eq!(a, b);
    let (a, b) = line(Some(ChartGrouping::Stacked));
    assert_ne!(a, b);

    let area = |grouping: Option<ChartGrouping>| {
        let mut c = chart_data(
            ChartType::Area,
            vec![
                named("One", &[10.0, 10.0, 10.0], "FF0000"),
                named("Two", &[10.0, 10.0, 10.0], "00FF00"),
            ],
        );
        c.grouping = grouping;
        bars(&c)[1].points.clone()
    };
    assert_ne!(area(None), area(Some(ChartGrouping::Stacked)));
}

#[test]
fn gap_width_sets_the_bar_width_and_overlap_its_place() {
    let before = bars(&two_series_bar());
    let mut c = two_series_bar();
    c.gap_width = Some(0.0);
    let after = bars(&c);
    // Without a gap the two bars fill the whole category.
    assert!(after[0].bounds.width > before[0].bounds.width);
    c.overlap = Some(100.0);
    let overlapped = bars(&c);
    assert!(near(overlapped[0].bounds.x, overlapped[3].bounds.x, 1e-6));
}

/// The plot is 960 - 2 x 14.667 = 930.67 wide over three categories, and one bar with a gap
/// of 150 fills 1 / 2.5 of its slot; each edge stands on the 0.32 px grid.
#[test]
fn unstated_gap_and_overlap_take_the_schema_defaults() {
    let b = bars(&chart_data(
        ChartType::Bar,
        vec![named("One", &[10.0], "FF0000")],
    ));
    let slot = 930.667 / 3.0;
    assert!(
        near(b[0].bounds.width, slot / 2.5, 0.33),
        "{:?}",
        b[0].bounds
    );
    assert!(
        near(b[0].bounds.x, 14.667 + slot * 0.3, 0.17),
        "{:?}",
        b[0].bounds
    );
}

/// Unturned, the first slice's edge runs straight up from the centre (480, 270) to the top
/// of the square plot; a quarter turn sends it to the right.
#[test]
fn the_first_slice_angle_turns_the_pie() {
    let first_edge = |angle: Option<u32>| {
        let mut c = chart_data(
            ChartType::Pie,
            vec![named("One", &[25.0, 25.0, 50.0], "000000")],
        );
        c.first_slice_angle = angle;
        let slice = &bars(&c)[0];
        (slice.points[0], slice.points[1])
    };
    let (centre, edge) = first_edge(None);
    assert!(near(centre.0, 480.0, 0.01) && near(centre.1, 270.0, 0.01));
    assert!(
        near(edge.0, 480.0, 0.01) && near(edge.1, 14.67, 0.01),
        "{edge:?}"
    );
    let (_, edge) = first_edge(Some(90));
    assert!(
        near(edge.0, 735.33, 0.01) && near(edge.1, 270.0, 0.01),
        "{edge:?}"
    );
}

/// Half a turn starts a doughnut's first slice at six o'clock.
#[test]
fn the_first_slice_angle_turns_the_doughnut_too() {
    let mut c = chart_data(
        ChartType::Doughnut,
        vec![named("One", &[25.0, 75.0], "000000")],
    );
    c.first_slice_angle = Some(180);
    let start = bars(&c)[0].points[0];
    assert!(
        near(start.0, 480.0, 0.01) && near(start.1, 525.33, 0.01),
        "{start:?}"
    );
}

/// A series read from a document with no fill of its own: the points vary unless the chart
/// turns varying off.
#[test]
fn varied_colours_give_each_bar_its_own_palette_entry() {
    let fills_of = |vary: Option<bool>| {
        let mut c = chart_data(
            ChartType::Bar,
            vec![named("One", &[10.0, 20.0, 30.0], "FF0000")],
        );
        unstate(&mut c.series[0]);
        c.vary_colors = vary;
        bars(&c).iter().map(hex).collect::<Vec<_>>()
    };
    assert_eq!(fills_of(Some(false)), ["FF0000", "FF0000", "FF0000"]);
    assert_eq!(fills_of(None), ["4472C4", "ED7D31", "A5A5A5"]);
}

#[test]
fn varied_colours_off_paint_every_slice_the_series_colour() {
    let fills_of = |vary: Option<bool>| {
        let mut c = chart_data(
            ChartType::Pie,
            vec![named("One", &[25.0, 25.0, 50.0], "123456")],
        );
        unstate(&mut c.series[0]);
        c.vary_colors = vary;
        bars(&c).iter().map(hex).collect::<Vec<_>>()
    };
    assert_eq!(fills_of(None)[0], "4472C4");
    assert_eq!(fills_of(Some(false)), ["123456", "123456", "123456"]);
}

/// PowerPoint 16.113 for Mac drew a diamond, a square and a triangle at the vertices of a
/// three-series `standard` or `marker` radar whose series state no marker, in the accents,
/// and no marker on a `filled` radar unless the series states a symbol.
#[test]
fn a_radar_draws_automatic_markers_unless_it_is_filled() {
    let draw = |style: RadarStyle, stated: bool| {
        let series = vec![
            named("P", &[1.0, 3.0, 2.0, 4.0], "010101"),
            named("Q", &[2.0, 1.0, 4.0, 3.0], "020202"),
            named("R", &[3.0, 2.0, 1.0, 2.0], "030303"),
        ];
        let mut c = match style {
            RadarStyle::Filled => filled_radar(series),
            _ => chart_data(ChartType::Radar, series),
        };
        c.categories = vec!["A".into(), "B".into(), "C".into(), "D".into()];
        c.radar_style = Some(style);
        c.theme_accents = non_office_theme();
        if stated {
            c.series[1].marker = Some(ChartMarker {
                symbol: Some(MarkerSymbol::Circle),
                ..ChartMarker::default()
            });
        }
        let items = Rig::default().draw(&dealt(c), W, H);
        let count = |colour: &str| paths(&items).iter().filter(|d| hex(d) == colour).count();
        (count("C00000"), count("00B050"), count("7030A0"))
    };
    for style in [RadarStyle::Standard, RadarStyle::Marker] {
        assert_eq!(draw(style, false), (4, 4, 4), "{style:?}");
    }
    assert_eq!(draw(RadarStyle::Filled, false), (0, 0, 0));
    assert_eq!(draw(RadarStyle::Filled, true).1, 4);
}

/// Varied bars take the accents of the theme the chart was read under, not Office's, as
/// PowerPoint drew them.
#[test]
fn varied_points_take_the_theme_accents() {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[10.0, 20.0, 30.0], "123456")],
    );
    unstate(&mut c.series[0]);
    assert_eq!(hex(&bars(&c)[0]), "4472C4");
    c.theme_accents = non_office_theme();
    assert_eq!(
        bars(&c).iter().map(hex).collect::<Vec<_>>(),
        ["C00000", "00B050", "7030A0"]
    );
}

/// The bar chart of one series over `values`, one category each, under a value axis
/// stating `cross` and a bar direction `direction`.
fn span_chart<'a>(values: &[f64], cross: CrossBetween, direction: BarDirection) -> ChartData<'a> {
    let mut chart = chart_data(ChartType::Bar, vec![named("One", values, "123456")]);
    chart.categories = (1..=values.len()).map(|c| format!("C{c}")).collect();
    chart.bar_direction = Some(direction);
    chart.value_axis = Some(ChartAxis {
        delete: Some(false),
        cross_between: Some(cross),
        ..ChartAxis::default()
    });
    chart
}

/// The plot of [`span_chart`]'s chart as `(start, length)` along its category axis.
fn plot_span(values: &[f64], cross: CrossBetween, direction: BarDirection) -> (f64, f64) {
    let c = span_chart(values, cross, direction);
    let plot = Rig::default().with(&c, |chart| {
        chart_layout(chart, W, H).expect("a layout").plot
    });
    if direction == BarDirection::Bar {
        (plot.y, plot.h)
    } else {
        (plot.x, plot.w)
    }
}

/// The bars of [`span_chart`]'s chart as `(start, length)` along its category axis.
fn bar_spans(values: &[f64], cross: CrossBetween, direction: BarDirection) -> Vec<(f64, f64)> {
    bars(&span_chart(values, cross, direction))
        .iter()
        .map(|d| {
            if direction == BarDirection::Bar {
                (d.shown().y, d.shown().height)
            } else {
                (d.shown().x, d.shown().width)
            }
        })
        .collect()
}

/// Under `midCat` a column chart's categories sit on the ticks, as PowerPoint for Mac
/// 16.113 drew them: four categories at the default gap of 150 take slots of a third of the
/// plot, each bar 1 / 2.5 of its slot centred on its tick, and the plot cuts the first and
/// the last bar in half.
#[test]
fn mid_cat_columns_sit_on_the_ticks_and_the_plot_cuts_the_ends() {
    let values = [10.0, 20.0, 30.0, 40.0];
    let (left, w) = plot_span(&values, CrossBetween::Between, BarDirection::Col);
    let bar = w / 3.0 / 2.5;
    let mid = bar_spans(&values, CrossBetween::MidCat, BarDirection::Col);
    let (from, _, shown, _) = cut_box(series_box((left, 0.0, w, H)));
    let last = left + w - bar / 2.0;
    let want = [
        (from, left + bar / 2.0 - from),
        (left + w / 3.0 - bar / 2.0, bar),
        (left + 2.0 * w / 3.0 - bar / 2.0, bar),
        (last, from + shown - last),
    ];
    assert_eq!(mid.len(), want.len(), "{mid:?}");
    for (got, want) in mid.iter().zip(want) {
        assert!(
            near(got.0, want.0, 0.34) && near(got.1, want.1, 0.34),
            "{mid:?} against {want:?}"
        );
    }
}

/// One category under `midCat` takes the whole plot as its slot and sits on the plot's
/// first edge: a bar of 1 / 2.5 of the plot, its left half cut off.
#[test]
fn one_mid_cat_column_sits_on_the_first_edge() {
    let (left, w) = plot_span(&[10.0], CrossBetween::Between, BarDirection::Col);
    let mid = bar_spans(&[10.0], CrossBetween::MidCat, BarDirection::Col);
    let (from, ..) = cut_box((left, 0.0, w, H));
    assert_eq!(mid.len(), 1);
    assert!(
        near(mid[0].0, from, 0.34) && near(mid[0].1, left + w / 5.0 - from, 0.34),
        "{mid:?}"
    );
}

/// A value axis stating `crossesAt` a category stands at the start of that category's slot,
/// its labels beside it and no band for them at the frame's edge; a category past the last
/// puts it on the plot's far edge (`chart-cross.pptx` slides 15 and 20).
#[test]
fn a_value_axis_crosses_at_a_category_inside_the_plot() {
    let build = |at: f64| {
        let mut chart = chart_data(
            ChartType::Bar,
            vec![named("One", &[8.0, 14.0, 22.0, 27.0], "123456")],
        );
        chart.categories = (1..=4).map(|c| format!("C{c}")).collect();
        chart.value_axis = Some(ChartAxis {
            delete: Some(false),
            crosses_at: Some(at),
            ..ChartAxis::default()
        });
        chart
    };
    let c = build(2.0);
    let plot = Rig::default().with(&c, |chart| {
        chart_layout(chart, W, H).expect("a layout").plot
    });
    assert!(near(plot.x, 14.667, 0.01), "no label band: {plot:?}");
    let upright_at = |c: &ChartData<'_>, x: f64| {
        paths(&Rig::default().draw(c, W, H)).iter().any(|d| {
            d.fill.is_none()
                && near(d.bounds.x, x, 0.01)
                && d.bounds.width < 1e-9
                && near(d.bounds.height, plot.h, 0.01)
        })
    };
    assert!(upright_at(&c, plot.x + 0.25 * plot.w));
    assert!(!upright_at(&c, plot.x));
    assert!(upright_at(&build(9.0), plot.x + plot.w));
}

/// A horizontal bar chart under `midCat` puts its rows on the ticks too, the first category
/// on the bottom edge.
#[test]
fn mid_cat_bars_sit_on_the_ticks_from_the_bottom() {
    let values = [10.0, 20.0, 30.0, 40.0];
    let (top, h) = plot_span(&values, CrossBetween::Between, BarDirection::Bar);
    let bottom = top + h;
    let bar = h / 3.0 / 2.5;
    let (_, from, _, shown) = cut_box(series_box((0.0, top, W, h)));
    let mid = bar_spans(&values, CrossBetween::MidCat, BarDirection::Bar);
    let want = [
        (bottom - bar / 2.0, from + shown - bottom + bar / 2.0),
        (bottom - h / 3.0 - bar / 2.0, bar),
        (top + h / 3.0 - bar / 2.0, bar),
        (from, top + bar / 2.0 - from),
    ];
    assert_eq!(mid.len(), want.len(), "{mid:?}");
    for (got, want) in mid.iter().zip(want) {
        assert!(
            near(got.0, want.0, 0.34) && near(got.1, want.1, 0.34),
            "{mid:?} against {want:?}"
        );
    }
}

/// Varied bars take the colours of the chart style: PowerPoint for Mac 16.113 drew one
/// column series of seven varied points under styles 1 and 3 in the colours it gave seven
/// series.
#[test]
fn varied_points_take_the_chart_style_colours() {
    let under = |style: u32| {
        let mut chart = chart_data(
            ChartType::Bar,
            vec![named("One", &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0], "123456")],
        );
        chart.categories = (1..=7).map(|c| c.to_string()).collect();
        unstate(&mut chart.series[0]);
        chart.theme_accents = non_office_theme();
        chart.theme_dark_color = Some(Rgb::new(0x7F, 0x00, 0x00));
        chart.style = Some(style);
        bars(&chart).iter().map(hex).collect::<Vec<_>>()
    };
    assert_eq!(
        under(1),
        [
            "855555", "AF9E9E", "937272", "7E4646", "9E8383", "C8C1C1", "B69A9A"
        ]
    );
    assert_eq!(
        under(3),
        [
            "880000", "9E0000", "B00000", "C00000", "CD7373", "D9A0A0", "E4BFBF"
        ]
    );
}
