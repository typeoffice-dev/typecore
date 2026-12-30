//! Which axes draw, where their labels stand and how much room they take, the frame's corners
//! and manual layouts.

use typecore_color::Rgb;
use typecore_model::chart::{
    BarDirection, ChartAxis, ChartData, ChartGrouping, ChartLegend, ChartType, LayoutMode,
    LayoutTarget, LegendPosition, ManualLayout, TickLabelPosition,
};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::{named, shown_axis};
use crate::chart::common::legend::legend_entries;
use crate::chart::layout::chart_layout;
use crate::chart::rig::{
    Drawn, Rig, chart_data, fills, hex, last_width, near, paths, runs_of, segments, sized, typed,
};
use crate::chart::scale::Rect;
use crate::test_support::xml;

const W: f64 = 960.0;
const H: f64 = 540.0;

fn plot(c: &ChartData<'_>) -> Rect {
    Rig::default().with(c, |chart| chart_layout(chart, W, H).expect("a layout").plot)
}

pub(super) fn has_run(c: &ChartData<'_>, text: &str) -> bool {
    !runs_of(&Rig::default().draw_text(c, W, H), text).is_empty()
}

/// The value axis's own crossing names where it stands along the categories
/// (`chart-look.pptx` slides 1 and 2): the bars keep growing from the category axis's
/// crossing.
#[test]
fn a_value_axis_crossing_leaves_the_bars_alone() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, -10.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        min: Some(-20.0),
        max: Some(20.0),
        ..shown_axis()
    });
    c.category_axis = Some(shown_axis());
    let heights = |c: &ChartData<'_>| -> Vec<f64> {
        fills(&Rig::default().draw(c, W, H))
            .iter()
            .map(|d| d.bounds.height)
            .collect()
    };
    let plain = heights(&c);
    if let Some(axis) = c.value_axis.as_mut() {
        axis.crosses_at = Some(-20.0);
    }
    assert_eq!(heights(&c), plain);
}

/// `chart-look.pptx` slide 3 and `chart-series.pptx` slide 12: a category axis crossing the
/// value axis away from the plot's edge stands there with its labels under its line, where
/// an axis on the low edge keeps them under the plot.
#[test]
fn a_category_axis_crossing_inside_the_plot_carries_its_labels_with_it() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, -10.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        min: Some(-20.0),
        max: Some(20.0),
        ..shown_axis()
    });
    c.category_axis = Some(shown_axis());
    let y = |c: &ChartData<'_>, t: &str| runs_of(&Rig::default().draw_text(c, W, H), t)[0].y;
    // Zero is the middle of -20 to 20: the category labels stand below the middle, the
    // value label "-20" at the floor.
    assert!(y(&c, "A") < y(&c, "-20") - 20.0);
    if let Some(axis) = c.value_axis.as_mut() {
        axis.min = Some(0.0);
    }
    c.series[0].values = vec![10.0, 5.0];
    assert!(y(&c, "A") > y(&c, "0"));
}

#[test]
fn a_deleted_axis_draws_neither_line_nor_labels() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, 20.0], "FF0000")]);
    c.value_axis = Some(shown_axis());
    c.category_axis = Some(shown_axis());
    let upright = |c: &ChartData<'_>| {
        segments(&Rig::default().draw(c, W, H))
            .iter()
            .any(|l| l.0 == l.2 && l.1 != l.3 && (l.3 - l.1).abs() > 100.0)
    };
    assert!(upright(&c) && has_run(&c, "A"));
    for axis in [c.value_axis.as_mut(), c.category_axis.as_mut()]
        .into_iter()
        .flatten()
    {
        axis.delete = Some(true);
    }
    assert!(!upright(&c) && !has_run(&c, "A"));
}

/// An unstated space draws no frame at all; a stated plot fill fills the plot.
#[test]
fn a_stated_frame_is_drawn_and_an_unstated_one_is_not() {
    let yellow = xml::<a::SolidColorFillProperties>(
        r#"<a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill>"#,
    );
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, 20.0], "FF0000")]);
    let yellows = |c: &ChartData<'_>| {
        fills(&Rig::default().draw(c, W, H))
            .iter()
            .filter(|d| hex(d) == "FFFF00")
            .count()
    };
    assert_eq!(yellows(&c), 0);
    c.space.fill = Some(Fill::None);
    c.plot_area.fill = Some(Fill::Solid(&yellow));
    assert_eq!(yellows(&c), 1);
    // `a:noFill` on the space draws nothing under the chart.
    assert_eq!(fills(&Rig::default().draw(&c, W, H)).len(), 3);
}

/// PowerPoint 16.113 for Mac put the plot 34.6 px in with the labels (two digits wide) and
/// 14.67 px in without them, on the left and at the foot alike
/// (`testing/powerpoint-probes/chart-plot-area`); with no axis line to stand on, the plot's
/// floor is a gridline.
#[test]
fn deleted_axes_give_their_label_room_to_the_plot() {
    let with_axes = |delete: bool| {
        let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, 20.0], "FF0000")]);
        c.value_axis = Some(ChartAxis {
            delete: Some(delete),
            major_gridlines: true,
            ..ChartAxis::default()
        });
        c.category_axis = Some(ChartAxis {
            delete: Some(delete),
            ..ChartAxis::default()
        });
        c
    };
    assert!(
        near(plot(&with_axes(false)).x, 34.6, 0.5),
        "{:?}",
        plot(&with_axes(false))
    );
    assert!(near(plot(&with_axes(true)).x, 14.67, 0.01));
    let floor = segments(&Rig::default().draw(&with_axes(true), W, H))
        .into_iter()
        .any(|l| {
            near(l.0, 14.67, 0.01) && near(l.1, 540.0 - 14.67, 0.01) && near(l.2, 945.33, 0.01)
        });
    assert!(floor);
}

/// PowerPoint 16.113 draws a column chart whose axes state no `c:delete` with neither axis
/// line nor labels, and the same chart with `c:delete val="0"` on both with both; the
/// gridlines of an axis stating no delete stay.
#[test]
fn an_axis_that_leaves_delete_out_is_deleted_and_keeps_its_gridlines() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, 20.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        major_gridlines: true,
        ..ChartAxis::default()
    });
    c.category_axis = Some(ChartAxis::default());
    let lines = segments(&Rig::default().draw(&c, W, H));
    assert!(!has_run(&c, "A"));
    assert!(!lines.iter().any(|l| l.0 == l.2), "no upright line");
    assert!(!lines.is_empty(), "the gridlines stay");
    for axis in [c.value_axis.as_mut(), c.category_axis.as_mut()]
        .into_iter()
        .flatten()
    {
        axis.delete = Some(false);
    }
    assert!(has_run(&c, "A"));
    assert!(
        segments(&Rig::default().draw(&c, W, H))
            .iter()
            .any(|l| l.0 == l.2)
    );
}

/// `none` drops the labels; `high` stands them beyond the plot's right edge, which keeps
/// the labels' band inside the frame (`chart-layout.pptx` slide 6).
#[test]
fn the_tick_label_position_moves_or_drops_the_labels() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, 20.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        tick_label_position: Some(TickLabelPosition::None),
        ..shown_axis()
    });
    assert!(!has_run(&c, "20"));
    if let Some(axis) = c.value_axis.as_mut() {
        axis.tick_label_position = Some(TickLabelPosition::High);
    }
    let drawn = plot_and_run(&c, "20");
    assert!(
        near(drawn.1, drawn.0.x + drawn.0.w + DEJAVU_OFFSET_10PT, 0.05),
        "{drawn:?}"
    );
    assert!(drawn.0.x + drawn.0.w + DEJAVU_OFFSET_10PT < W - 14.667);
}

/// The plot of `c` and where the last run saying `text` starts, laid out in DejaVu Sans.
fn plot_and_run(c: &ChartData<'_>, text: &str) -> (Rect, f64) {
    let plot = Rig::default().plot_text(c, W, H);
    let run = runs_of(&Rig::default().draw_text(c, W, H), text)
        .last()
        .map_or(f64::NAN, |r| r.x);
    (plot, run)
}

#[test]
fn tick_skips_thin_the_labels_and_the_marks() {
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[10.0, 20.0, 30.0], "FF0000")],
    );
    assert!(has_run(&c, "B"));
    c.category_axis = Some(ChartAxis {
        tick_label_skip: Some(2),
        ..shown_axis()
    });
    c.value_axis = Some(ChartAxis {
        min: Some(0.0),
        max: Some(30.0),
        major_unit: Some(10.0),
        tick_label_skip: Some(2),
        tick_mark_skip: Some(2),
        ..shown_axis()
    });
    assert!(!has_run(&c, "B") && has_run(&c, "A") && has_run(&c, "C"));
    assert!(has_run(&c, "20") && !has_run(&c, "10"));
}

/// `chart-layout.pptx` slide 2: a frame's corners are rounded by 10 pt unless
/// `c:roundedCorners val="0"`, the element being a `CT_Boolean` whose absence reads true.
#[test]
fn a_chart_frame_rounds_its_corners_unless_told_not_to() {
    let yellow = xml::<a::SolidColorFillProperties>(
        r#"<a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill>"#,
    );
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[1.0], "FF0000")]);
    c.space.fill = Some(Fill::Solid(&yellow));
    for (stated, rounded) in [(None, true), (Some(true), true), (Some(false), false)] {
        c.rounded_corners = stated;
        let frame = paths(&Rig::default().draw(&c, W, H))
            .into_iter()
            .next()
            .expect("the frame");
        assert_eq!(frame.curved, rounded, "{stated:?}");
    }
}

/// A side label's offset from its axis in DejaVu Sans at 10 pt, which stands for Calibri in
/// these charts: five sixths of its ascent (1901 of 2048) and half its descent (483), px
/// ([`crate::chart::common::axis::names::side_label_offset`]).
const DEJAVU_OFFSET_10PT: f64 = 40.0 / 3.0 * (5.0 / 6.0 * 1901.0 + 0.5 * 483.0) / 2048.0;

/// A value label up the left side ends its offset short of the axis, which grows with the
/// size (`testing/powerpoint-probes/chart-plot-area`).
#[test]
fn side_labels_stand_clear_of_the_axis_by_their_size() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, 40.0], "FF0000")]);
    c.value_axis = Some(shown_axis());
    let gap = |c: &ChartData<'_>| {
        let plot = Rig::default().plot_text(c, W, H);
        let items = Rig::default().draw_text(c, W, H);
        let run = runs_of(&items, "0").last().cloned().expect("zero");
        plot.x - (run.x + last_width(&items, "0"))
    };
    assert!(near(gap(&c), DEJAVU_OFFSET_10PT, 0.02), "{}", gap(&c));
    let twenty = sized(20);
    if let Some(axis) = c.value_axis.as_mut() {
        axis.text_properties = Some(&twenty);
    }
    let want = 2.0 * DEJAVU_OFFSET_10PT;
    assert!(near(gap(&c), want, 0.05), "{} against {want}", gap(&c));
}

/// How far under its axis a 10 pt label's baseline stands in DejaVu Sans: two thirds of the face's
/// ascent and the ascent in whole points, 9 of 9.28, px.
const DEJAVU_BELOW_10PT: f64 = 40.0 / 3.0 * 2.0 / 3.0 * 1901.0 / 2048.0 + 12.0;

/// A 10 pt label along the bottom stands under its axis by its face, and a 20 pt label at the top
/// of the side axis pushes the plot's top 22.94 px down the frame: 5 pt and half the label's line
/// (`chart-layout.pptx` slides 3 to 8).
#[test]
fn bottom_labels_and_large_side_labels_keep_their_measured_room() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, 40.0], "FF0000")]);
    c.category_axis = Some(shown_axis());
    c.value_axis = Some(shown_axis());
    let plot = Rig::default().plot_text(&c, W, H);
    let a = runs_of(&Rig::default().draw_text(&c, W, H), "A")[0].y;
    assert!(
        near(a - (plot.y + plot.h), DEJAVU_BELOW_10PT, 0.02),
        "{a} under {plot:?}"
    );
    let twenty = sized(20);
    if let Some(axis) = c.value_axis.as_mut() {
        axis.text_properties = Some(&twenty);
    }
    assert!(near(plot_of(&c).y, 22.94, 0.02), "{:?}", plot_of(&c));
}

fn plot_of(c: &ChartData<'_>) -> Rect {
    plot(c)
}

/// `chart-layout.pptx` slide 6: labels set `high` stand beyond the plot's right edge and
/// take their band there, the plot starting at the inset.
#[test]
fn high_side_labels_take_their_band_to_the_far_side() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, 40.0], "FF0000")]);
    c.value_axis = Some(shown_axis());
    let next_to = plot(&c);
    if let Some(axis) = c.value_axis.as_mut() {
        axis.tick_label_position = Some(TickLabelPosition::High);
    }
    let high = plot(&c);
    assert!(
        near(high.x, 14.667, 0.01) && near(high.w, next_to.w, 0.01),
        "{high:?} {next_to:?}"
    );
}

/// The order a two-series bar chart's legend lists its series in, under each direction,
/// grouping and legend position, as PowerPoint 16.113.4 for Mac drew them
/// (`testing/powerpoint-probes/vrt-variants`, `legend-order`).
#[test]
fn a_bar_charts_legend_lists_the_series_as_they_meet_the_eye() {
    use LegendPosition::{B, L, R, T};
    let labels = |c: &ChartData<'_>| -> Vec<String> {
        Rig::default().with(c, |chart| {
            legend_entries(chart)
                .expect("entries")
                .into_iter()
                .map(|e| e.label)
                .collect()
        })
    };
    let reversed = |direction, grouping, position| {
        let mut c = chart_data(
            ChartType::Bar,
            vec![named("S1", &[1.0], "FF0000"), named("S2", &[2.0], "00FF00")],
        );
        c.bar_direction = Some(direction);
        c.grouping = grouping;
        c.legend = Some(ChartLegend {
            position,
            ..ChartLegend::default()
        });
        labels(&c) == ["S2", "S1"]
    };
    let stacked = Some(ChartGrouping::Stacked);
    let clustered = Some(ChartGrouping::Clustered);
    for position in [B, R, T, L] {
        assert!(
            reversed(BarDirection::Bar, clustered, position),
            "{position:?}"
        );
        assert!(reversed(BarDirection::Bar, None, position), "{position:?}");
        assert!(
            !reversed(BarDirection::Bar, stacked, position),
            "{position:?}"
        );
        assert!(
            !reversed(BarDirection::Col, clustered, position),
            "{position:?}"
        );
    }
    for position in [R, L] {
        assert!(
            reversed(BarDirection::Col, stacked, position),
            "{position:?}"
        );
    }
    for position in [B, T] {
        assert!(
            !reversed(BarDirection::Col, stacked, position),
            "{position:?}"
        );
    }
}

/// A manual layout places the plot area, the title and the legend.
#[test]
fn a_manual_layout_places_the_plot_area_the_title_and_the_legend() {
    let mut c = chart_data(
        ChartType::Bar,
        vec![
            named("One", &[10.0, 20.0, 30.0], "FF0000"),
            named("Two", &[5.0, 15.0, 25.0], "00FF00"),
        ],
    );
    c.title = Some("Sales".to_owned());
    c.title_rich = typed("Sales");
    c.legend = Some(ChartLegend {
        position: LegendPosition::R,
        ..ChartLegend::default()
    });
    let edge = Some(LayoutMode::Edge);
    let mut moved = c.clone();
    moved.plot_area_layout = Some(ManualLayout {
        target: Some(LayoutTarget::Inner),
        x: Some(0.25),
        y: Some(0.25),
        width: Some(0.75),
        height: Some(0.75),
        x_mode: edge,
        y_mode: edge,
        width_mode: edge,
        height_mode: edge,
    });
    let p = plot(&moved);
    assert!(
        near(p.x, 240.0, 0.01) && near(p.y + p.h, 405.0, 0.01),
        "{p:?}"
    );

    let mut titled = c.clone();
    titled.title_layout = Some(ManualLayout {
        x: Some(0.1),
        y: Some(0.05),
        x_mode: edge,
        y_mode: edge,
        ..ManualLayout::default()
    });
    let items = Rig::default().draw_text(&titled, W, H);
    let title = &runs_of(&items, "Sales")[0];
    // The title's anchor, the middle of its baseline, stands where the layout names, as
    // SlideGlance 1 drew it at (96, 27).
    assert!(
        near(title.x + last_width(&items, "Sales") / 2.0, 96.0, 0.01),
        "{title:?}"
    );
    assert!(near(title.y, 27.0, 0.01), "{title:?}");

    let mut keyed = c.clone();
    if let Some(legend) = keyed.legend.as_mut() {
        legend.layout = Some(ManualLayout {
            x: Some(0.05),
            y: Some(0.05),
            x_mode: edge,
            y_mode: edge,
            ..ManualLayout::default()
        });
    }
    let key = fills(&Rig::default().draw(&keyed, W, H))
        .into_iter()
        .rev()
        .find(|d| d.bounds.width < 15.0)
        .expect("a key");
    assert!(
        key.bounds.x > 48.0 && key.bounds.x < 70.0 && key.bounds.y > 27.0 && key.bounds.y < 60.0,
        "{key:?}"
    );
}

/// The gridlines lie under the series; the axis lines and tick marks draw over a column, a
/// horizontal bar and an area chart's series and under a line chart's line, as the PDFs
/// PowerPoint 16.113.4 for Mac saved of `chart-effects/style-3` and of
/// `testing/powerpoint-probes/chart-plot-area`'s `axis-order` document drew them, so the
/// category axis line covers the bars' and the areas' feet.
#[test]
fn the_axis_lines_draw_over_bars_and_areas_and_under_lines() {
    for (chart_type, direction, over) in [
        (ChartType::Bar, Some(BarDirection::Col), true),
        (ChartType::Bar, Some(BarDirection::Bar), true),
        (ChartType::Area, None, true),
        (ChartType::Line, None, false),
    ] {
        let horizontal = direction == Some(BarDirection::Bar);
        let mut c = chart_data(chart_type, vec![named("One", &[10.0, 20.0], "FF0000")]);
        c.bar_direction = direction;
        c.value_axis = Some(ChartAxis {
            major_gridlines: true,
            ..shown_axis()
        });
        c.category_axis = Some(shown_axis());
        let area = plot(&c);
        let drawn = paths(&Rig::default().draw(&c, W, H));
        let red = |d: &Drawn| {
            hex(d) == "FF0000" || d.stroke.is_some_and(|(s, _)| s.rgb == Rgb::new(0xFF, 0, 0))
        };
        // A line along the plot's width (or, for a horizontal bar chart, its height).
        let across = |d: &Drawn| {
            d.fill.is_none()
                && if horizontal {
                    d.bounds.width < 1e-9 && (d.bounds.height - area.h).abs() < 1.0
                } else {
                    d.bounds.height < 1e-9 && (d.bounds.width - area.w).abs() < 1.0
                }
        };
        let from_axis = |d: &Drawn| {
            if horizontal {
                d.bounds.x - area.x
            } else {
                area.y + area.h - d.bounds.y
            }
        };
        let first_series = drawn.iter().position(red).expect("the series");
        let last_series = drawn.iter().rposition(red).expect("the series");
        let axis = drawn
            .iter()
            .position(|d| across(d) && from_axis(d).abs() < 0.6)
            .expect("the category axis line");
        let gridline = drawn
            .iter()
            .position(|d| across(d) && from_axis(d) > 1.0)
            .expect("a gridline");
        let what =
            format!("{chart_type:?} {direction:?}: {gridline} {first_series} {last_series} {axis}");
        assert!(gridline < first_series && gridline < axis, "{what}");
        if over {
            assert!(last_series < axis, "{what}");
        } else {
            assert!(axis < first_series, "{what}");
        }
    }
}
