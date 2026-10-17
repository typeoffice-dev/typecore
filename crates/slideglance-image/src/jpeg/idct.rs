//! The inverse DCT of a block, libjpeg's accurate integer method (`jidctint.c`,
//! `jpeg_idct_islow`), for 8 and 12-bit samples.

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
