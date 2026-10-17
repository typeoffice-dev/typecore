//! Lossless samples rebuilt from their differences (T.81, H.1.2.1; libjpeg's
//! `jdlossls.c`): the first row of a scan or restart interval predicted from the left, its
//! first sample from half the range, every later row's first sample from above, and the
//! rest by the scan's predictor; each sample modulo 2^16, then shifted back by the point
//! transform.

/// One component's differences, `width` true samples a row of `stride`.
pub(super) struct Differences<'d> {
    pub(super) diffs: &'d [i32],
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) stride: usize,
}

/// The samples of `d` at `precision` bits under predictor `predictor` (1 to 7) and point
/// transform `pt`, a row in `restart_every` (0 for none) starting again as a first row.
pub(super) fn rebuild(
    d: &Differences<'_>,
    precision: u8,
    predictor: usize,
    pt: u8,
    restart_every: usize,
) -> Vec<u16> {
    let mut rows: Vec<i32> = vec![0; d.width * d.height];
    let initial = 1i32 << (precision - pt - 1);
    for y in 0..d.height {
        let first = y == 0 || (restart_every > 0 && y % restart_every == 0);
        for x in 0..d.width {
            let diff = d.diffs[y * d.stride + x];
            let left = || rows[y * d.width + x - 1];
            let above = || rows[(y - 1) * d.width + x];
            let prediction = if first {
                if x == 0 { initial } else { left() }
            } else if x == 0 {
                above()
            } else {
                let (ra, rb, rc) = (left(), above(), rows[(y - 1) * d.width + x - 1]);
                match predictor {
                    1 => ra,
                    2 => rb,
                    3 => rc,
                    4 => ra + rb - rc,
                    5 => ra + ((rb - rc) >> 1),
                    6 => rb + ((ra - rc) >> 1),
                    _ => (ra + rb) >> 1,
                }
            };
            rows[y * d.width + x] = (diff + prediction) & 0xFFFF;
        }
    }
    let max = (1i64 << precision) - 1;
    rows.into_iter()
        .map(|v| u16::try_from((i64::from(v) << pt).min(max)).unwrap_or(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_sample_is_predicted_from_half_the_range() {
        let diffs = [5, 1, 2, -3];
        let d = Differences {
            diffs: &diffs,
            width: 2,
            height: 2,
            stride: 2,
        };
        // 128 + 5, then from the left; the second row's first from above, then predictor 1.
        assert_eq!(rebuild(&d, 8, 1, 0, 0), [133, 134, 135, 132]);
        // A restart every row makes each row a first row again.
        assert_eq!(rebuild(&d, 8, 1, 0, 1), [133, 134, 130, 127]);
    }
}
