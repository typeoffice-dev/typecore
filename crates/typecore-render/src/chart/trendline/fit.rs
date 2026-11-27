//! The six trendline fits over a series' points, the curve's samples and its equation
//! (SlideGlance 1's `trendline.rs` fits).

use slideglance_units::float::det_powi;
use typecore_model::chart::{ChartTrendline, TrendlineType};

use crate::chart::common::values::value_text;

/// The distance in pixels between two samples of a curved fit along its X span.
const SAMPLE_PX: f64 = 2.0;

/// The most samples one curve is drawn with, whatever its span.
const MAX_SAMPLES: usize = 4096;

/// The fitted curve of one trendline.
pub(super) enum Model {
    /// `y = intercept + slope·x`.
    Linear { slope: f64, intercept: f64 },
    /// `y = a·e^(b·x)`.
    Exp { a: f64, b: f64 },
    /// `y = a·ln(x) + b`.
    Log { a: f64, b: f64 },
    /// `y = a·x^b`.
    Power { a: f64, b: f64 },
    /// Coefficients in ascending order of power.
    Poly(Vec<f64>),
}

impl Model {
    /// The curve's value at `x`.
    pub(super) fn predict(&self, x: f64) -> f64 {
        match self {
            Self::Linear { slope, intercept } => intercept + slope * x,
            Self::Exp { a, b } => a * libm::exp(b * x),
            Self::Log { a, b } => a * libm::log(x) + b,
            Self::Power { a, b } => a * libm::pow(x, *b),
            Self::Poly(coef) => evaluate_polynomial(coef, x),
        }
    }

    /// The equation `<c:dispEq>` draws, as runs of text each either on
    /// the line or raised as a superscript. Written as PowerPoint 16 for
    /// Mac wrote them on `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx`
    /// slides 11 to 18: `y = 1.4097e` with `0.3732x` raised,
    /// `y = 10.523ln(x) - 3.3246`, `y = 1.4425x` with `1.2494` raised,
    /// `y = 0.0808x³ - 0.4838x² + 2.1616x + 0.1429` with the powers raised,
    /// and `y = 2.5882x` for a line through the origin.
    pub(super) fn equation(&self, numbers: &Numbers<'_>) -> Vec<(String, bool)> {
        let line = |text: String| (text, false);
        let raised = |text: String| (text, true);
        match self {
            Self::Linear { slope, intercept } => {
                let mut text = format!("y = {}x", numbers.write(*slope));
                if eq_num(*intercept) != "0" {
                    text.push(' ');
                    text.push_str(&numbers.signed(*intercept));
                }
                vec![line(text)]
            }
            Self::Exp { a, b } => vec![
                line(format!("y = {}e", numbers.write(*a))),
                raised(format!("{}x", numbers.write(*b))),
            ],
            Self::Log { a, b } => {
                vec![line(format!(
                    "y = {}ln(x) {}",
                    numbers.write(*a),
                    numbers.signed(*b)
                ))]
            }
            Self::Power { a, b } => vec![
                line(format!("y = {}x", numbers.write(*a))),
                raised(numbers.write(*b)),
            ],
            Self::Poly(coef) => {
                let mut runs = vec![line("y = ".to_owned())];
                let mut first = true;
                for (power, c) in coef.iter().enumerate().rev() {
                    if power == 0 && eq_num(*c) == "0" && !first {
                        continue;
                    }
                    let number = if first {
                        numbers.write(*c)
                    } else {
                        format!(" {}", numbers.signed(*c))
                    };
                    first = false;
                    match power {
                        0 => runs.push(line(number)),
                        1 => runs.push(line(format!("{number}x"))),
                        _ => {
                            runs.push(line(format!("{number}x")));
                            runs.push(raised(power.to_string()));
                        }
                    }
                }
                runs
            }
        }
    }
}

/// A number in an equation, as PowerPoint writes a trendline label's
/// `General` numbers: five significant digits, at most four of them after
/// the point, trailing zeros gone (`10.523`, `1.505`, `0.0808`).
pub(super) fn eq_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let magnitude = if v == 0.0 {
        0
    } else {
        libm::log10(v.abs()).floor() as i32
    };
    let decimals = (4 - magnitude).clamp(0, 4) as usize;
    let text = format!("{v:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    };
    if text == "-0" { "0".to_owned() } else { text }
}

/// How a trendline label writes its numbers: as [`eq_num`] writes `General`, or through the
/// number format its `c:trendlineLbl/c:numFmt` states. PowerPoint 16.114 for Mac wrote
/// `y = 0.600x + 20.000` and `R² = 0.009` under `0.000`, `y = 60%x + 2000%` and `R² = 1%`
/// under `0%`, and `y = 0.6x + 20` and `R² = 0.0092` under `General`
/// (`testing/powerpoint-probes/chart-3d`, `g0` slides 4 to 6).
pub(super) struct Numbers<'f> {
    pub(super) code: Option<&'f str>,
}

impl Numbers<'_> {
    /// `v` written.
    pub(super) fn write(&self, v: f64) -> String {
        match self.code.filter(|c| !c.eq_ignore_ascii_case("General")) {
            Some(code) => value_text(v, Some(code)),
            None => eq_num(v),
        }
    }

    /// The same number written with its own sign, for a trailing term.
    fn signed(&self, v: f64) -> String {
        if v < 0.0 {
            format!("- {}", self.write(-v))
        } else {
            format!("+ {}", self.write(v))
        }
    }
}

/// Fit the curve `tl` names to `points`.
pub(super) fn build_model(tl: &ChartTrendline<'_>, points: &[(f64, f64)]) -> Option<Model> {
    match tl.trendline_type {
        TrendlineType::Linear => {
            let fit = match tl.intercept {
                Some(c) => linear_fit_through(points, c)?,
                None => linear_fit(points)?,
            };
            Some(Model::Linear {
                slope: fit.slope,
                intercept: fit.intercept,
            })
        }
        TrendlineType::Exp => {
            let fit = match tl.intercept.filter(|c| *c > 0.0) {
                Some(a) => exponential_fit_through(points, a)?,
                None => exponential_fit(points)?,
            };
            Some(Model::Exp { a: fit.a, b: fit.b })
        }
        TrendlineType::Log => {
            let fit = logarithmic_fit(points)?;
            Some(Model::Log { a: fit.a, b: fit.b })
        }
        TrendlineType::Power => {
            let fit = power_fit(points)?;
            Some(Model::Power { a: fit.a, b: fit.b })
        }
        TrendlineType::Poly => {
            // `<c:order>` is where the degree belongs; a document written
            // before the field existed carried it in `<c:period>`.
            let order = tl.order.or(tl.period).unwrap_or(2).clamp(2, 6) as usize;
            let coef = match tl.intercept {
                Some(c) => polynomial_fit_through(points, order, c)?,
                None => polynomial_fit(points, order)?,
            };
            Some(Model::Poly(coef))
        }
        TrendlineType::MovingAvg => None,
    }
}

/// How much of the data's variance the fitted curve explains.
pub(super) fn r_squared(model: &Model, points: &[(f64, f64)]) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let mean = points.iter().map(|(_, y)| *y).sum::<f64>() / points.len() as f64;
    let mut ss_res = 0.0;
    let mut ss_tot = 0.0;
    for (x, y) in points {
        let predicted = model.predict(*x);
        if !predicted.is_finite() {
            return 0.0;
        }
        ss_res += (y - predicted) * (y - predicted);
        ss_tot += (y - mean) * (y - mean);
    }
    if ss_tot == 0.0 {
        return 0.0;
    }
    (1.0 - ss_res / ss_tot).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy)]
struct LinearFit {
    slope: f64,
    intercept: f64,
}

/// The least-squares line through `points`.
// `sum_x` / `sum_y` / `sum_xy` / `sum_xx` are the textbook
// least-squares accumulators; renaming would obscure the formulas.
#[allow(clippy::similar_names)]
fn linear_fit(points: &[(f64, f64)]) -> Option<LinearFit> {
    let n = points.len();
    if n < 2 {
        return None;
    }
    let mut sum_x = 0.0;
    let mut sum_y = 0.0;
    let mut sum_xy = 0.0;
    let mut sum_xx = 0.0;
    for (xi, yi) in points {
        sum_x += xi;
        sum_y += yi;
        sum_xy += xi * yi;
        sum_xx += xi * xi;
    }
    let n_f = n as f64;
    let denom = n_f * sum_xx - sum_x * sum_x;
    if denom == 0.0 {
        return None;
    }
    let slope = (n_f * sum_xy - sum_x * sum_y) / denom;
    let intercept = (sum_y - slope * sum_x) / n_f;
    Some(LinearFit { slope, intercept })
}

/// The least-squares line forced through `(0, intercept)`.
#[allow(clippy::similar_names)]
fn linear_fit_through(points: &[(f64, f64)], intercept: f64) -> Option<LinearFit> {
    let mut sum_xy = 0.0;
    let mut sum_xx = 0.0;
    for (xi, yi) in points {
        sum_xy += xi * (yi - intercept);
        sum_xx += xi * xi;
    }
    if sum_xx == 0.0 {
        return None;
    }
    Some(LinearFit {
        slope: sum_xy / sum_xx,
        intercept,
    })
}

#[derive(Debug, Clone, Copy)]
struct ExpLogFit {
    a: f64,
    b: f64,
}

/// `points` with each coordinate passed through its transform, keeping
/// only the points both transforms leave finite.
fn transformed(
    points: &[(f64, f64)],
    fx: impl Fn(f64) -> f64,
    fy: impl Fn(f64) -> f64,
) -> Vec<(f64, f64)> {
    points
        .iter()
        .map(|(x, y)| (fx(*x), fy(*y)))
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect()
}

/// `y = a·e^(b·x)`: the line through `(x, ln y)` over the positive
/// values.
fn exponential_fit(points: &[(f64, f64)]) -> Option<ExpLogFit> {
    let positive: Vec<(f64, f64)> = points.iter().copied().filter(|(_, y)| *y > 0.0).collect();
    let fit = linear_fit(&transformed(&positive, |x| x, libm::log))?;
    Some(ExpLogFit {
        a: libm::exp(fit.intercept),
        b: fit.slope,
    })
}

/// The exponential forced through `(0, a)`.
fn exponential_fit_through(points: &[(f64, f64)], a: f64) -> Option<ExpLogFit> {
    let positive: Vec<(f64, f64)> = points.iter().copied().filter(|(_, y)| *y > 0.0).collect();
    let fit = linear_fit_through(&transformed(&positive, |x| x, libm::log), libm::log(a))?;
    Some(ExpLogFit { a, b: fit.slope })
}

/// `y = a·ln(x) + b`: the line through `(ln x, y)` over the positive X.
fn logarithmic_fit(points: &[(f64, f64)]) -> Option<ExpLogFit> {
    let fit = linear_fit(&transformed(points, libm::log, |y| y))?;
    Some(ExpLogFit {
        a: fit.slope,
        b: fit.intercept,
    })
}

/// `y = a·x^b`: the line through `(ln x, ln y)` over the positive points.
fn power_fit(points: &[(f64, f64)]) -> Option<ExpLogFit> {
    let fit = linear_fit(&transformed(points, libm::log, libm::log))?;
    Some(ExpLogFit {
        a: libm::exp(fit.intercept),
        b: fit.slope,
    })
}

/// The least-squares polynomial of `order` through `points`, its
/// coefficients in ascending order of power, by the normal equations.
// Indexed loops mirror the row/column iteration over the matrix `a`.
#[allow(clippy::needless_range_loop, clippy::cast_possible_wrap)]
fn polynomial_fit(points: &[(f64, f64)], order: usize) -> Option<Vec<f64>> {
    let n = points.len();
    if n == 0 {
        return None;
    }
    let k = (order + 1).clamp(2, n);
    let mut a = vec![vec![0.0_f64; k]; k];
    let mut b = vec![0.0_f64; k];
    for (xi, yi) in points {
        for row in 0..k {
            for col in 0..k {
                a[row][col] += det_powi(*xi, (row + col) as i32);
            }
            b[row] += det_powi(*xi, row as i32) * yi;
        }
    }
    solve(&mut a, &mut b, k)
}

/// The polynomial forced through `(0, intercept)`: the constant term is
/// fixed and the remaining powers are fitted to what is left.
#[allow(clippy::needless_range_loop, clippy::cast_possible_wrap)]
fn polynomial_fit_through(points: &[(f64, f64)], order: usize, intercept: f64) -> Option<Vec<f64>> {
    let n = points.len();
    if n == 0 {
        return None;
    }
    let k = order.clamp(1, n);
    let mut a = vec![vec![0.0_f64; k]; k];
    let mut b = vec![0.0_f64; k];
    for (xi, yi) in points {
        for row in 0..k {
            for col in 0..k {
                a[row][col] += det_powi(*xi, (row + col + 2) as i32);
            }
            b[row] += det_powi(*xi, (row + 1) as i32) * (yi - intercept);
        }
    }
    let rest = solve(&mut a, &mut b, k)?;
    let mut coef = Vec::with_capacity(k + 1);
    coef.push(intercept);
    coef.extend(rest);
    Some(coef)
}

/// Gaussian elimination with partial pivoting.
#[allow(clippy::needless_range_loop)]
fn solve(a: &mut [Vec<f64>], b: &mut [f64], k: usize) -> Option<Vec<f64>> {
    for i in 0..k {
        let mut pivot = i;
        for rr in (i + 1)..k {
            if a[rr][i].abs() > a[pivot][i].abs() {
                pivot = rr;
            }
        }
        if a[pivot][i].abs() < 1e-12 {
            return None;
        }
        if pivot != i {
            a.swap(i, pivot);
            b.swap(i, pivot);
        }
        for rr in (i + 1)..k {
            let factor = a[rr][i] / a[i][i];
            for cc in i..k {
                a[rr][cc] -= factor * a[i][cc];
            }
            b[rr] -= factor * b[i];
        }
    }
    let mut coef = vec![0.0_f64; k];
    for i in (0..k).rev() {
        let mut sum = b[i];
        for cc in (i + 1)..k {
            sum -= a[i][cc] * coef[cc];
        }
        coef[i] = sum / a[i][i];
    }
    Some(coef)
}

fn evaluate_polynomial(coef: &[f64], x: f64) -> f64 {
    let mut result = 0.0;
    let mut xp = 1.0;
    for c in coef {
        result += c * xp;
        xp *= x;
    }
    result
}

#[allow(clippy::similar_names)]
/// The trailing average of `period` points, placed at the window's last
/// point; the first `period - 1` points have none. The window's sum is
/// carried from one point to the next and summed afresh at every
/// `period`-th point, so the work is linear in the points whatever the
/// period, and the carried sum drifts over no more than one window.
pub(super) fn compute_moving_average(
    points: &[(f64, f64)],
    period: u32,
) -> Vec<Option<(f64, f64)>> {
    let safe_period = (period.max(2) as usize).min(points.len().max(1));
    let mut sum = 0.0;
    points
        .iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let start = (i + 1).checked_sub(safe_period);
            match start {
                Some(start) if i % safe_period == 0 => {
                    sum = points.get(start..=i)?.iter().map(|(_, y)| y).sum();
                }
                Some(start) => {
                    sum += y;
                    if let Some(gone) = start.checked_sub(1).and_then(|g| points.get(g)) {
                        sum -= gone.1;
                    }
                }
                None => sum += y,
            }
            start.map(|_| (*x, sum / safe_period as f64))
        })
        .collect()
}

/// Sample a fitted curve from `start` to `end`, a span `span_px` pixels
/// long, every [`SAMPLE_PX`] pixels.
pub(super) fn sample_curve(
    start: f64,
    end: f64,
    span_px: f64,
    f: impl Fn(f64) -> f64,
) -> Vec<(f64, f64)> {
    let steps = if span_px.is_finite() {
        ((span_px / SAMPLE_PX).ceil() as usize).clamp(1, MAX_SAMPLES)
    } else {
        1
    };
    (0..=steps)
        .filter_map(|s| {
            let x = start + (end - start) * s as f64 / steps as f64;
            let y = f(x);
            y.is_finite().then_some((x, y))
        })
        .collect()
}

#[cfg(test)]
mod tests;
