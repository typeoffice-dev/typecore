//! SlideGlance 1's tests of drawing trendlines.

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::Item;
use typecore_model::chart::{
    ChartData, ChartTrendline, ChartTrendlineLabel, NumberFormat, TrendlineType,
};

use super::{MAX_TRENDLINES, trendline_extent, trendlines};
use crate::chart::rig::{Rig, body, near, paths, runs};

const FRAME: (f64, f64) = (400.0, 300.0);

fn linear<'a>() -> ChartTrendline<'a> {
    ChartTrendline {
        trendline_type: TrendlineType::Linear,
        ..ChartTrendline::default()
    }
}

/// A category series' points: category numbers from 1.
fn categories(values: &[f64]) -> Vec<(f64, f64)> {
    values
        .iter()
        .enumerate()
        .map(|(i, v)| ((i + 1) as f64, *v))
        .collect()
}

/// `tls` drawn over `points` in black, ten px a category, the value as y.
fn render(tls: &[ChartTrendline<'_>], points: &[(f64, f64)], color: &str) -> Vec<Item> {
    let color = ResolvedColor::opaque(Rgb::from_hex(color).expect("a colour"));
    Rig::default().with_fonts(&ChartData::default(), |chart| {
        trendlines(chart, tls, points, &color, FRAME, &mut |x, y| (x * 10.0, y))
            .expect("trendlines")
    })
}

fn texts(items: &[Item]) -> Vec<String> {
    runs(items).into_iter().map(|r| r.text).collect()
}

#[test]
fn no_trendline_draws_nothing() {
    assert!(render(&[], &categories(&[1.0, 2.0, 3.0]), "000000").is_empty());
}

/// An unstated extent spans exactly the data, categories 1 to 4, dashed 4 on 3 off.
#[test]
fn a_linear_trendline_is_one_dashed_line() {
    let lines = paths(&render(
        &[linear()],
        &categories(&[1.0, 2.0, 3.0, 4.0]),
        "000000",
    ));
    assert_eq!(lines.len(), 1);
    let l = &lines[0];
    assert!(
        near(l.points[0].0, 10.0, 1e-9) && near(l.points[1].0, 40.0, 1e-9),
        "{:?}",
        l.points
    );
    assert!(near(l.dash[0], 4.0, 1e-9) && near(l.dash[1], 3.0, 1e-9));
}

#[test]
fn forward_and_backward_extend_the_line() {
    let tls = [ChartTrendline {
        forward: Some(2.0),
        backward: Some(1.0),
        ..linear()
    }];
    let l = &paths(&render(&tls, &categories(&[1.0, 2.0, 3.0, 4.0]), "000000"))[0];
    assert!(
        near(l.points[0].0, 0.0, 1e-9) && near(l.points[1].0, 60.0, 1e-9),
        "{:?}",
        l.points
    );
}

/// Category 1 is x = 1, so the forced value sits one category before the first point,
/// where the backward extension reaches.
#[test]
fn an_intercept_forces_the_line_through_x_zero() {
    let tls = [ChartTrendline {
        intercept: Some(10.0),
        backward: Some(1.0),
        ..linear()
    }];
    let l = &paths(&render(&tls, &categories(&[1.0, 2.0, 3.0, 4.0]), "000000"))[0];
    assert!(
        near(l.points[0].0, 0.0, 1e-9) && near(l.points[0].1, 10.0, 1e-9),
        "{:?}",
        l.points
    );
}

/// y = 2·e^(0.5·x) over x = 1..6 is recovered exactly, which a fit over x = 0..5 would print
/// as a = 2·e^0.5; the exponent is raised.
#[test]
fn category_fits_count_categories_from_one() {
    let values: Vec<f64> = (1..=6)
        .map(|x| 2.0 * libm::exp(0.5 * f64::from(x)))
        .collect();
    let tls = [ChartTrendline {
        trendline_type: TrendlineType::Exp,
        display_equation: Some(true),
        ..ChartTrendline::default()
    }];
    let drawn = runs(&render(&tls, &categories(&values), "000000"));
    assert!(drawn.iter().any(|r| r.text == "y = 2e"), "{drawn:?}");
    let raised = drawn
        .iter()
        .find(|r| r.text == "0.5x")
        .expect("the exponent");
    assert!(near(raised.size, 7.33, 0.01));
}

/// Categories 1 to 4 span 30 px under the test mapping, so the curve carries one vertex per
/// 2 px: 16 vertices.
#[test]
fn a_curve_is_sampled_along_its_pixel_span() {
    let tls = [ChartTrendline {
        trendline_type: TrendlineType::Poly,
        order: Some(2),
        ..ChartTrendline::default()
    }];
    let curve = &paths(&render(&tls, &categories(&[1.0, 4.0, 9.0, 16.0]), "000000"))[0];
    assert_eq!(curve.points.len(), 16);
}

#[test]
fn the_equation_and_r_squared_are_drawn_when_asked() {
    let tls = [ChartTrendline {
        display_equation: Some(true),
        display_r_squared: Some(true),
        ..linear()
    }];
    let drawn = texts(&render(&tls, &categories(&[2.0, 3.0, 4.0, 5.0]), "000000"));
    assert!(drawn.iter().any(|t| t.contains("y = 1x + 1")), "{drawn:?}");
    assert!(drawn.iter().any(|t| t.contains("R² = 1")), "{drawn:?}");
}

#[test]
fn unstated_equation_flags_draw_no_text() {
    assert!(
        texts(&render(
            &[linear()],
            &categories(&[1.0, 2.0, 3.0, 4.0]),
            "000000"
        ))
        .is_empty()
    );
}

/// `chart-3d` `g0` slides 4 to 6: the label's number format writes every number of the
/// equation and the R squared: `y = 0.600x + 20.000` and `R² = 0.009` under `0.000`.
#[test]
fn the_label_number_format_writes_the_equation() {
    let format = |code: &str| ChartTrendline {
        display_equation: Some(true),
        display_r_squared: Some(true),
        label: Some(ChartTrendlineLabel {
            number_format: Some(NumberFormat {
                format_code: code.to_owned(),
                ..NumberFormat::default()
            }),
            ..ChartTrendlineLabel::default()
        }),
        ..linear()
    };
    let points = categories(&[18.0, 30.0, 12.0, 26.0]);
    let joined = |code: &str| texts(&render(&[format(code)], &points, "000000")).concat();
    let fixed = joined("0.000");
    assert!(fixed.contains("y = 0.600x + 20.000"), "{fixed}");
    assert!(fixed.contains("R² = 0.009"), "{fixed}");
    let general = joined("General");
    assert!(general.contains("y = 0.6x + 20"), "{general}");
    assert!(general.contains("R² = 0.0092"), "{general}");
}

#[test]
fn a_typed_label_replaces_the_equation() {
    let forecast =
        body(r#"<a:txBody><a:bodyPr/><a:p><a:r><a:t>Forecast</a:t></a:r></a:p></a:txBody>"#);
    let tls = [ChartTrendline {
        display_equation: Some(true),
        label: Some(ChartTrendlineLabel {
            text: Some(&forecast),
            ..ChartTrendlineLabel::default()
        }),
        ..linear()
    }];
    let drawn = texts(&render(&tls, &categories(&[1.0, 2.0, 3.0, 4.0]), "000000"));
    assert!(drawn.contains(&"Forecast".to_owned()) && !drawn.iter().any(|t| t.contains("y =")));
}

#[test]
fn a_moving_average_is_one_path_in_the_series_colour() {
    let tls = [ChartTrendline {
        trendline_type: TrendlineType::MovingAvg,
        period: Some(2),
        ..ChartTrendline::default()
    }];
    let drawn = paths(&render(&tls, &categories(&[1.0, 3.0, 5.0, 7.0]), "FF0000"));
    assert_eq!(drawn.len(), 1);
    assert!(
        drawn[0]
            .stroke
            .is_some_and(|(c, _)| c.rgb == Rgb::new(0xFF, 0, 0))
    );
}

/// A series states at most `MAX_TRENDLINES` trendlines that are drawn; the rest of a document's
/// thousand are not.
#[test]
fn a_series_draws_no_more_than_the_trendline_cap() {
    let drawn = paths(&render(
        &vec![linear(); 1_000],
        &categories(&[1.0, 2.0, 4.0]),
        "000000",
    ));
    assert_eq!(drawn.len(), MAX_TRENDLINES);
}

/// 10.523 ln(x) - 3.3246 over x = 1 to 8.
#[test]
fn the_extent_reaches_where_the_curve_does() {
    let values = [2.0, 3.0, 4.5, 6.0, 9.5, 13.0, 19.0, 28.0];
    let tls = [ChartTrendline {
        trendline_type: TrendlineType::Log,
        ..ChartTrendline::default()
    }];
    let (lo, hi) = trendline_extent(&tls, &categories(&values)).expect("an extent");
    assert!(near(lo, -3.3246, 1e-3), "{lo}");
    assert!(near(hi, 18.558, 1e-2), "{hi}");
    assert!(trendline_extent(&[], &categories(&values)).is_none());
}
