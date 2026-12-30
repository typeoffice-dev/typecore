//! Varied points and their lines, scatter styles and markers, the value axis's scale and
//! number format, and the theme's text.

use typecore_color::Rgb;
use typecore_draw::Item;
use typecore_model::chart::{
    ChartAxis, ChartData, ChartDataLabels, ChartLegend, ChartMarker, ChartType, LegendPosition,
    MarkerSymbol, NumberFormat, RadarStyle, ScatterStyle, TickMark,
};

use super::named;
use crate::chart::common::legend::{Key, legend_entries};
use crate::chart::rig::{
    Rig, chart_data, dealt, filled_radar, fills, hex, line, near, numbers, paths, runs_of, typed,
    unstate,
};
use crate::spec::line::LineFill;
use crate::spec::{FillSpec, OutlineSpec};

const W: f64 = 960.0;
const H: f64 = 540.0;

fn non_office_theme() -> Vec<Rgb> {
    vec![
        Rgb::new(0xC0, 0x00, 0x00),
        Rgb::new(0x00, 0xB0, 0x50),
        Rgb::new(0x70, 0x30, 0xA0),
        Rgb::new(0x00, 0xB0, 0xF0),
        Rgb::new(0xFF, 0xC0, 0x00),
        Rgb::new(0xFF, 0x66, 0xCC),
    ]
}

/// The colour of what `key` draws.
fn key_colour(key: &Key) -> String {
    let colour = match key {
        Key::Fill { dress, .. } => match &dress.fill {
            FillSpec::Solid(colour) => colour,
            other => panic!("a key in {other:?}"),
        },
        Key::Line(
            Some(OutlineSpec {
                fill: LineFill::Solid(colour),
                ..
            }),
            _,
        ) => colour,
        Key::Line(..) => panic!("a key of no one colour"),
    };
    format!(
        "{:02X}{:02X}{:02X}",
        colour.rgb.r, colour.rgb.g, colour.rgb.b
    )
}

/// The legend's labels, and its keys' colours.
fn legend(c: &ChartData<'_>) -> (Vec<String>, Vec<String>) {
    Rig::default().with(c, |chart| {
        let entries = legend_entries(chart).expect("entries");
        (
            entries.iter().map(|e| e.label.clone()).collect(),
            entries.iter().map(|e| key_colour(&e.key)).collect(),
        )
    })
}

/// The colours of the lines `items` draws, but black, in drawing order.
fn line_colours(items: &[Item]) -> Vec<String> {
    paths(items)
        .iter()
        .filter(|d| d.fill.is_none())
        .filter_map(|d| {
            d.stroke
                .map(|(c, _)| format!("{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b))
        })
        .filter(|c| c != "000000" && c != "D9D9D9")
        .collect()
}

/// Whether `items` fills a path in each of `colours`.
fn fills_each(items: &[Item], colours: &[&str]) -> bool {
    let drawn: Vec<String> = fills(items).iter().map(hex).collect();
    colours.iter().all(|c| drawn.iter().any(|d| d == c))
}

/// The legend of a line chart of one series lists its points while they vary, whatever fill the series
/// states, that of a doughnut of two rings by `c:varyColors` alone, and one of a chart whose points do not
/// vary its series.
#[test]
fn the_legend_lists_points_when_they_vary() {
    let mut line_chart = chart_data(
        ChartType::Line,
        vec![named("S", &[1.0, 3.0, 2.0], "123456")],
    );
    unstate(&mut line_chart.series[0]);
    line_chart.theme_accents = non_office_theme();
    let (labels, colours) = legend(&line_chart);
    assert_eq!(labels, ["A", "B", "C"]);
    assert_eq!(colours, ["C00000", "00B050", "7030A0"]);
    line_chart.vary_colors = Some(false);
    assert_eq!(legend(&line_chart).0, ["S"]);
    line_chart.vary_colors = None;
    line_chart.series[0].color_stated = true;
    assert_eq!(legend(&line_chart).0, ["A", "B", "C"]);

    let mut doughnut = chart_data(
        ChartType::Doughnut,
        vec![
            named("P", &[1.0, 2.0, 3.0], "111111"),
            named("Q", &[3.0, 2.0, 1.0], "222222"),
        ],
    );
    doughnut.series.iter_mut().for_each(unstate);
    assert_eq!(legend(&doughnut).0, ["A", "B", "C"]);
    doughnut.vary_colors = Some(false);
    assert_eq!(legend(&doughnut).0, ["P", "Q"]);
}

/// Every ring of a doughnut whose slices vary takes one colour a category, as PowerPoint 16.114
/// drew a doughnut of two series; a series that states its fill, and every series of a chart
/// whose points do not vary, fills its ring in its own colour.
#[test]
fn every_ring_of_a_varying_doughnut_takes_the_colours_of_the_categories() {
    let rings = |vary: Option<bool>, stated: bool| {
        let mut c = chart_data(
            ChartType::Doughnut,
            vec![
                named("P", &[1.0, 2.0, 3.0], "111111"),
                named("Q", &[3.0, 2.0, 1.0], "222222"),
            ],
        );
        unstate(&mut c.series[0]);
        if !stated {
            unstate(&mut c.series[1]);
        }
        c.vary_colors = vary;
        c.theme_accents = non_office_theme();
        let items = Rig::default().draw(&c, W, H);
        fills(&items).iter().map(hex).collect::<Vec<_>>()
    };
    let categories = ["C00000", "00B050", "7030A0"];
    for vary in [None, Some(true)] {
        assert_eq!(rings(vary, false), [categories, categories].concat());
        assert_eq!(rings(vary, true), [categories, ["222222"; 3]].concat());
    }
    let own = [["111111"; 3], ["222222"; 3]].concat();
    assert_eq!(rings(Some(false), false), own);
}

/// A varying line draws each segment by itself, in the colour of the point it ends at or in the one
/// its `a:ln` states, while its markers vary either way. A scatter series follows the same rule, and a
/// radar's closing side, from the last point back to the first, takes the first point's colour. All as
/// PowerPoint drew them.
#[test]
fn a_varying_line_colours_its_segments_unless_its_line_is_stated() {
    let stated_line = line(r#"<a:ln><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:ln>"#);
    for (chart_type, segments) in [
        (ChartType::Line, vec!["00B050", "7030A0"]),
        (ChartType::Scatter, vec!["00B050", "7030A0"]),
        (ChartType::Radar, vec!["C00000", "00B050", "7030A0"]),
    ] {
        let build = |stated: bool| {
            let mut c = chart_data(chart_type, vec![named("S", &[1.0, 3.0, 2.0], "654321")]);
            c.series[0].x_values = Some(vec![1.0, 2.0, 3.0]);
            unstate(&mut c.series[0]);
            c.scatter_style = Some(ScatterStyle::LineMarker);
            c.radar_style = Some(RadarStyle::Marker);
            c.theme_accents = non_office_theme();
            if stated {
                c.series[0].look.line = Some(&stated_line);
            }
            Rig::default().draw(&c, W, H)
        };
        let varying = build(false);
        assert_eq!(line_colours(&varying), segments, "{chart_type:?}");
        let stated = build(true);
        assert_eq!(
            line_colours(&stated),
            vec!["123456"; segments.len()],
            "{chart_type:?}"
        );
        assert!(
            fills_each(&stated, &["C00000", "00B050", "7030A0"]),
            "{chart_type:?}"
        );
    }
}

/// A filled radar series that states no fill fills its area in its automatic colour, varying or not,
/// and outlines it only where its `a:ln` states a line, as one that states its fill does. PowerPoint
/// 16.114 drew all of them so (`testing/powerpoint-probes/side-legend`).
#[test]
fn a_filled_radar_is_filled_in_one_colour() {
    let stated_line = line(r#"<a:ln><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:ln>"#);
    let build = |vary: Option<bool>, lined: bool, stated_fill: bool| {
        let mut c = filled_radar(vec![named("S", &[1.0, 3.0, 2.0], "654321")]);
        if !stated_fill {
            unstate(&mut c.series[0]);
        }
        c.theme_accents = non_office_theme();
        c.vary_colors = vary;
        if lined {
            c.series[0].look.line = Some(&stated_line);
        }
        Rig::default().draw(&dealt(c), W, H)
    };
    for vary in [None, Some(false)] {
        for stated_fill in [false, true] {
            let plain = build(vary, false, stated_fill);
            let lined = build(vary, true, stated_fill);
            for items in [&plain, &lined] {
                let areas: Vec<String> = fills(items).iter().map(hex).collect();
                let colour = if stated_fill { "654321" } else { "C00000" };
                assert_eq!(areas, [colour], "{vary:?}, {stated_fill}");
            }
            assert!(line_colours(&plain).is_empty(), "{vary:?}, {stated_fill}");
            assert!(paths(&lined).iter().any(|d| {
                d.stroke
                    .is_some_and(|(c, _)| c.rgb == Rgb::new(0x12, 0x34, 0x56))
            }));
        }
    }
}

fn scatter<'a>(values: &[f64]) -> ChartData<'a> {
    let mut c = chart_data(ChartType::Scatter, vec![named("One", values, "0000FF")]);
    c.series[0].x_values = Some(vec![1.0, 2.0, 3.0]);
    c
}

/// The line `items` draws in 0000FF, whether curved, and the markers.
fn scatter_drawn(items: &[Item]) -> (Option<bool>, usize) {
    let line = paths(items)
        .into_iter()
        .find(|d| d.fill.is_none() && d.stroke.is_some_and(|(c, _)| c.rgb == Rgb::new(0, 0, 0xFF)))
        .map(|d| d.curved);
    (line, fills(items).len())
}

/// PowerPoint 16.114 for Mac drew a scatter series the same under all five scatter styles
/// (`testing/powerpoint-probes/chart-plot-area`, `scatter-labels`): its line, its markers and
/// its smoothing come from the series.
#[test]
fn the_scatter_style_leaves_line_and_markers_to_the_series() {
    let draw = |style: Option<ScatterStyle>, smooth: Option<bool>| {
        let mut c = scatter(&[10.0, 20.0, 30.0]);
        c.scatter_style = style;
        c.series[0].smooth = smooth;
        scatter_drawn(&Rig::default().draw(&c, W, H))
    };
    for style in [
        None,
        Some(ScatterStyle::None),
        Some(ScatterStyle::Marker),
        Some(ScatterStyle::Line),
        Some(ScatterStyle::LineMarker),
    ] {
        assert_eq!(draw(style, Some(false)), (Some(false), 3), "{style:?}");
    }
    assert_eq!(
        draw(Some(ScatterStyle::SmoothMarker), None),
        (Some(true), 3)
    );
}

/// PowerPoint 16.113 for Mac curved a lineMarker series stating no `c:smooth` and drew a
/// smoothMarker series stating val="0" straight.
#[test]
fn a_scatter_series_is_smoothed_by_its_own_smooth_element() {
    let draw = |style: ScatterStyle, smooth: Option<bool>| {
        let mut c = scatter(&[10.0, 20.0, 15.0]);
        c.scatter_style = Some(style);
        c.series[0].smooth = smooth;
        scatter_drawn(&Rig::default().draw(&c, W, H)).0
    };
    assert_eq!(draw(ScatterStyle::LineMarker, None), Some(true));
    assert_eq!(draw(ScatterStyle::SmoothMarker, Some(false)), Some(false));
}

/// A circle marker is the only marker drawn with curves.
fn markers(items: &[Item]) -> (usize, usize) {
    let all = fills(items);
    (
        all.iter().filter(|d| !d.curved).count(),
        all.iter().filter(|d| d.curved).count(),
    )
}

#[test]
fn a_stated_marker_replaces_the_automatic_one() {
    let mut c = chart_data(
        ChartType::Line,
        vec![named("One", &[10.0, 20.0, 30.0], "00FF00")],
    );
    assert_eq!(markers(&Rig::default().draw(&c, W, H)), (3, 0));
    c.series[0].marker = Some(ChartMarker {
        symbol: Some(MarkerSymbol::Circle),
        size: Some(10),
        ..ChartMarker::default()
    });
    assert_eq!(markers(&Rig::default().draw(&c, W, H)), (0, 3));
}

#[test]
fn a_none_marker_draws_no_point_at_all() {
    let mut c = chart_data(
        ChartType::Line,
        vec![named("One", &[10.0, 20.0, 30.0], "00FF00")],
    );
    c.series[0].marker = Some(ChartMarker {
        symbol: Some(MarkerSymbol::None),
        ..ChartMarker::default()
    });
    let items = Rig::default().draw(&c, W, H);
    assert!(fills(&items).is_empty());
    assert_eq!(line_colours(&items), ["00FF00"]);
}

/// The values the value axis labels.
fn labels(c: &ChartData<'_>) -> Vec<f64> {
    numbers(&Rig::default().draw_text(c, W, H))
        .iter()
        .map(|n| n.0)
        .collect()
}

#[test]
fn a_stated_minimum_and_maximum_replace_the_computed_scale() {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[10.0, 20.0, 30.0], "FF0000")],
    );
    let before = labels(&c);
    assert!(
        before.contains(&30.0) && !before.contains(&100.0),
        "{before:?}"
    );
    c.value_axis = Some(ChartAxis {
        delete: Some(false),
        min: Some(0.0),
        max: Some(100.0),
        major_unit: Some(50.0),
        ..ChartAxis::default()
    });
    let after = labels(&c);
    assert!(
        after.contains(&100.0) && after.contains(&50.0) && !after.contains(&25.0),
        "{after:?}"
    );
}

/// PowerPoint 16.114 drew a minor tick mark at every minor unit, one under each major mark too
/// (`testing/powerpoint-probes/chart-styles`, `left`).
#[test]
fn a_minor_unit_adds_its_own_tick_marks() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0], "FF0000")]);
    let lines = |c: &mut ChartData<'_>, minor: TickMark| {
        c.value_axis = Some(ChartAxis {
            delete: Some(false),
            min: Some(0.0),
            max: Some(10.0),
            major_unit: Some(5.0),
            minor_unit: Some(1.0),
            minor_tick_mark: Some(minor),
            ..ChartAxis::default()
        });
        let drawn = paths(&Rig::default().draw(c, W, H));
        drawn.iter().filter(|d| d.stroke.is_some()).count()
    };
    let unmarked = lines(&mut c, TickMark::None);
    assert_eq!(lines(&mut c, TickMark::Out) - unmarked, 11);
}

#[test]
fn a_logarithmic_axis_labels_the_powers() {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[1.0, 100.0, 1000.0], "FF0000")],
    );
    assert!(labels(&c).contains(&200.0));
    c.value_axis = Some(ChartAxis {
        delete: Some(false),
        log_base: Some(10.0),
        min: Some(1.0),
        max: Some(1000.0),
        ..ChartAxis::default()
    });
    let after = labels(&c);
    assert!(
        after.contains(&10.0) && after.contains(&100.0) && !after.contains(&200.0),
        "{after:?}"
    );
}

/// The bar hangs from the top once the axis is reversed.
#[test]
fn reverse_order_turns_the_axis_upside_down() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        delete: Some(false),
        min: Some(0.0),
        max: Some(20.0),
        ..ChartAxis::default()
    });
    let before = fills(&Rig::default().draw(&c, W, H))[0].bounds.y;
    if let Some(axis) = c.value_axis.as_mut() {
        axis.reverse_order = Some(true);
    }
    let after = fills(&Rig::default().draw(&c, W, H))[0].bounds.y;
    assert!(after < before, "{before} vs {after}");
    // The plot's top: half a 10 pt label line under 5 pt, past the 11 pt inset.
    assert!(near(after, (5.0 + 6.1035) * 4.0 / 3.0, 0.01), "{after}");
}

#[test]
fn an_axis_format_code_draws_the_labels_through_it() {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[10_000.0, 20_000.0], "FF0000")],
    );
    assert_eq!(
        runs_of(&Rig::default().draw_text(&c, W, H), "20000").len(),
        1
    );
    c.value_axis = Some(ChartAxis {
        delete: Some(false),
        number_format: Some(NumberFormat {
            format_code: "$#,##0".to_owned(),
            source_linked: Some(false),
        }),
        ..ChartAxis::default()
    });
    assert_eq!(
        runs_of(&Rig::default().draw_text(&c, W, H), "$20,000").len(),
        1
    );
}

/// Measured in PowerPoint 16.113 for Mac under a theme whose `dk1` was `C00000` and whose
/// minor font was Georgia: data labels and legend entries with no `c:txPr` drew 10 pt
/// `C00000`, while axis titles with none drew 18 pt `000000`.
#[test]
fn unstated_labels_follow_the_theme_and_unstated_typed_axis_titles_do_not() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[3.0], "FF0000")]);
    c.vary_colors = Some(false);
    c.theme_text_color = Some(Rgb::new(0xC0, 0x00, 0x00));
    c.theme_minor_font = Some("Georgia".to_owned());
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        ..ChartDataLabels::default()
    });
    c.legend = Some(ChartLegend {
        position: LegendPosition::B,
        ..ChartLegend::default()
    });
    c.value_axis = Some(ChartAxis {
        title: Some("Sales".to_owned()),
        title_rich: typed("Sales"),
        ..ChartAxis::default()
    });
    let items = Rig::default().draw_text(&c, W, H);
    let red = Rgb::new(0xC0, 0x00, 0x00);
    for label in ["3", "One"] {
        let run = &runs_of(&items, label)[0];
        assert_eq!(run.fill.map(|f| f.rgb), Some(red), "{label}");
        assert!(near(run.size, 13.33, 0.01), "{label}");
    }
    let title = &runs_of(&items, "Sales")[0];
    assert_eq!(title.fill.map(|f| f.rgb), Some(Rgb::new(0, 0, 0)));
    assert!(near(title.size, 24.0, 1e-9) && title.turned);
}
