//! The inverse DCT of a block, libjpeg's accurate integer method (`jidctint.c`,
//! `jpeg_idct_islow`), for 8 and 12-bit samples, and its reduced-size forms
//! (`jidctred.c`: `jpeg_idct_4x4`, `jpeg_idct_2x2`, `jpeg_idct_1x1`), which
//! give a block's 4 by 4, 2 by 2 or 1 by 1 samples straight from its
//! coefficients.

const CONST_BITS: u32 = 13;
const FIX_0_298631336: i64 = 2446;
const FIX_0_390180644: i64 = 3196;
const FIX_0_541196100: i64 = 4433;
const FIX_0_765366865: i64 = 6270;
const FIX_0_899976223: i64 = 7373;
const FIX_1_175875602: i64 = 9633;
const FIX_1_501321110: i64 = 12299;
const FIX_1_847759065: i64 = 15137;
const FIX_1_961570560: i64 = 16069;
const FIX_2_053119869: i64 = 16819;
const FIX_2_562915447: i64 = 20995;
const FIX_3_072711026: i64 = 25172;
const FIX_0_211164243: i64 = 1730;
const FIX_0_509795579: i64 = 4176;
const FIX_0_601344887: i64 = 4926;
const FIX_0_720959822: i64 = 5906;
const FIX_0_850430095: i64 = 6967;
const FIX_1_061594337: i64 = 8697;
const FIX_1_272758580: i64 = 10426;
const FIX_1_451774981: i64 = 11893;
const FIX_2_172734803: i64 = 17799;
const FIX_3_624509785: i64 = 29692;

fn descale(x: i64, n: u32) -> i64 {
    (x + (1 << (n - 1))) >> n
}

/// The even and odd parts of one 1-D pass over `v` (eight values), unscaled: the eight
/// sums before the pass's descale, outputs 0 to 7.
fn pass(v: [i64; 8]) -> [i64; 8] {
    let (z2, z3) = (v[2], v[6]);
    let z1 = (z2 + z3) * FIX_0_541196100;
    let tmp2 = z1 + z3 * -FIX_1_847759065;
    let tmp3 = z1 + z2 * FIX_0_765366865;
    let tmp0 = (v[0] + v[4]) << CONST_BITS;
    let tmp1 = (v[0] - v[4]) << CONST_BITS;
    let (tmp10, tmp13) = (tmp0 + tmp3, tmp0 - tmp3);
    let (tmp11, tmp12) = (tmp1 + tmp2, tmp1 - tmp2);
    let (mut t0, mut t1, mut t2, mut t3) = (v[7], v[5], v[3], v[1]);
    let z1 = t0 + t3;
    let z2 = t1 + t2;
    let z3 = t0 + t2;
    let z4 = t1 + t3;
    let z5 = (z3 + z4) * FIX_1_175875602;
    t0 *= FIX_0_298631336;
    t1 *= FIX_2_053119869;
    t2 *= FIX_3_072711026;
    t3 *= FIX_1_501321110;
    let z1 = z1 * -FIX_0_899976223;
    let z2 = z2 * -FIX_2_562915447;
    let z3 = z3 * -FIX_1_961570560 + z5;
    let z4 = z4 * -FIX_0_390180644 + z5;
    t0 += z1 + z3;
    t1 += z2 + z4;
    t2 += z2 + z3;
    t3 += z1 + z4;
    [
        tmp10 + t3,
        tmp11 + t2,
        tmp12 + t1,
        tmp13 + t0,
        tmp13 - t0,
        tmp12 - t1,
        tmp11 - t2,
        tmp10 - t3,
    ]
}

/// The samples of `coef` (natural order) dequantized by `quant`, at `precision` bits (8 or
/// 12), into `out` rows of `stride` from `at`.
pub(super) fn idct(
    coef: &[i32; 64],
    quant: &[u16; 64],
    precision: u8,
    out: &mut [u16],
    at: usize,
    stride: usize,
) {
    let pass1: u32 = if precision == 8 { 2 } else { 1 };
    let max = (1i64 << precision) - 1;
    let center = 1i64 << (precision - 1);
    let mut ws = [0i64; 64];
    for col in 0..8 {
        let v: [i64; 8] = std::array::from_fn(|row| {
            i64::from(coef[row * 8 + col]) * i64::from(quant[row * 8 + col])
        });
        if v[1..].iter().all(|&x| x == 0) {
            let dc = v[0] << pass1;
            for row in 0..8 {
                ws[row * 8 + col] = dc;
            }
            continue;
        }
        let out = pass(v);
        for (row, value) in out.iter().enumerate() {
            ws[row * 8 + col] = descale(*value, CONST_BITS - pass1);
        }
    }
    for row in 0..8 {
        let w: [i64; 8] = std::array::from_fn(|i| ws[row * 8 + i]);
        let line = &mut out[at + row * stride..at + row * stride + 8];
        let sample = |x: i64| u16::try_from((x + center).clamp(0, max)).unwrap_or(0);
        if w[1..].iter().all(|&x| x == 0) {
            let dc = sample(descale(w[0], pass1 + 3));
            line.fill(dc);
            continue;
        }
        let o = pass(w);
        for (i, value) in o.iter().enumerate() {
            line[i] = sample(descale(*value, CONST_BITS + pass1 + 3));
        }
    }
}

/// The samples of `coef` at an eighth of the block's size to the power `shift` (0 to 3:
/// 8, 4, 2 or 1 samples a side), into `out` rows of `stride` from `at`.
pub(super) fn idct_scaled(
    coef: &[i32; 64],
    quant: &[u16; 64],
    precision: u8,
    shift: u32,
    out: &mut [u16],
    at: usize,
    stride: usize,
) {
    match shift {
        0 => idct(coef, quant, precision, out, at, stride),
        1 => idct_4x4(coef, quant, precision, out, at, stride),
        2 => idct_2x2(coef, quant, precision, out, at, stride),
        _ => {
            let dc = i64::from(coef[0]) * i64::from(quant[0]);
            out[at] = clamp_sample(descale(dc, 3), precision);
        }
    }
}

/// The sample every position of a block of zero coefficients transforms to: the centre of
/// `precision` bits.
pub(super) fn zero_block_sample(precision: u8) -> u16 {
    clamp_sample(0, precision)
}

/// `x` centred and clamped to the samples of `precision` bits.
fn clamp_sample(x: i64, precision: u8) -> u16 {
    let max = (1i64 << precision) - 1;
    let center = 1i64 << (precision - 1);
    u16::try_from((x + center).clamp(0, max)).unwrap_or(0)
}

/// One coefficient of `coef` dequantized.
fn dequantized(coef: &[i32; 64], quant: &[u16; 64], i: usize) -> i64 {
    i64::from(coef[i]) * i64::from(quant[i])
}

/// The odd part of `jpeg_idct_4x4` over the values at 7, 5, 3 and 1.
fn odd_4x4(z1: i64, z2: i64, z3: i64, z4: i64) -> (i64, i64) {
    let tmp0 =
        z1 * -FIX_0_211164243 + z2 * FIX_1_451774981 + z3 * -FIX_2_172734803 + z4 * FIX_1_061594337;
    let tmp2 =
        z1 * -FIX_0_509795579 + z2 * -FIX_0_601344887 + z3 * FIX_0_899976223 + z4 * FIX_2_562915447;
    (tmp0, tmp2)
}

/// `jpeg_idct_4x4`: column 4 is not read, and neither is row 4.
fn idct_4x4(
    coef: &[i32; 64],
    quant: &[u16; 64],
    precision: u8,
    out: &mut [u16],
    at: usize,
    stride: usize,
) {
    let pass1: u32 = if precision == 8 { 2 } else { 1 };
    let mut ws = [0i64; 32];
    for col in [0, 1, 2, 3, 5, 6, 7] {
        let d = |row: usize| dequantized(coef, quant, row * 8 + col);
        let tmp0 = d(0) << (CONST_BITS + 1);
        let tmp2 = d(2) * FIX_1_847759065 + d(6) * -FIX_0_765366865;
        let (tmp10, tmp12) = (tmp0 + tmp2, tmp0 - tmp2);
        let (o0, o2) = odd_4x4(d(7), d(5), d(3), d(1));
        let shift = CONST_BITS - pass1 + 1;
        ws[col] = descale(tmp10 + o2, shift);
        ws[8 + col] = descale(tmp12 + o0, shift);
        ws[16 + col] = descale(tmp12 - o0, shift);
        ws[24 + col] = descale(tmp10 - o2, shift);
    }
    for row in 0..4 {
        let w = |i: usize| ws[row * 8 + i];
        let tmp0 = w(0) << (CONST_BITS + 1);
        let tmp2 = w(2) * FIX_1_847759065 + w(6) * -FIX_0_765366865;
        let (tmp10, tmp12) = (tmp0 + tmp2, tmp0 - tmp2);
        let (o0, o2) = odd_4x4(w(7), w(5), w(3), w(1));
        let shift = CONST_BITS + pass1 + 3 + 1;
        let line = &mut out[at + row * stride..at + row * stride + 4];
        line[0] = clamp_sample(descale(tmp10 + o2, shift), precision);
        line[3] = clamp_sample(descale(tmp10 - o2, shift), precision);
        line[1] = clamp_sample(descale(tmp12 + o0, shift), precision);
        line[2] = clamp_sample(descale(tmp12 - o0, shift), precision);
    }
}

/// The odd part of `jpeg_idct_2x2` over the values at 7, 5, 3 and 1.
fn odd_2x2(z7: i64, z5: i64, z3: i64, z1: i64) -> i64 {
    z7 * -FIX_0_720959822 + z5 * FIX_0_850430095 + z3 * -FIX_1_272758580 + z1 * FIX_3_624509785
}

/// `jpeg_idct_2x2`: columns and rows 2, 4 and 6 are not read.
fn idct_2x2(
    coef: &[i32; 64],
    quant: &[u16; 64],
    precision: u8,
    out: &mut [u16],
    at: usize,
    stride: usize,
) {
    let pass1: u32 = if precision == 8 { 2 } else { 1 };
    let mut ws = [0i64; 16];
    for col in [0, 1, 3, 5, 7] {
        let d = |row: usize| dequantized(coef, quant, row * 8 + col);
        let tmp10 = d(0) << (CONST_BITS + 2);
        let tmp0 = odd_2x2(d(7), d(5), d(3), d(1));
        let shift = CONST_BITS - pass1 + 2;
        ws[col] = descale(tmp10 + tmp0, shift);
        ws[8 + col] = descale(tmp10 - tmp0, shift);
    }
    for row in 0..2 {
        let w = |i: usize| ws[row * 8 + i];
        let tmp10 = w(0) << (CONST_BITS + 2);
        let tmp0 = odd_2x2(w(7), w(5), w(3), w(1));
        let shift = CONST_BITS + pass1 + 3 + 2;
        out[at + row * stride] = clamp_sample(descale(tmp10 + tmp0, shift), precision);
        out[at + row * stride + 1] = clamp_sample(descale(tmp10 - tmp0, shift), precision);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dc_only_block_is_flat_at_its_level() {
        let mut coef = [0i32; 64];
        // A DC of 8 dequantized by 2 is 16, an eighth of which is 2 above the centre.
        coef[0] = 8;
        let mut quant = [1u16; 64];
        quant[0] = 2;
        let mut out = vec![0u16; 64];
        idct(&coef, &quant, 8, &mut out, 0, 8);
        assert!(out.iter().all(|&s| s == 130), "{out:?}");
        let mut out12 = vec![0u16; 64];
        idct(&coef, &quant, 12, &mut out12, 0, 8);
        assert!(out12.iter().all(|&s| s == 2050), "{out12:?}");
    }

    #[test]
    fn samples_are_kept_within_the_precision() {
        let mut coef = [0i32; 64];
        coef[0] = 2000;
        coef[1] = 500;
        let quant = [1u16; 64];
        let mut out = vec![0u16; 64];
        idct(&coef, &quant, 8, &mut out, 0, 8);
        assert!(out.iter().all(|&s| s <= 255));
        assert!(out.contains(&255));
    }
}
