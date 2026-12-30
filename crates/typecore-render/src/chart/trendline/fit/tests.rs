//! SlideGlance 1's tests of the trendline fits.

use typecore_model::chart::{ChartTrendline, TrendlineType};

use super::{
    Model, Terms, build_model, compute_moving_average, constant, evaluate_polynomial, linear_fit,
    logarithmic_fit, polynomial_fit, power_fit,
};
use crate::chart::common::numbers::Numbers;

/// A category series' points: category numbers from 1.
fn categories(values: &[f64]) -> Vec<(f64, f64)> {
    values
        .iter()
        .enumerate()
        .map(|(i, v)| ((i + 1) as f64, *v))
        .collect()
}

#[test]
fn a_logarithmic_fit_reads_ln_x() {
    let points: Vec<(f64, f64)> = (1..=6)
        .map(|x| (f64::from(x), 3.0 * libm::log(f64::from(x)) + 1.0))
        .collect();
    let fit = logarithmic_fit(&points).expect("a fit");
    assert!((fit.a - 3.0).abs() < 1e-9 && (fit.b - 1.0).abs() < 1e-9);
}

/// y = x² over uneven X: a fit over the point index would not recover it.
#[test]
fn scatter_points_fit_their_own_x() {
    let points: Vec<(f64, f64)> = [1.0, 1.5, 3.0, 4.0, 7.0, 9.5]
        .iter()
        .map(|x| (*x, x * x))
        .collect();
    let coef = polynomial_fit(&points, 2).expect("a fit");
    assert!((coef[2] - 1.0).abs() < 1e-6, "{coef:?}");
    assert!(coef[1].abs() < 1e-6 && coef[0].abs() < 1e-6, "{coef:?}");
}

#[test]
fn the_polynomial_order_picks_the_degree() {
    let points: Vec<(f64, f64)> = (0..8)
        .map(|i| (f64::from(i), f64::from(i * i * i)))
        .collect();
    let model = build_model(
        &ChartTrendline {
            trendline_type: TrendlineType::Poly,
            order: Some(3),
            ..ChartTrendline::default()
        },
        &points,
    );
    let Some(Model::Poly(coef)) = model else {
        panic!("expected a polynomial model");
    };
    assert_eq!(coef.len(), 4);
    assert!((coef[3] - 1.0).abs() < 1e-6, "{coef:?}");
}

#[test]
fn a_polynomial_intercept_pins_the_constant_term() {
    let Some(Model::Poly(coef)) = build_model(
        &ChartTrendline {
            trendline_type: TrendlineType::Poly,
            order: Some(2),
            intercept: Some(4.0),
            ..ChartTrendline::default()
        },
        &categories(&[4.0, 6.0, 12.0, 22.0]),
    ) else {
        panic!("expected a polynomial model");
    };
    assert!((coef[0] - 4.0).abs() < 1e-12);
}

/// (1 + 3 + 5) / 3 = 3 at category 3; (3 + 5 + 7) / 3 = 5 at 4.
#[test]
fn a_moving_average_skips_the_first_period_minus_one_points() {
    let ma = compute_moving_average(&categories(&[1.0, 3.0, 5.0, 7.0]), 3);
    assert_eq!(ma, vec![None, None, Some((3.0, 3.0)), Some((4.0, 5.0))]);
}

/// The carried window sum agrees with summing each window afresh, for periods that do and
/// do not divide the point count, over seven windows of uneven values.
#[test]
fn a_carried_moving_average_agrees_with_each_window_summed() {
    let values: Vec<f64> = (0..23).map(|i| f64::from((i * 37) % 11) - 4.5).collect();
    let points = categories(&values);
    for period in [2_u32, 3, 4, 7, 23] {
        let p = period as usize;
        let ma = compute_moving_average(&points, period);
        for (i, got) in ma.iter().enumerate() {
            let want = (i + 1 >= p).then(|| {
                let sum: f64 = values[i + 1 - p..=i].iter().sum();
                (points[i].0, sum / p as f64)
            });
            match (got, want) {
                (Some(g), Some(w)) => {
                    assert_eq!(g.0, w.0);
                    assert!((g.1 - w.1).abs() < 1e-12, "{period} {i}: {g:?} {w:?}");
                }
                (None, None) => {}
                _ => panic!("{period} {i}: {got:?} {want:?}"),
            }
        }
    }
}

#[test]
fn a_power_fit_handles_pure_power_data() {
    let points: Vec<(f64, f64)> = (1..=6)
        .map(|x| (f64::from(x), 3.0 * f64::from(x * x)))
        .collect();
    let fit = power_fit(&points).expect("a fit");
    assert!((fit.a - 3.0).abs() < 1e-6 && (fit.b - 2.0).abs() < 1e-6);
}

#[test]
fn a_polynomial_fit_caps_at_the_data_size() {
    assert!(
        !polynomial_fit(&categories(&[1.0, 4.0, 9.0]), 6)
            .expect("a fit")
            .is_empty()
    );
}

/// The equation of `model` whose numbers are written by `code`, its raised runs after a `^`.
fn equation(model: &Model, code: Option<&str>) -> String {
    let terms = Terms {
        numbers: &Numbers::default(),
        code,
    };
    let runs = model.equation(&terms).into_iter();
    runs.map(|(text, raised)| if raised { format!("^{text}") } else { text })
        .collect()
}

#[test]
fn the_numbers_of_an_equation_have_six_characters_beside_their_sign() {
    let terms = Terms {
        numbers: &Numbers::default(),
        code: None,
    };
    for (number, text) in [
        (10.523_409, "10.523"),
        (1.409_705, "1.4097"),
        (0.080_83, "0.0808"),
        (1.505_02, "1.505"),
        (-3.324_57, "-3.3246"),
        (12_345.67, "12346"),
        (f64::NAN, "0"),
    ] {
        assert_eq!(terms.first(number), text);
    }
}

#[test]
fn a_polynomial_equation_signs_and_raises_its_terms() {
    let model = Model::Poly(vec![0.1429, 2.1616, -0.4838, 0.0808]);
    assert_eq!(
        equation(&model, None),
        "y = 0.0808x^3 - 0.4838x^2 + 2.1616x + 0.1429"
    );
}

/// The equations PowerPoint 16.114 drew under the codes of `testing/powerpoint-probes/number-formats`, `places`.
#[test]
fn an_equation_writes_the_magnitudes_of_its_terms_by_the_format() {
    let line = |slope, intercept| Model::Linear { slope, intercept };
    for (code, text) in [
        (None, "y = -2.5x + 1234.6"),
        (Some("General"), "y = -2.5x + 1234.6"),
        (Some("0.00"), "y = -2.50x + 1234.57"),
        (Some("+0.0;-0.0"), "y = -+2.5x + +1234.6"),
        (Some("[Red]0.0"), "y = -2.5x + 1234.6"),
        (Some(";;;"), "y = -x + "),
        (Some(""), "y = -x + "),
        (Some("0 units"), "y = -2.5x + 1234.6"),
        (Some("abc"), "y = -a43cx + a46c"),
    ] {
        assert_eq!(equation(&line(-2.5, 1234.567), code), text, "{code:?}");
    }
    let steep = line(0.000_015, -0.000_002_5);
    assert_eq!(equation(&steep, None), "y = 2E-05x - 3E-06");
    assert_eq!(equation(&steep, Some("0.00")), "y = 0.00x - 0.00");
    assert_eq!(equation(&line(2.0, 0.0), Some("0.0")), "y = 2.0x");
}

/// What is lost in fitting a curve through the origin does not show as a constant term.
#[test]
fn a_constant_term_lost_in_the_fit_is_left_out() {
    let points: Vec<(f64, f64)> = (1..=7)
        .map(|x| (f64::from(x), 0.1 * f64::from(x)))
        .collect();
    let fit = linear_fit(&points).expect("a fit");
    assert_eq!(constant(fit.intercept, &points), 0.0);
    assert_eq!(constant(1e-9, &points), 1e-9);
}

/// y = 1 + 2·2 + 3·4 = 17.
#[test]
fn a_polynomial_is_evaluated_horner_style() {
    assert!((evaluate_polynomial(&[1.0, 2.0, 3.0], 2.0) - 17.0).abs() < 1e-9);
}
