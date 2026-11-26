//! The statistics a layout computes from its points: histogram bins and quartiles.

use super::data::{BinRule, Binning, DoubleOrAuto, IntervalClosedSide, QuartileMethod};
use slideglance_units::float::det_powi;

/// The most histogram bins: a bin narrower than a pixel on any slide is not told apart,
/// and a deck stating a tiny `binSize` over a wide range would otherwise ask for millions.
pub const MAX_BINS: usize = 1000;

/// One histogram bin: the values it holds and how many there are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bin {
    pub range: BinRange,
    pub count: f64,
}

/// The values a bin holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinRange {
    /// The underflow bin: the values below `bound`, or at or below it where `inclusive`.
    Below { bound: f64, inclusive: bool },
    /// The values from `from` to `to`, each end included where it is closed.
    Between {
        from: f64,
        to: f64,
        from_closed: bool,
        to_closed: bool,
    },
    /// The overflow bin: the values above `bound`, or at or above it where `inclusive`.
    Above { bound: f64, inclusive: bool },
}

/// The bins `binning` sorts `values` into.
///
/// An automatic bin width is Scott's normal reference rule over the sample standard
/// deviation, `3.5 σ / n^(1/3)`, rounded up to two significant figures: twenty-two values
/// from 6 to 61 (σ 14.13, width 17.65) were binned 18 wide from 6, `[6, 24]`, `(24, 42]`,
/// `(42, 60]`, `(60, 78]` (measured by SlideGlance 1 in PowerPoint 16.113 on
/// `sales-dashboard.pptx` slide 1). The first bin is closed at both ends, and every other
/// bin at the side `intervalClosed` names (right where unstated). At most [`MAX_BINS`]
/// bins between the underflow and overflow bins are made; every bin is counted with two
/// binary searches over the sorted values.
#[must_use]
pub fn bins(values: &[f64], binning: &Binning) -> Vec<Bin> {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(f64::total_cmp);
    let (Some(&min), Some(&max)) = (sorted.first(), sorted.last()) else {
        return Vec::new();
    };
    // PowerPoint 16.114 drew a histogram stating no `intervalClosed` alike with one stating
    // `r` (`testing/powerpoint-probes/chartex-drawing`, `dims`).
    let closed_left = match binning.interval_closed {
        Some(IntervalClosedSide::L) => true,
        Some(IntervalClosedSide::R | IntervalClosedSide::Unknown(_)) | None => false,
    };
    let underflow = binning
        .underflow
        .and_then(DoubleOrAuto::value)
        .filter(|v| *v > min);
    let overflow = binning
        .overflow
        .and_then(DoubleOrAuto::value)
        .filter(|v| *v < max);
    let lo = underflow.unwrap_or(min);
    let hi = overflow.unwrap_or(max);
    let width = match binning.bins {
        Some(BinRule::Size(size)) if size > 0.0 && size.is_finite() => size,
        Some(BinRule::Count(count)) if count > 0 => {
            let span = hi - lo;
            if span > 0.0 {
                span / f64::from(count)
            } else {
                1.0
            }
        }
        _ => scott_width(&sorted),
    };
    let span = (hi - lo).max(0.0);
    let count = ((span / width) - 1e-9).ceil().clamp(1.0, MAX_BINS as f64) as usize;
    // How many sorted values lie below `x`, or at or below it: a bin's count is a
    // difference of two of these.
    let below = |x: f64| sorted.partition_point(|&v| v < x);
    let at_or_below = |x: f64| sorted.partition_point(|&v| v <= x);
    let split = |x: f64| {
        if closed_left {
            below(x)
        } else {
            at_or_below(x)
        }
    };
    // The values the underflow and overflow bins take, which no other bin counts.
    let first_kept = underflow.map_or(0, split);
    let end_kept = overflow.map_or(sorted.len(), split);
    let mut out = Vec::new();
    if let Some(bound) = underflow {
        out.push(Bin {
            range: BinRange::Below {
                bound,
                inclusive: !closed_left,
            },
            count: first_kept as f64,
        });
    }
    for i in 0..count {
        let from = lo + width * i as f64;
        let to = from + width;
        let first = i == 0 && underflow.is_none();
        let last = i + 1 == count;
        // Left-closed bins hold `[from, to)` and the last one `[from, to]`; right-closed
        // bins hold `(from, to]` and the first one `[from, to]`.
        let (from_closed, to_closed) = if closed_left {
            (true, last)
        } else {
            (first, true)
        };
        let start = if from_closed {
            below(from)
        } else {
            at_or_below(from)
        };
        let end = if to_closed {
            at_or_below(to)
        } else {
            below(to)
        };
        let n = end.min(end_kept).saturating_sub(start.max(first_kept));
        out.push(Bin {
            range: BinRange::Between {
                from,
                to,
                from_closed,
                to_closed,
            },
            count: n as f64,
        });
    }
    if let Some(bound) = overflow {
        out.push(Bin {
            range: BinRange::Above {
                bound,
                inclusive: closed_left,
            },
            count: sorted.len().saturating_sub(end_kept) as f64,
        });
    }
    out
}

/// Scott's rule over the sample standard deviation, rounded up to two significant
/// figures.
fn scott_width(sorted: &[f64]) -> f64 {
    let n = sorted.len() as f64;
    if sorted.len() < 2 {
        return 1.0;
    }
    let mean = sorted.iter().sum::<f64>() / n;
    let variance = sorted.iter().map(|v| det_powi(v - mean, 2)).sum::<f64>() / (n - 1.0);
    let raw = 3.5 * variance.sqrt() / libm::cbrt(n);
    if !(raw.is_finite() && raw > 0.0) {
        return 1.0;
    }
    let magnitude = libm::pow(10f64, libm::log10(raw).floor() - 1.0);
    (raw / magnitude - 1e-9).ceil() * magnitude
}

/// The `p` quantile of `sorted` values by `method`: Excel's `QUARTILE.EXC` (position
/// `(n + 1) p`) or `QUARTILE.INC` (position `(n - 1) p + 1`), clamped to the values.
/// Nine deals 8 .. 41 drew their box from 11.5 to 21.5 under `exclusive` (measured by
/// SlideGlance 1 on `sales-dashboard.pptx` slide 1). `None` for no values.
#[must_use]
pub fn quartile(sorted: &[f64], p: f64, method: &QuartileMethod) -> Option<f64> {
    let n = sorted.len();
    if n == 0 {
        return None;
    }
    let position = match method {
        QuartileMethod::Inclusive => (n as f64 - 1.0) * p + 1.0,
        QuartileMethod::Exclusive | QuartileMethod::Unknown(_) => (n as f64 + 1.0) * p,
    };
    let clamped = position.clamp(1.0, n as f64);
    let below = clamped.floor();
    let fraction = clamped - below;
    let index = (below as usize).checked_sub(1)?;
    let a = *sorted.get(index)?;
    let b = sorted.get(index + 1).copied().unwrap_or(a);
    Some(a + (b - a) * fraction)
}
