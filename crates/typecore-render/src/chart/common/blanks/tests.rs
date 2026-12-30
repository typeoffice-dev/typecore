//! What each kind of chart draws at a blank and at a cell holding `#N/A`.

use typecore_model::chart::{
    ChartData, ChartDataLabels, ChartDataTable, ChartGrouping, ChartType, DisplayBlanksAs,
    RadarStyle,
};

use super::{held, joined, runs};
use crate::chart::rig::{Rig, chart_data, runs as texts, series, settled, stroked};

const BLANK: f64 = f64::NAN;

/// A chart of one series, 20, a blank, 10, `#N/A` and 40, under `policy`.
fn chart<'a>(kind: ChartType, policy: Option<DisplayBlanksAs>) -> ChartData<'a> {
    let mut s = series(&[20.0, BLANK, 10.0, BLANK, 40.0], "C00000");
    s.blanks = vec![1, 3];
    s.not_available = vec![3];
    let mut c = chart_data(kind, vec![s]);
    c.categories = ["A", "B", "C", "D", "E"].map(str::to_owned).to_vec();
    c.display_blanks_as = policy;
    c
}

fn held_after(mut data: ChartData<'_>) -> (Vec<Option<f64>>, [bool; 2]) {
    settled(&mut data);
    let s = &data.series[0];
    (held(&s.values), [joined(&data, s, 1), joined(&data, s, 3)])
}

/// The five points with `blank` and `lacking` in the two places no value stands.
fn points(blank: Option<f64>, lacking: Option<f64>) -> Vec<Option<f64>> {
    vec![Some(20.0), blank, Some(10.0), lacking, Some(40.0)]
}

#[test]
fn a_line_leaves_a_blank_as_the_chart_states_and_runs_past_a_value_not_available() {
    let line = |policy| held_after(chart(ChartType::Line, policy));
    let zero = Some(0.0);
    assert_eq!(line(None), (points(zero, None), [false, true]));
    assert_eq!(
        line(Some(DisplayBlanksAs::Zero)),
        (points(zero, None), [false, true])
    );
    assert_eq!(
        line(Some(DisplayBlanksAs::Gap)),
        (points(None, None), [false, true])
    );
    assert_eq!(
        line(Some(DisplayBlanksAs::Span)),
        (points(None, None), [true, true])
    );
    let mut as_blank = chart(ChartType::Line, Some(DisplayBlanksAs::Gap));
    as_blank.not_available_as_blank = Some(true);
    assert_eq!(held_after(as_blank), (points(None, None), [false, false]));
    let mut as_blank = chart(ChartType::Line, None);
    as_blank.not_available_as_blank = Some(true);
    assert_eq!(held_after(as_blank).0, points(zero, zero));
}

#[test]
fn a_stacked_line_and_every_area_but_one_left_open_draw_zero() {
    let zeros = points(Some(0.0), Some(0.0));
    for policy in [DisplayBlanksAs::Gap, DisplayBlanksAs::Span] {
        for (kind, grouping) in [
            (ChartType::Line, ChartGrouping::Stacked),
            (ChartType::Line, ChartGrouping::PercentStacked),
            (ChartType::Area, ChartGrouping::Stacked),
        ] {
            let mut c = chart(kind, Some(policy));
            c.grouping = Some(grouping);
            assert_eq!(held_after(c).0, zeros, "{kind:?} {grouping:?} {policy:?}");
        }
        let mut deep = chart(ChartType::Area, Some(policy));
        deep.three_d = true;
        assert_eq!(held_after(deep).0, zeros, "a 3D area");
        assert_eq!(held_after(chart(ChartType::Surface, Some(policy))).0, zeros);
    }
    let area = |policy| held_after(chart(ChartType::Area, Some(policy))).0;
    assert_eq!(area(DisplayBlanksAs::Span), zeros);
    assert_eq!(area(DisplayBlanksAs::Zero), zeros);
    assert_eq!(area(DisplayBlanksAs::Gap), points(None, None));
}

#[test]
fn a_filled_radar_runs_to_its_centre_at_a_blank_unless_the_chart_spans_it() {
    let filled = |policy| {
        let mut c = chart(ChartType::Radar, policy);
        c.radar_style = Some(RadarStyle::Filled);
        held_after(c).0
    };
    let zeros = points(Some(0.0), Some(0.0));
    assert_eq!(filled(None), zeros);
    assert_eq!(filled(Some(DisplayBlanksAs::Gap)), zeros);
    assert_eq!(filled(Some(DisplayBlanksAs::Zero)), zeros);
    assert_eq!(filled(Some(DisplayBlanksAs::Span)), points(None, None));
}

#[test]
fn a_blank_place_across_is_zero_only_where_the_chart_states_it() {
    let across = |policy| {
        let mut c = chart(ChartType::Scatter, Some(policy));
        c.series[0].values = vec![1.0; 5];
        c.series[0].x_values = Some(vec![1.0, BLANK, 3.0, BLANK, 5.0]);
        settled(&mut c);
        held(c.series[0].x_values.as_deref().unwrap_or_default())
    };
    let xs = |blank| vec![Some(1.0), blank, Some(3.0), None, Some(5.0)];
    assert_eq!(across(DisplayBlanksAs::Zero), xs(Some(0.0)));
    assert_eq!(across(DisplayBlanksAs::Gap), xs(None));
}

#[test]
fn a_3d_line_ends_at_a_blank_and_a_line_with_a_data_table_does_not() {
    let mut deep = chart(ChartType::Line, Some(DisplayBlanksAs::Span));
    deep.three_d = true;
    assert_eq!(held_after(deep).1, [false, false]);
    let mut tabled = chart(ChartType::Line, Some(DisplayBlanksAs::Gap));
    tabled.data_table = Some(ChartDataTable::default());
    assert_eq!(held_after(tabled).1, [true, true]);
}

#[test]
fn the_runs_of_a_line_keep_the_index_of_each_point() {
    let at = |x: f64| Some((x, 0.0));
    let placed = [
        None,
        at(1.0),
        at(2.0),
        None,
        at(4.0),
        None,
        None,
        at(7.0),
        None,
    ];
    let indices = |past: &[usize]| -> Vec<Vec<usize>> {
        runs(&placed, |i| past.contains(&i))
            .iter()
            .map(|run| run.iter().map(|(i, _)| *i).collect())
            .collect()
    };
    assert_eq!(indices(&[]), [vec![1, 2], vec![4], vec![7]]);
    assert_eq!(indices(&[3, 5]), [vec![1, 2, 4], vec![7]]);
    assert_eq!(indices(&[0, 3, 5, 6, 8]), [vec![1, 2, 4, 7]]);
}

/// The drawn line has as many strokes in the series' colour as it has runs of two points or
/// more, and the value axis starts from zero where a blank is one.
#[test]
fn a_line_is_drawn_in_its_runs() {
    let strokes = |policy| {
        let mut c = chart(ChartType::Line, Some(policy));
        c.not_available_as_blank = Some(true);
        c.series[0].values[0] = 30.0;
        c.series[0].values[1] = 20.0;
        c.series[0].blanks = vec![3];
        c.series[0].marker = None;
        settled(&mut c);
        let items = Rig::default().draw(&c, 960.0, 540.0);
        stroked(&items, "C00000")
            .iter()
            .map(|d| d.bounds.width)
            .fold(0.0, f64::max)
    };
    let (open, spanned) = (
        strokes(DisplayBlanksAs::Gap),
        strokes(DisplayBlanksAs::Span),
    );
    assert!(
        (spanned / open - 2.0).abs() < 0.05,
        "two steps of four, then all four: {open} {spanned}"
    );
}

/// A cell holding `#N/A` has no bar, and its label is what the cell shows.
#[test]
fn a_bar_chart_labels_a_value_not_available() {
    let mut c = chart(ChartType::Bar, Some(DisplayBlanksAs::Gap));
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        ..ChartDataLabels::default()
    });
    settled(&mut c);
    let items = Rig::default().draw_text(&c, 960.0, 540.0);
    let labels: Vec<String> = texts(&items).iter().map(|r| r.text.clone()).collect();
    assert_eq!(
        labels.iter().filter(|t| *t == "#N/A").count(),
        1,
        "{labels:?}"
    );
}
