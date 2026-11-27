//! What the chart's parts share: legend keys, bar paint, the smoothed curve, tick marks,
//! numbers, varied colours, stacking, bar slots, blanks and data label settings
//! (SlideGlance 1's chart `common.rs` tests).

use std::f64::consts::PI;

use slideglance_color::{OFFICE_ACCENTS, ResolvedColor, Rgb};
use slideglance_draw::PathEl;
use typecore_model::chart::{
    ChartData, ChartDataLabel, ChartDataLabels, ChartGrouping, ChartSeries, ChartTrendline,
    ChartType, DisplayBlanksAs, NumberFormat, TickMark, TrendlineType,
};
use typecore_model::resolve::Effects;

use crate::chart::common::bars::style_bar_fill;
use crate::chart::common::colors::{first_slice_angle, pie_slice_color, point_color};
use crate::chart::common::labels::{
    compose_point_label, resolve_point_label, resolve_series_data_labels,
};
use crate::chart::common::legend::{legend_entries, legend_key_room, line_key_extra};
use crate::chart::common::smooth::smooth_path;
use crate::chart::common::values::{
    Stacking, bar_slots, general_number, resolved_values, stack_layout, stacking, value_text,
};
use crate::chart::common::{minor_tick_lengths, pt_px, tick_lengths};
use crate::chart::rig::{Rig, effects, groups, near};
use crate::chart::scale::Rect;
use crate::spec::{FillSpec, GradientSpec};
use crate::spec::{fill::GradientKind, fill::Mirror, fill::Stop};

/// `chart-look.pptx` slide 8: a legend that lists a trendline draws the series' key as long
/// as the trendline's, 25.2 pt; without one the series' key is 19.2 pt.
#[test]
fn a_legend_with_a_trendline_draws_every_line_key_at_its_length() {
    let mut chart = ChartData {
        chart_type: ChartType::Line,
        series: vec![ChartSeries {
            name: Some("Orders".to_owned()),
            values: vec![3.0, 5.0, 4.0],
            ..ChartSeries::default()
        }],
        categories: vec!["J".to_owned(), "F".to_owned(), "M".to_owned()],
        ..ChartData::default()
    };
    Rig::default().with(&chart, |c| {
        let plain = legend_entries(c).expect("entries");
        assert_eq!(plain.len(), 1);
        assert!(near(plain[0].key_pt, 19.2, 1e-9));
        assert!(near(line_key_extra(&plain), 0.0, 1e-9));
    });
    chart.series[0].trendlines = vec![ChartTrendline {
        trendline_type: TrendlineType::MovingAvg,
        period: Some(3),
        name: Some("Three-point average".to_owned()),
        ..ChartTrendline::default()
    }];
    Rig::default().with(&chart, |c| {
        let with = legend_entries(c).expect("entries");
        assert_eq!(with.len(), 2);
        assert!(with.iter().all(|e| near(e.key_pt, 25.2, 1e-9)));
        assert!(near(line_key_extra(&with), pt_px(6.0), 1e-9));
        // A key's room is its length and the gap, the same for both.
        let font = 13.33;
        assert!(near(
            legend_key_room(&with[0], font),
            legend_key_room(&with[1], font),
            1e-9
        ));
        assert!(near(
            legend_key_room(&with[0], font),
            pt_px(25.2) + 2.7,
            1e-9
        ));
    });
}

/// A column series' own shadow that flattens and leans is drawn under the bar as a
/// transformed copy of the bar's rectangle, as PowerPoint 16.113.2 drew it; the filter chain
/// alone cannot map a silhouette.
#[test]
fn a_bars_scaled_or_skewed_shadow_is_a_copy_of_the_bar() {
    let leaning = effects(
        r#"<a:effectLst><a:outerShdw blurRad="76200" sy="50000" kx="-1200000" algn="bl" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw></a:effectLst>"#,
    );
    let color = ResolvedColor::opaque(Rgb::new(0x44, 0x72, 0xC4));
    let mut series = ChartSeries {
        color,
        ..ChartSeries::default()
    };
    series.look.effects = Some(Effects::List(&leaning));
    let data = ChartData::default();
    let bar = Rig::default().with(&data, |c| {
        c.style_painted_bar(
            &series,
            0,
            &color,
            false,
            Rect::new(10.0, 20.0, 40.0, 100.0),
        )
        .expect("a bar")
        .expect("a series with effects paints its bar")
    });
    assert_eq!(groups(&bar.shadow).leaning, 1);
}

/// PowerPoint 16.113.2's own curve through seven points of a smoothed line, read from its
/// PDF export: every control point within 0.01 pt.
#[test]
fn a_smoothed_line_takes_powerpoints_control_points() {
    let points = [
        (119.143, 448.4),
        (239.429, 439.48),
        (359.714, 91.6),
        (480.0, 100.52),
        (600.286, 403.8),
        (720.571, 394.88),
        (840.857, 225.4),
    ];
    let powerpoint = [
        [152.858, 445.9, 205.714, 489.484, 239.429, 439.48],
        [279.524, 380.013, 319.619, 148.093, 359.714, 91.6],
        [394.619, 42.42, 445.095, 55.222, 480.0, 100.52],
        [520.095, 152.553, 560.19, 354.74, 600.286, 403.8],
        [638.449, 450.497, 682.408, 423.181, 720.571, 394.88],
        [760.667, 365.147, 800.762, 281.893, 840.857, 225.4],
    ];
    let path = smooth_path(&points).expect("a path").expect("a curve");
    let drawn: Vec<[f64; 6]> = path
        .elements()
        .iter()
        .filter_map(|e| match e {
            PathEl::CubicTo(a, b, c) => Some([a.x, a.y, b.x, b.y, c.x, c.y]),
            _ => None,
        })
        .collect();
    assert_eq!(drawn.len(), powerpoint.len());
    for (got, want) in drawn.iter().zip(powerpoint) {
        for (g, w) in got.iter().zip(want) {
            assert!(near(*g, w, 0.01), "{got:?} against {want:?}");
        }
    }
}

/// A gradient of `stops`, grey levels at positions.
fn grey_gradient(stops: &[(f64, u8)]) -> FillSpec {
    FillSpec::Gradient(GradientSpec {
        stops: stops
            .iter()
            .map(|&(position, v)| Stop {
                position,
                color: ResolvedColor::opaque(Rgb::new(v, v, v)),
            })
            .collect(),
        angle: 270.0,
        scaled: false,
        kind: GradientKind::Linear,
        center: None,
        tile_rect: None,
        flip: Mirror::default(),
        rotate_with_shape: true,
    })
}

/// A style bar's two-stop gradient, and a series' own, runs along PowerPoint's measured
/// curve: 616161 to C5C5C5, the probe's grey bar, is AAAAAA halfway (0.7316 of the way)
/// and 737373 at a tenth, where a shape's half cosine in linear light draws 9D9D9D and
/// 656565. A three-stop gradient keeps its own stops.
#[test]
fn a_bar_gradient_runs_along_powerpoints_curve() {
    let FillSpec::Gradient(two) = style_bar_fill(&grey_gradient(&[(0.0, 0x61), (1.0, 0xC5)]))
    else {
        panic!("a gradient");
    };
    assert_eq!(two.stops.len(), 21);
    let at = |position: f64| {
        two.stops
            .iter()
            .find(|s| near(s.position, position, 1e-9))
            .map(|s| s.color.rgb)
    };
    assert_eq!(at(0.5), Some(Rgb::new(0xAA, 0xAA, 0xAA)));
    assert_eq!(at(0.1), Some(Rgb::new(0x73, 0x73, 0x73)));
    let FillSpec::Gradient(three) =
        style_bar_fill(&grey_gradient(&[(0.0, 0), (0.5, 100), (1.0, 255)]))
    else {
        panic!("a gradient");
    };
    assert_eq!(three.stops.len(), 3);
}

/// 3.17 pt a side for a major mark and 2.38 pt for a minor one.
#[test]
fn tick_marks_run_as_far_as_powerpoints() {
    let px = |(a, b): (f64, f64)| ((a * 100.0).round() / 100.0, (b * 100.0).round() / 100.0);
    assert_eq!(px(tick_lengths(TickMark::Out)), (0.0, 4.23));
    assert_eq!(px(tick_lengths(TickMark::In)), (4.23, 0.0));
    assert_eq!(px(tick_lengths(TickMark::Cross)), (4.23, 4.23));
    assert_eq!(px(minor_tick_lengths(TickMark::Cross)), (3.17, 3.17));
    assert_eq!(px(minor_tick_lengths(TickMark::None)), (0.0, 0.0));
}

#[test]
fn general_numbers_are_never_abbreviated() {
    assert_eq!(general_number(1_500.0), "1500");
    assert_eq!(general_number(16_000.0), "16000");
    assert_eq!(general_number(1_600_000.0), "1600000");
    assert_eq!(general_number(2_000_000_000.0), "2000000000");
    assert_eq!(general_number(-2.5), "-2.5");
    assert_eq!(general_number(0.1 + 0.2), "0.3");
    assert_eq!(general_number(150_000_000_000.0), "1.5E+11");
    assert_eq!(general_number(0.0), "0");
}

/// `General`, and a code outside the subset, fall back to the general form; a code inside
/// it draws through it.
#[test]
fn value_text_draws_through_a_format_it_reads() {
    assert_eq!(value_text(15_000.0, None), "15000");
    assert_eq!(value_text(15_000.0, Some("General")), "15000");
    assert_eq!(value_text(15_000.0, Some("yyyy")), "15000");
    assert_eq!(value_text(15_000.0, Some("#,##0")), "15,000");
}

/// A chart of `count` series, each in 090909, stating its fill or not, under `vary`.
fn varying<'a>(vary: Option<bool>, stated: bool, count: usize) -> ChartData<'a> {
    let series = ChartSeries {
        color: ResolvedColor::opaque(Rgb::new(9, 9, 9)),
        color_stated: stated,
        values: vec![1.0, 2.0, 3.0],
        ..ChartSeries::default()
    };
    ChartData {
        vary_colors: vary,
        series: vec![series; count],
        ..ChartData::default()
    }
}

/// Each row is a chart PowerPoint was given and the bar colours it drew: `true` for accents
/// 1 to 3, `false` for the series colour.
#[test]
fn points_vary_as_powerpoint_drew_them() {
    let rows = [
        (None, false, 1, true),
        (None, true, 1, false),
        (Some(true), true, 1, false),
        (Some(false), false, 1, false),
        (Some(true), false, 2, false),
        (None, false, 2, false),
    ];
    for (vary, stated, count, varies) in rows {
        let chart = varying(vary, stated, count);
        for idx in 0..3u32 {
            let want = if varies {
                OFFICE_ACCENTS[idx as usize]
            } else {
                Rgb::new(9, 9, 9)
            };
            assert_eq!(
                point_color(&chart, &chart.series[0], idx).rgb,
                want,
                "{vary:?} {stated} {count} {idx}"
            );
        }
    }
}

/// A pie whose series states a fill is one colour, as PowerPoint drew it; one that states
/// none takes a colour per slice, and so does every ring of a doughnut.
#[test]
fn slices_vary_unless_the_series_states_a_fill() {
    assert_eq!(
        pie_slice_color(2, &varying(None, true, 1)).rgb,
        Rgb::new(9, 9, 9)
    );
    assert_eq!(
        pie_slice_color(2, &varying(None, false, 1)).rgb,
        OFFICE_ACCENTS[2]
    );
    assert_eq!(
        pie_slice_color(2, &varying(None, false, 2)).rgb,
        OFFICE_ACCENTS[2]
    );
    assert_eq!(
        pie_slice_color(2, &varying(Some(false), false, 1)).rgb,
        Rgb::new(9, 9, 9)
    );
}

#[test]
fn the_first_slice_angle_starts_at_twelve_and_turns_clockwise() {
    assert!(near(
        first_slice_angle(&ChartData::default()),
        -PI / 2.0,
        1e-12
    ));
    let turned = ChartData {
        first_slice_angle: Some(90),
        ..ChartData::default()
    };
    assert!(near(first_slice_angle(&turned), 0.0, 1e-12));
}

#[test]
fn grouping_decides_the_stacking() {
    let with = |grouping: Option<ChartGrouping>| {
        stacking(&ChartData {
            grouping,
            ..ChartData::default()
        })
    };
    assert_eq!(with(None), Stacking::None);
    assert_eq!(with(Some(ChartGrouping::Clustered)), Stacking::None);
    assert_eq!(with(Some(ChartGrouping::Stacked)), Stacking::Stacked);
    assert_eq!(with(Some(ChartGrouping::PercentStacked)), Stacking::Percent);
}

fn series_of<'a>(values: &[f64]) -> ChartSeries<'a> {
    ChartSeries {
        values: values.to_vec(),
        ..ChartSeries::default()
    }
}

#[test]
fn a_stack_piles_series_on_one_another_and_negatives_the_other_way() {
    let layout = stack_layout(&[series_of(&[1.0, 2.0]), series_of(&[3.0, 4.0])], 2, false);
    assert_eq!(layout.bases[0], vec![0.0, 0.0]);
    assert_eq!(layout.tops[0], vec![1.0, 2.0]);
    assert_eq!(layout.bases[1], vec![1.0, 2.0]);
    assert_eq!(layout.tops[1], vec![4.0, 6.0]);
    assert_eq!((layout.max, layout.min), (6.0, 0.0));
    let mixed = stack_layout(&[series_of(&[-2.0]), series_of(&[3.0])], 1, false);
    assert_eq!(mixed.tops[0], vec![-2.0]);
    assert_eq!(mixed.bases[1], vec![0.0]);
    assert_eq!((mixed.min, mixed.max), (-2.0, 3.0));
    let percent = stack_layout(&[series_of(&[1.0]), series_of(&[3.0])], 1, true);
    assert!(near(percent.tops[0][0], 0.25, 1e-12) && near(percent.tops[1][0], 1.0, 1e-12));
    assert!(near(percent.max, 1.0, 1e-12));
}

/// Unstated, a bar takes a gap of 150 and no overlap; the gap narrows the bar, the overlap
/// moves the bars together, and full overlap puts every series in one place. PowerPoint's
/// reading of a stacked chart that states neither is gap 150, overlap 0.
#[test]
fn bar_slots_follow_the_gap_and_the_overlap() {
    let slots = bar_slots(70.0, 2, None, None);
    assert!(
        near(slots.size, 20.0, 1e-12)
            && near(slots.offset, 15.0, 1e-12)
            && near(slots.step, 20.0, 1e-12)
    );
    let wide = bar_slots(100.0, 1, Some(0.0), None);
    assert!(near(wide.size, 100.0, 1e-12) && near(wide.offset, 0.0, 1e-12));
    let narrow = bar_slots(100.0, 1, Some(100.0), None);
    assert!(near(narrow.size, 50.0, 1e-12) && near(narrow.offset, 25.0, 1e-12));
    let apart = bar_slots(100.0, 2, Some(0.0), Some(0.0));
    assert!(near(apart.step, apart.size, 1e-12));
    let overlapped = bar_slots(100.0, 2, Some(0.0), Some(50.0));
    assert!(near(overlapped.step, overlapped.size * 0.5, 1e-12));
    let separated = bar_slots(100.0, 2, Some(0.0), Some(-50.0));
    assert!(separated.step > separated.size);
    let stacked = bar_slots(100.0, 3, Some(100.0), Some(100.0));
    assert!(
        near(stacked.size, 50.0, 1e-12)
            && near(stacked.offset, 25.0, 1e-12)
            && near(stacked.step, 0.0, 1e-12)
    );
    let unstated = bar_slots(90.0, 3, None, None);
    assert!(
        near(unstated.size, 20.0, 1e-12)
            && near(unstated.step, 20.0, 1e-12)
            && near(unstated.offset, 15.0, 1e-12)
    );
}

/// A blank is left out unstated and as `gap`, put at the baseline as `zero`, and joined to
/// its neighbours as `span`, a run at the end having nothing to span to.
#[test]
fn blanks_follow_the_stated_policy() {
    assert_eq!(
        resolved_values(&[1.0, f64::NAN, 3.0], None),
        vec![Some(1.0), None, Some(3.0)]
    );
    assert_eq!(
        resolved_values(&[1.0, f64::NAN, 3.0], Some(DisplayBlanksAs::Gap)),
        vec![Some(1.0), None, Some(3.0)]
    );
    assert_eq!(
        resolved_values(&[1.0, f64::NAN, 3.0], Some(DisplayBlanksAs::Zero)),
        vec![Some(1.0), Some(0.0), Some(3.0)]
    );
    assert_eq!(
        resolved_values(&[1.0, f64::NAN, f64::NAN, 4.0], Some(DisplayBlanksAs::Span)),
        vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0)]
    );
    assert_eq!(
        resolved_values(&[1.0, f64::NAN], Some(DisplayBlanksAs::Span)),
        vec![Some(1.0), None]
    );
}

#[test]
fn a_labels_format_and_bubble_size_shape_its_text() {
    let formatted = ChartDataLabels {
        show_value: Some(true),
        number_format: Some(NumberFormat {
            format_code: "0.0%".to_owned(),
            source_linked: None,
        }),
        ..ChartDataLabels::default()
    };
    assert_eq!(
        compose_point_label(Some(&formatted), None, 0.125, None, None, None, None).as_deref(),
        Some("12.5%")
    );
    let sized = ChartDataLabels {
        show_value: Some(true),
        show_bubble_size: Some(true),
        ..ChartDataLabels::default()
    };
    assert_eq!(
        compose_point_label(Some(&sized), None, 5.0, None, None, None, Some(120.0)).as_deref(),
        Some("5, 120")
    );
}

/// A point's own `c:dLbl` deletes its label or overrides the series' settings; a series
/// deleting its labels turns off the chart's.
#[test]
fn a_point_label_overrides_or_deletes_and_a_series_delete_wins() {
    let deleting = ChartDataLabels {
        show_value: Some(true),
        per_point: vec![ChartDataLabel {
            idx: 1,
            labels: ChartDataLabels {
                delete: Some(true),
                ..ChartDataLabels::default()
            },
            ..ChartDataLabel::default()
        }],
        ..ChartDataLabels::default()
    };
    assert!(resolve_point_label(Some(&deleting), &ChartSeries::default(), 0).is_some());
    assert!(resolve_point_label(Some(&deleting), &ChartSeries::default(), 1).is_none());
    let overriding = ChartDataLabels {
        show_value: Some(true),
        per_point: vec![ChartDataLabel {
            idx: 1,
            labels: ChartDataLabels {
                show_category_name: Some(true),
                ..ChartDataLabels::default()
            },
            ..ChartDataLabel::default()
        }],
        ..ChartDataLabels::default()
    };
    let point =
        resolve_point_label(Some(&overriding), &ChartSeries::default(), 1).expect("a label");
    assert_eq!(
        (point.labels.show_category_name, point.labels.show_value),
        (Some(true), Some(true))
    );
    let chart = ChartData {
        data_labels: Some(ChartDataLabels {
            show_value: Some(true),
            ..ChartDataLabels::default()
        }),
        ..ChartData::default()
    };
    let series = ChartSeries {
        data_labels: Some(ChartDataLabels {
            delete: Some(true),
            ..ChartDataLabels::default()
        }),
        ..ChartSeries::default()
    };
    assert!(Rig::default().with(&chart, |c| resolve_series_data_labels(c, &series).is_none()));
}
