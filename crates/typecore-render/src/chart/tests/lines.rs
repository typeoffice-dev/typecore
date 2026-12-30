//! Where a line's points stand, how wide series lines and their keys are drawn, and the
//! second value axis.

use typecore_color::Rgb;
use typecore_draw::{Coverage, EdgeMode};
use typecore_model::chart::{
    AxisGroup, BarDirection, ChartAxis, ChartData, ChartLegend, ChartLines, ChartTrendline,
    ChartType, CrossBetween, LegendPosition, ScatterStyle, TickMark, TrendlineType,
};

use crate::chart::rig::{
    Drawn, Rig, chart_data, dealt, filled, line, paths, runs, series, stroked,
};

const W: f64 = 960.0;
const H: f64 = 540.0;

/// A second value axis stands on the plot's right as the first one stands on its left: its
/// out marks are as long as the first axis's (a third of the ascent of its names, 4.125 px) and run
/// right of the line, its labels start one
/// side label offset from it (DejaVu Sans's, which stands for Calibri here: five sixths of
/// its ascent and half its descent at 10 pt, 11.89 px), and an axis stating `none` draws no
/// marks.
#[test]
fn a_secondary_value_axis_is_laid_out_as_the_first_one_mirrored() {
    let drawn = |mark: Option<TickMark>| {
        let mut primary = series(&[1.0, 2.0, 3.0], "FF0000");
        primary.sub_chart_type = Some(ChartType::Bar);
        let mut secondary = series(&[100.0, 200.0, 300.0], "0000FF");
        secondary.sub_chart_type = Some(ChartType::Line);
        secondary.axis_group = Some(AxisGroup::Secondary);
        let mut c = chart_data(ChartType::Bar, vec![primary, secondary]);
        c.is_combo = true;
        c.secondary_value_axis = Some(ChartAxis {
            delete: Some(false),
            major_tick_mark: mark,
            ..ChartAxis::default()
        });
        Rig::default().draw_text(&c, W, H)
    };
    let items = drawn(Some(TickMark::Out));
    let lines = paths(&items);
    // The axis line is the rightmost upright one.
    let axis_x = lines
        .iter()
        .filter(|d| d.fill.is_none() && d.bounds.width < 1e-9 && d.bounds.height > 1.0)
        .map(|d| d.bounds.x)
        .fold(f64::MIN, f64::max);
    let marks_of = |lines: &[Drawn]| -> Vec<f64> {
        lines
            .iter()
            .filter(|d| d.fill.is_none() && d.bounds.height < 1e-9)
            .filter(|d| (d.bounds.x - axis_x).abs() < 0.01 && d.bounds.width > 0.5)
            .map(|d| d.bounds.width)
            .collect()
    };
    let marks = marks_of(&lines);
    assert!(marks.len() >= 3, "{marks:?}");
    assert!(marks.iter().all(|m| (m - 4.125).abs() < 0.01), "{marks:?}");
    let starts: Vec<f64> = runs(&items)
        .iter()
        .filter(|r| r.x > axis_x)
        .map(|r| r.x)
        .collect();
    assert!(
        starts.len() >= 3 && starts.iter().all(|x| (x - axis_x - 11.89).abs() < 0.2),
        "{starts:?} from {axis_x}"
    );
    let bare = drawn(Some(TickMark::None));
    assert!(marks_of(&paths(&bare)).is_empty());
}

/// The plot starts after the value labels and runs to 14.7 px short of the frame; a line's
/// points sit in the middle of each category unless the value axis says `midCat`.
#[test]
fn line_points_sit_mid_category_unless_the_value_axis_says_mid_cat() {
    let first_x = |cross: Option<CrossBetween>| {
        let mut c = chart_data(
            ChartType::Line,
            vec![series(&[1.0, 2.0, 3.0, 4.0], "000000")],
        );
        c.categories = vec!["A".into(), "B".into(), "C".into(), "D".into()];
        c.value_axis = Some(ChartAxis {
            delete: Some(false),
            cross_between: cross,
            ..ChartAxis::default()
        });
        let items = Rig::default().draw(&c, W, H);
        stroked(&items, "000000")
            .iter()
            .find(|d| d.bounds.width > 100.0 && d.bounds.height > 10.0)
            .map(|d| d.bounds.x)
            .expect("the line")
    };
    let left = first_x(Some(CrossBetween::MidCat));
    let width = W - 14.7 - left;
    assert!((20.0..40.0).contains(&left), "{left}");
    assert!((first_x(None) - (left + width / 8.0)).abs() < 0.01);
    assert!((first_x(Some(CrossBetween::Between)) - (left + width / 8.0)).abs() < 0.01);
}

/// A bar chart's category axis runs up from the value axis: the first category is the
/// bottom row and the first series the lowest bar of its cluster; `maxMin` turns it top
/// down.
#[test]
fn a_bar_chart_stacks_its_rows_and_clusters_from_the_bottom() {
    let ys = |top_down: bool| {
        let mut c = chart_data(
            ChartType::Bar,
            vec![series(&[1.0, 2.0], "FF0000"), series(&[3.0, 4.0], "00FF00")],
        );
        c.bar_direction = Some(BarDirection::Bar);
        c.categories = vec!["A".into(), "B".into()];
        c.category_axis = Some(ChartAxis {
            delete: Some(false),
            reverse_order: top_down.then_some(true),
            ..ChartAxis::default()
        });
        let items = Rig::default().draw(&c, W, H);
        let mut found: Vec<f64> = filled(&items, "FF0000")
            .iter()
            .map(|d| d.bounds.y)
            .collect();
        found.extend(filled(&items, "00FF00").iter().map(|d| d.bounds.y));
        assert_eq!(found.len(), 4);
        found
    };
    let up = ys(false);
    assert!(up[0] > up[1], "category A under B: {up:?}");
    assert!(up[0] > up[2], "series 1 under series 2: {up:?}");
    let down = ys(true);
    assert!(down[0] < down[1], "maxMin puts A on top: {down:?}");
}

#[test]
fn a_line_series_stating_no_smooth_is_curved_and_one_stating_it_off_is_straight() {
    for (smooth, curved) in [(None, true), (Some(true), true), (Some(false), false)] {
        let mut s = series(&[1.0, 3.0, 2.0, 4.0], "0000FF");
        s.smooth = smooth;
        let items = Rig::default().draw(&chart_data(ChartType::Line, vec![s]), W, H);
        let line = stroked(&items, "0000FF")
            .into_iter()
            .find(|d| d.bounds.width > 100.0)
            .expect("the line");
        assert_eq!(line.curved, curved, "{smooth:?}");
    }
}

/// The width, px, the series line of `c` in 123456 is drawn at under the theme of `rig`.
fn series_width(rig: &Rig, c: &ChartData<'_>) -> f64 {
    stroked(&rig.draw(c, W, H), "123456")
        .iter()
        .find(|d| d.bounds.width > 100.0)
        .and_then(|d| d.stroke.map(|s| s.1))
        .expect("the series line")
}

/// PowerPoint 16.113 for Mac, under a 0.75 pt first line style: 2.25 pt with no style and
/// styles 1-8, 3.75 pt under 9-24 and 33-48, 5.25 pt under 25-32; a stated width wins over
/// the style. Under a 2 pt first line style the rows give 6, 10 and 14 pt.
#[test]
fn an_unstated_series_width_follows_the_chart_style_row() {
    let one_pt =
        line(r#"<a:ln w="12700"><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:ln>"#);
    let width = |style: Option<u32>, stated: bool, theme: Option<u32>| {
        let mut s = series(&[1.0, 3.0, 2.0, 4.0], "123456");
        if stated {
            s.look.line = Some(&one_pt);
        }
        let mut c = chart_data(ChartType::Line, vec![s]);
        c.style = style;
        let rig = theme.map_or_else(Rig::default, Rig::with_lines);
        (series_width(&rig, &c) * 100.0).round() / 100.0
    };
    assert_eq!(width(None, false, None), 3.0);
    assert_eq!(width(Some(8), false, None), 3.0);
    assert_eq!(width(Some(10), false, None), 5.0);
    assert_eq!(width(Some(34), false, None), 5.0);
    assert_eq!(width(Some(26), false, None), 7.0);
    assert_eq!(width(Some(26), true, None), 1.33);
    assert_eq!(width(Some(2), false, Some(25_400)), 8.0);
    assert_eq!(width(Some(9), false, Some(25_400)), 13.33);
    assert_eq!(width(Some(26), false, Some(25_400)), 18.67);
}

/// Pixels show each line of a flat chart whole pixels wide, at least one, and one stating `w="0"` as
/// thin as they show any: PowerPoint 16.114 drew gridlines, axes, the outlines of columns and slanted
/// lines of 0 to 0.25 pt one pixel wide (`testing/powerpoint-probes/text-outline-width`,
/// `other-outlines`).
#[test]
fn the_lines_of_a_flat_chart_are_whole_pixels_wide_and_kept_at_width_0() {
    for (emu, px) in [(0, 0.0), (500, 0.052), (19_050, 2.0)] {
        let stated = line(&format!(
            r#"<a:ln w="{emu}"><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:ln>"#
        ));
        let look = |kind| {
            let mut one = series(&[1.0, 3.0, 2.0], "00FF00");
            one.look.line = Some(&stated);
            let mut c = chart_data(kind, vec![one]);
            c.value_axis = Some(ChartAxis {
                delete: Some(false),
                line: Some(&stated),
                major_gridlines: true,
                major_gridline: Some(&stated),
                ..ChartAxis::default()
            });
            stroked(&Rig::default().draw(&c, W, H), "123456")
        };
        let (columns, sloping) = (look(ChartType::Bar), look(ChartType::Line));
        // An axis, gridlines, and three columns or the line through the points.
        assert!(columns.len() >= 7 && sloping.len() >= 5, "at {emu} EMU");
        for one in columns.iter().chain(&sloping) {
            let width = one.stroke.expect("a line").1;
            assert!((width - px).abs() < 1e-3, "{width} at {emu} EMU");
            assert_eq!(one.edges, (EdgeMode::Whole, Some(Coverage::Eighths)));
        }
    }
}

/// PowerPoint 16.113 for Mac: the key of a stated 6 pt line and of an unstated 5.25 pt one
/// under style 26 came out 4 pt, the keys of 2.25 pt lines 2.25 pt.
#[test]
fn a_legend_key_draws_the_series_line_at_most_4_pt_wide() {
    let six_pt =
        line(r#"<a:ln w="76200"><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:ln>"#);
    let key_width = |style: Option<u32>, stated: bool| {
        let mut s = series(&[1.0, 3.0, 2.0], "123456");
        if stated {
            s.look.line = Some(&six_pt);
        }
        let mut c = chart_data(ChartType::Line, vec![s]);
        c.style = style;
        c.legend = Some(ChartLegend {
            position: LegendPosition::B,
            ..ChartLegend::default()
        });
        stroked(&Rig::default().draw(&c, W, H), "123456")
            .last()
            .and_then(|d| d.stroke.map(|s| (s.1 * 100.0).round() / 100.0))
            .expect("a key")
    };
    assert_eq!(key_width(None, true), 5.33);
    assert_eq!(key_width(Some(26), false), 5.33);
    assert_eq!(key_width(None, false), 3.0);
}

/// PowerPoint 16.113 for Mac, no `c:style`: the gridlines and the hi-low lines take the
/// theme's first line style, and a series stating no width three times it.
#[test]
fn unstated_widths_follow_the_themes_first_line_style() {
    let strokes = |theme: Option<u32>| {
        let mut c = chart_data(
            ChartType::Line,
            vec![
                series(&[1.0, 3.0, 2.0], "123456"),
                series(&[2.0, 1.0, 4.0], "654321"),
            ],
        );
        c.hi_low_lines = Some(ChartLines::default());
        c.value_axis = Some(ChartAxis {
            delete: Some(false),
            major_gridlines: true,
            ..ChartAxis::default()
        });
        let rig = theme.map_or_else(Rig::default, Rig::with_lines);
        let items = rig.draw(&c, W, H);
        let width = |hex: &str| {
            stroked(&items, hex)
                .iter()
                .find_map(|d| d.stroke.map(|s| (s.1 * 100.0).round() / 100.0))
                .expect(hex)
        };
        (width("000000"), width("123456"))
    };
    assert_eq!(strokes(Some(6_350)), (0.67, 2.0));
    assert_eq!(strokes(Some(19_050)), (2.0, 6.0));
    assert_eq!(strokes(Some(9_525)), (1.0, 3.0));
    assert_eq!(strokes(Some(12_700)), (1.33, 4.0));
    assert_eq!(strokes(Some(25_400)).1, 8.0);
    assert_eq!(strokes(None), (1.0, 3.0));
}

/// PowerPoint 16.113 for Mac drew no line, in the plot or the legend key, for a line or
/// scatter series whose `a:ln` holds `a:noFill`, and drew its markers; the series beside it
/// kept their lines.
#[test]
fn a_hidden_series_line_leaves_its_markers_in_line_and_scatter_charts() {
    let hidden = line("<a:ln><a:noFill/></a:ln>");
    for chart_type in [ChartType::Line, ChartType::Scatter] {
        let mut middle = series(&[2.0, 1.0, 3.0], "222222");
        middle.look.line = Some(&hidden);
        let mut c = chart_data(
            chart_type,
            vec![
                series(&[1.0, 3.0, 2.0], "111111"),
                middle,
                series(&[3.0, 2.0, 1.0], "333333"),
            ],
        );
        c.scatter_style = Some(ScatterStyle::LineMarker);
        c.legend = Some(ChartLegend {
            position: LegendPosition::R,
            ..ChartLegend::default()
        });
        // Markers stating nothing take the automatic colour of their place, here the
        // second of three accents.
        c.theme_accents = vec![
            Rgb::new(0xAA, 0xAA, 0xAA),
            Rgb::new(0xBB, 0xBB, 0xBB),
            Rgb::new(0xCC, 0xCC, 0xCC),
        ];
        let items = Rig::default().draw(&dealt(c), W, H);
        for kept in ["111111", "333333"] {
            assert!(
                stroked(&items, kept).iter().any(|d| d.fill.is_none()),
                "{chart_type:?} {kept}"
            );
        }
        assert!(stroked(&items, "222222").is_empty(), "{chart_type:?}");
        assert!(!filled(&items, "BBBBBB").is_empty(), "{chart_type:?}");
    }
}

/// A series' trendline is drawn over it in the line it states.
#[test]
fn a_line_series_trendline_is_drawn_as_it_states() {
    let dashed = line(
        r#"<a:ln w="12700"><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill><a:prstDash val="dash"/></a:ln>"#,
    );
    let mut s = series(&[1.0, 2.0, 3.0, 4.0], "FF0000");
    s.trendlines = vec![ChartTrendline {
        trendline_type: TrendlineType::Linear,
        line: Some(&dashed),
        ..ChartTrendline::default()
    }];
    let items = Rig::default().draw(&chart_data(ChartType::Line, vec![s]), W, H);
    let drawn = stroked(&items, "00FF00");
    assert_eq!(drawn.len(), 1);
    assert!(!drawn[0].dash.is_empty());
}

#[test]
fn a_horizontal_bar_chart_draws_its_bars() {
    let mut c = chart_data(ChartType::Bar, vec![series(&[10.0, 20.0], "000000")]);
    c.bar_direction = Some(BarDirection::Bar);
    let bars = filled(&Rig::default().draw(&c, W, H), "000000");
    assert_eq!(bars.len(), 2);
    // The longer value is the longer bar, across the plot.
    assert!(bars[1].bounds.width > 1.9 * bars[0].bounds.width);
}
