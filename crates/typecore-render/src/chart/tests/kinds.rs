//! The radial, stock, surface, of-pie and combination charts, and the axes of the
//! cartesian ones.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::Item;
use typecore_model::chart::{
    AxisGroup, ChartAxis, ChartData, ChartLegend, ChartLines, ChartType, LegendPosition, RadarStyle,
};

use crate::chart::rig::{Rig, chart_data, filled, line, numbers, paths, runs_of, series, stroked};

const W: f64 = 960.0;
const H: f64 = 540.0;

/// The bubbles of probes/chart-bubble.pptx: PowerPoint draws an opaque fill opaque and a
/// translucent one at exactly its alpha.
#[test]
fn a_bubble_is_as_opaque_as_its_fill() {
    for alpha in [1.0, 0.75, 0.4] {
        let mut s = series(&[10.0, 20.0], "ED7D31");
        s.color = ResolvedColor::new(Rgb::new(0xED, 0x7D, 0x31), alpha);
        s.x_values = Some(vec![1.0, 2.0]);
        s.bubble_sizes = Some(vec![100.0, 400.0]);
        let items = Rig::default().draw(&chart_data(ChartType::Bubble, vec![s]), W, H);
        let bubbles = filled(&items, "ED7D31");
        assert_eq!(bubbles.len(), 2);
        assert!(
            bubbles
                .iter()
                .all(|d| d.fill.map(|f| f.alpha) == Some(alpha))
        );
    }
}

/// The rings of a radar chart are the gridlines of its value axis and its spokes stand on those of its
/// category axis: one without axes is its outline alone (`testing/powerpoint-probes/chart-drawing`,
/// `radars`).
#[test]
fn a_radar_draws_the_web_its_axes_state_and_an_outline() {
    let mut c = chart_data(
        ChartType::Radar,
        vec![series(&[1.0, 2.0, 3.0, 4.0], "00AA00")],
    );
    let drawn = |c: &ChartData<'_>| {
        let items = Rig::default().draw(c, W, H);
        ["000000", "00AA00"].map(|colour| stroked(&items, colour).len())
    };
    assert_eq!(drawn(&c), [0, 1]);
    c.value_axis = Some(ChartAxis {
        delete: Some(false),
        major_gridlines: true,
        min: Some(0.0),
        max: Some(4.0),
        major_unit: Some(1.0),
        ..ChartAxis::default()
    });
    assert_eq!(drawn(&c), [4, 1]);
    c.category_axis = Some(ChartAxis {
        delete: Some(false),
        major_gridlines: true,
        ..ChartAxis::default()
    });
    assert_eq!(drawn(&c), [8, 1]);
}

#[test]
fn a_filled_radar_covers_what_is_behind_it() {
    let mut c = chart_data(ChartType::Radar, vec![series(&[1.0, 2.0, 3.0], "00AA00")]);
    c.radar_style = Some(RadarStyle::Filled);
    let areas = filled(&Rig::default().draw(&c, W, H), "00AA00");
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].fill.map(|f| f.alpha), Some(1.0));
    assert!(areas[0].stroke.is_none());
}

#[test]
fn a_stock_chart_of_one_series_draws_finite_shapes() {
    let c = chart_data(ChartType::Stock, vec![series(&[10.0], "000000")]);
    for d in paths(&Rig::default().draw(&c, W, H)) {
        assert!(d.bounds.x.is_finite() && d.bounds.y.is_finite(), "{d:?}");
    }
}

/// PowerPoint 16.113 for Mac: a column chart whose value axis runs maxMin draws its
/// category labels along the top; one whose category axis runs maxMin draws Q1 at the
/// right and its value labels on the right.
#[test]
fn a_reversed_axis_moves_the_other_axis_to_the_far_side() {
    let drawn = |value_rev: bool, cat_rev: bool| {
        let mut c = chart_data(ChartType::Bar, vec![series(&[1.0, 2.0, 3.0], "FF0000")]);
        c.categories = vec!["Q1".into(), "Q2".into(), "Q3".into()];
        c.value_axis = Some(ChartAxis {
            delete: Some(false),
            reverse_order: Some(value_rev),
            ..ChartAxis::default()
        });
        c.category_axis = Some(ChartAxis {
            delete: Some(false),
            reverse_order: Some(cat_rev),
            ..ChartAxis::default()
        });
        Rig::default().draw_text(&c, W, H)
    };
    let at = |items: &[Item], text: &str| {
        let run = &runs_of(items, text)[0];
        (run.x, run.y)
    };
    let plain = drawn(false, false);
    let flipped = drawn(true, false);
    assert!(at(&flipped, "Q1").1 < at(&plain, "Q1").1 - 100.0);
    let across = drawn(false, true);
    assert!(at(&across, "Q1").0 > at(&across, "Q3").0);
    assert!(numbers(&across).iter().all(|(_, x, _)| *x > W / 2.0));
}

/// PowerPoint 16.113 for Mac ran a high-low-close chart of 45..58 from 0 to 70 by 10.
#[test]
fn a_stock_chart_takes_the_automatic_value_axis() {
    let c = chart_data(
        ChartType::Stock,
        vec![
            series(&[52.0, 55.0, 58.0], "000000"),
            series(&[45.0, 47.0, 50.0], "000000"),
            series(&[50.0, 52.0, 55.0], "000000"),
        ],
    );
    let values: Vec<f64> = numbers(&Rig::default().draw_text(&c, W, H))
        .iter()
        .map(|n| n.0)
        .collect();
    assert_eq!(values.first(), Some(&0.0), "{values:?}");
    assert!(values.iter().all(|v| v % 10.0 == 0.0), "{values:?}");
}

fn bubble_chart<'a>(xs: Vec<f64>, ys: &[f64], sizes: Vec<f64>) -> ChartData<'a> {
    let mut s = series(ys, "4472C4");
    s.x_values = Some(xs);
    s.bubble_sizes = Some(sizes);
    chart_data(ChartType::Bubble, vec![s])
}

/// PowerPoint 16.113 for Mac ran x of 10..40 with equal bubbles from 0 to 50, where the
/// centres alone reach 45, and 16.114 runs it so whatever the sizes of its bubbles are
/// (`testing/powerpoint-probes/chart-drawing`, `scales`).
#[test]
fn a_bubble_charts_axis_reaches_past_its_bubbles_whatever_their_sizes() {
    let x_end = |sizes: Vec<f64>| {
        let c = bubble_chart(
            vec![10.0, 20.0, 30.0, 40.0],
            &[240.0, 250.0, 270.0, 290.0],
            sizes,
        );
        let labels = numbers(&Rig::default().draw_text(&c, W, H));
        let foot = labels.iter().map(|l| l.2).fold(f64::MIN, f64::max);
        labels
            .iter()
            .filter(|l| (l.2 - foot).abs() < 0.5)
            .map(|l| l.0)
            .fold(f64::MIN, f64::max)
    };
    assert!((x_end(vec![3.0; 4]) - 50.0).abs() < 1e-9);
    assert!((x_end(vec![3.0, 0.000_001, 0.000_001, 0.000_001]) - 50.0).abs() < 1e-9);
}

/// PowerPoint 16.113 for Mac stood a bubble chart's axes at zero when its data ran either
/// side of it.
#[test]
fn value_axes_across_zero_cross_at_zero() {
    let label_x = |xs: Vec<f64>| {
        let c = bubble_chart(xs, &[-10.0, 4.0, 12.0, 20.0], vec![1.0; 4]);
        numbers(&Rig::default().draw_text(&c, W, H))
            .first()
            .map_or(f64::NAN, |l| l.1)
    };
    let left = label_x(vec![1.0, 2.0, 8.0, 14.0]);
    let inside = label_x(vec![-5.0, 2.0, 8.0, 14.0]);
    assert!(inside > left + 50.0, "{left} {inside}");
}

/// PowerPoint 16.113 for Mac: the first category label at the plot's left edge and the last
/// at its right, the series axis on the right with the first series at the bottom.
#[test]
fn a_surface_chart_puts_its_values_on_the_grid_vertices() {
    let mut low = series(&[1.0, 2.0, 3.0], "000000");
    low.name = Some("Low".to_owned());
    let mut high = series(&[4.0, 5.0, 6.0], "000000");
    high.name = Some("High".to_owned());
    let mut c = chart_data(ChartType::Surface, vec![low, high]);
    c.categories = vec!["C1".into(), "C2".into(), "C3".into()];
    let items = Rig::default().draw_text(&c, W, H);
    let x = |t: &str| runs_of(&items, t)[0].x;
    let (c1, c2, c3) = (x("C1"), x("C2"), x("C3"));
    assert!((c2 - c1 - (c3 - c2)).abs() < 0.01, "{c1} {c2} {c3}");
    let low = &runs_of(&items, "Low")[0];
    let high = &runs_of(&items, "High")[0];
    assert!(low.x > c3 && low.y > high.y);
}

/// Series lines join an of-pie chart's plots only where `c:serLines` is stated.
#[test]
fn an_of_pie_joins_its_plots_where_series_lines_are_stated() {
    let c = chart_data(
        ChartType::OfPie,
        vec![series(&[10.0, 20.0, 5.0, 5.0], "000000")],
    );
    let lines = |c: &ChartData<'_>| {
        paths(&Rig::default().draw(c, W, H))
            .iter()
            .filter(|d| d.fill.is_none() && d.stroke.is_some())
            .count()
    };
    assert_eq!(lines(&c), 0);
    let mut lined = c;
    lined.series_lines = Some(ChartLines::default());
    assert_eq!(lines(&lined), 2);
}

#[test]
fn a_combo_chart_draws_each_sub_chart_by_its_type() {
    let mut bar = series(&[1.0, 2.0, 3.0], "FF0000");
    bar.sub_chart_type = Some(ChartType::Bar);
    let mut trend = series(&[10.0, 20.0, 30.0], "0000FF");
    trend.sub_chart_type = Some(ChartType::Line);
    let mut c = chart_data(ChartType::Bar, vec![bar, trend]);
    c.is_combo = true;
    let items = Rig::default().draw(&c, W, H);
    assert_eq!(filled(&items, "FF0000").len(), 3);
    assert_eq!(stroked(&items, "0000FF").len(), 1);
}

/// PowerPoint 16.113 for Mac: a column and line combo's legend draws 19.2 pt keys, a bar
/// for the column series and a line in the line series' own line colour.
#[test]
fn a_combo_legend_draws_line_length_keys() {
    let ln = line(r#"<a:ln><a:solidFill><a:srgbClr val="00AA00"/></a:solidFill></a:ln>"#);
    let mut bar = series(&[1.0, 2.0, 3.0], "FF0000");
    bar.sub_chart_type = Some(ChartType::Bar);
    let mut trend = series(&[10.0, 20.0, 30.0], "0000FF");
    trend.sub_chart_type = Some(ChartType::Line);
    trend.look.line = Some(&ln);
    let mut c = chart_data(ChartType::Bar, vec![bar, trend]);
    c.is_combo = true;
    c.legend = Some(ChartLegend {
        position: LegendPosition::B,
        ..ChartLegend::default()
    });
    let items = Rig::default().draw(&c, W, H);
    assert!(
        filled(&items, "FF0000")
            .iter()
            .any(|d| (d.bounds.width - 25.6).abs() < 0.01 && (d.bounds.height - 7.33).abs() < 0.01)
    );
    assert!(
        stroked(&items, "00AA00")
            .iter()
            .any(|d| d.bounds.height < 1e-6 && d.stroke.is_some_and(|(_, w)| w == 3.0))
    );
}

/// PowerPoint 16.113 for Mac spaced North and South 41.7 pt apart in a row ending on
/// "Eastern region", and "Eastern region" 76.8 pt from the next in a row led by it.
#[test]
fn a_row_legend_spaces_each_entry_by_its_own_label() {
    let row = |names: [&str; 3]| {
        let colours = ["FF0000", "00FF00", "0000FF"];
        let all = names
            .iter()
            .zip(colours)
            .map(|(name, hex)| {
                let mut s = series(&[1.0], hex);
                s.name = Some((*name).to_owned());
                s
            })
            .collect();
        let mut c = chart_data(ChartType::Bar, all);
        c.legend = Some(ChartLegend {
            position: LegendPosition::B,
            ..ChartLegend::default()
        });
        let items = Rig::default().draw(&c, W, H);
        colours.map(|hex| {
            filled(&items, hex)
                .iter()
                .find(|d| d.bounds.width < 15.0)
                .map(|d| d.bounds.x)
                .expect("a key")
        })
    };
    let last_wide = row(["North", "South", "A rather long name"]);
    let first_wide = row(["A rather long name", "South", "North"]);
    let short_pitch = last_wide[1] - last_wide[0];
    assert!((first_wide[2] - first_wide[1] - short_pitch).abs() < 1.0);
    assert!(first_wide[1] - first_wide[0] > 1.8 * short_pitch);
}

#[test]
fn a_combo_charts_secondary_axis_labels_stand_on_the_right() {
    let mut primary = series(&[1.0, 2.0, 3.0], "FF0000");
    primary.sub_chart_type = Some(ChartType::Bar);
    let mut secondary = series(&[100.0, 200.0, 300.0], "0000FF");
    secondary.sub_chart_type = Some(ChartType::Line);
    secondary.axis_group = Some(AxisGroup::Secondary);
    let mut c = chart_data(ChartType::Bar, vec![primary, secondary]);
    c.is_combo = true;
    let labels = numbers(&Rig::default().draw_text(&c, W, H));
    assert!(
        labels.iter().any(|(v, x, _)| *v >= 100.0 && *x > W - 100.0),
        "{labels:?}"
    );
}
