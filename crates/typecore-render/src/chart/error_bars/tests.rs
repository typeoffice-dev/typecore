//! Tests of the amounts of error bars and of their ends.

use typecore_model::chart::{
    ChartData, ChartErrorBars, ChartSeries, ErrorBarDirection, ErrorBarType, ErrorValueType,
};

use super::{Amounts, Bars, ErrorAxis, Spread, error_bars, reach};
use crate::chart::rig::{Rig, near, segments};

/// The error bars `bars` gives the point `index` of a series of `values`, each standing at its own.
fn at(bars: &ChartErrorBars<'_>, values: &[f64], index: usize) -> Bars {
    let axis = ErrorAxis::of(false, values, &|value| value);
    Amounts::of(bars, &axis).at(index, values[index])
}

fn stated(kind: ErrorValueType, value: Option<f64>) -> ChartErrorBars<'static> {
    ChartErrorBars {
        value_type: Some(kind),
        value,
        ..ChartErrorBars::default()
    }
}

/// The error bars that reach `minus` and `plus` from `round`.
const fn bars(round: f64, minus: f64, plus: f64) -> Bars {
    Bars { round, minus, plus }
}

#[test]
fn error_amounts_read_their_value_type() {
    let fixed = stated(ErrorValueType::FixedValue, Some(2.0));
    assert_eq!(at(&fixed, &[10.0, 20.0], 0), bars(10.0, 2.0, 2.0));
    // A percentage takes the sign of its value.
    let quarter = stated(ErrorValueType::Percentage, Some(25.0));
    assert_eq!(at(&quarter, &[-12.0], 0), bars(-12.0, -3.0, -3.0));
    let custom = ChartErrorBars {
        plus: vec![1.0, 2.0, 5.0],
        minus: vec![3.0, 4.0],
        ..stated(ErrorValueType::Custom, Some(7.0))
    };
    assert_eq!(at(&custom, &[10.0, 20.0], 0), bars(10.0, 3.0, 1.0));
    // No amount is stated for it on one side.
    assert_eq!(at(&custom, &[10.0, 20.0, 30.0], 2), bars(30.0, 0.0, 5.0));
    // One amount alone is every point's.
    let one = ChartErrorBars {
        plus: vec![1.0],
        ..custom
    };
    assert_eq!(at(&one, &[10.0, 20.0], 1), bars(20.0, 4.0, 1.0));
    let plus_only = ChartErrorBars {
        bar_type: Some(ErrorBarType::Plus),
        ..fixed
    };
    assert_eq!(at(&plus_only, &[10.0], 0), bars(10.0, 0.0, 2.0));
}

#[test]
fn unstated_amounts_are_one_deviation_a_tenth_of_a_percent_and_none() {
    let values = [10.0, 30.0];
    let amount = |kind| at(&stated(kind, None), &values, 1);
    let deviation = 200f64.sqrt();
    let spread = amount(ErrorValueType::StandardDeviation);
    assert_eq!(spread, bars(20.0, deviation, deviation));
    let share = amount(ErrorValueType::Percentage);
    assert!(near(share.plus, 0.03, 1e-9) && near(share.minus, 0.03, 1e-9));
    let fixed = amount(ErrorValueType::FixedValue);
    assert_eq!(fixed, bars(30.0, 0.0, 0.0));
}

#[test]
fn a_deviation_is_a_samples_and_stands_round_the_mean() {
    let values = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
    let deviation = (32f64 / 7.0).sqrt();
    let spread = Spread::of(&values);
    assert!(near(spread.deviation, deviation, 1e-9));
    assert!(near(spread.error, deviation / 8f64.sqrt(), 1e-9));
    let twice = stated(ErrorValueType::StandardDeviation, Some(2.0));
    for index in [0, 7] {
        let own = at(&twice, &values, index);
        assert_eq!(own.round, 5.0);
        assert!(near(own.plus, 2.0 * deviation, 1e-9) && own.plus == own.minus);
    }
    let error = at(&stated(ErrorValueType::StandardError, None), &values, 7);
    assert_eq!(error.round, 9.0);
    assert!(near(error.plus, spread.error, 1e-9));
    // One number and none have no spread, and a blank is not one of them.
    assert_eq!(Spread::of(&[3.0]).deviation, 0.0);
    assert_eq!(Spread::of(&[]), Spread::default());
    let blank = [2.0, f64::NAN, 4.0];
    assert_eq!(at(&twice, &blank, 0).round, 3.0);
}

#[test]
fn amounts_of_a_share_are_in_the_numbers_of_the_series() {
    let values = [30.0];
    let axis = ErrorAxis {
        at: &|_, value| value / 40.0,
        unit: &|_| 1.0 / 40.0,
        ..ErrorAxis::of(false, &values, &|value| value)
    };
    let amount = |kind, value| Amounts::of(&stated(kind, Some(value)), &axis).at(0, 30.0);
    let fixed = amount(ErrorValueType::FixedValue, 10.0);
    assert_eq!(fixed, bars(0.75, 0.25, 0.25));
    let share = amount(ErrorValueType::Percentage, 20.0);
    assert!(near(share.plus, 0.15, 1e-9));
}

#[test]
fn an_error_bar_draws_its_ends_unless_suppressed() {
    let lines = |bars: ChartErrorBars<'static>| {
        let series = ChartSeries {
            values: vec![10.0],
            error_bars: vec![bars],
            ..ChartSeries::default()
        };
        let up = ErrorAxis::of(false, &series.values, &|value| 100.0 - value);
        let across = ErrorAxis::beside(true, &[1.0], &|number| 10.0 * number);
        Rig::default().with(&ChartData::default(), |chart| {
            let places = [Some((10.0, 90.0))];
            let plot = (0.0, 0.0, 100.0, 100.0);
            let drawn = error_bars(chart, (0, &series), &places, [&up, &across], plot);
            segments(&drawn.expect("bars"))
        })
    };
    let bars = ChartErrorBars {
        value: Some(5.0),
        ..ChartErrorBars::default()
    };
    let ended = lines(bars.clone());
    assert_eq!(ended.len(), 4);
    // The one towards the lesser number is drawn first, the ends of both after them.
    assert_eq!((ended[0].1, ended[0].3), (90.0, 95.0));
    assert_eq!((ended[1].1, ended[1].3), (90.0, 85.0));
    assert_eq!((ended[2].0, ended[2].1, ended[2].2), (7.0, 95.0, 13.0));
    assert_eq!((ended[3].0, ended[3].1, ended[3].2), (7.0, 85.0, 13.0));
    let bare = lines(ChartErrorBars {
        no_end_cap: Some(true),
        ..bars
    });
    assert_eq!(bare.len(), 2);
}

#[test]
fn bars_run_the_way_they_state_on_the_page() {
    let series = |direction| ChartSeries {
        error_bars: vec![ChartErrorBars {
            direction,
            ..stated(ErrorValueType::FixedValue, Some(0.75))
        }],
        ..ChartSeries::default()
    };
    let (values, numbers) = ([10.0, 20.0, f64::NAN], [1.0, 2.0, f64::NAN]);
    let of = |direction, across| {
        let own = series(direction);
        let (value, along) = (
            ErrorAxis::of(across, &values, &|value| value),
            ErrorAxis::beside(!across, &numbers, &|number| number),
        );
        (reach(&own, &value), reach(&own, &along))
    };
    let (up, along) = (Some((9.25, 20.75)), Some((0.25, 2.75)));
    let (x, y) = (Some(ErrorBarDirection::X), Some(ErrorBarDirection::Y));
    // The values of a column chart run up the page and those of a bar chart across it.
    assert_eq!(
        [of(None, false), of(y, false), of(x, false)],
        [(up, None), (up, None), (None, along)]
    );
    assert_eq!(
        [of(None, true), of(x, true), of(y, true)],
        [(up, None), (up, None), (None, along)]
    );
}
