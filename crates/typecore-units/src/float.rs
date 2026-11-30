//! Float operations that give the same bits in every build profile and on
//! every target.

/// `x` raised to the integer power `n`, by squaring and multiplying in the
/// order compiler-rt's `__powidf2` takes at run time.
///
/// It replaces `f64::powi`, which an optimised build folds at compile time
/// when its operands are constants, with one rounding, while an unoptimised
/// build multiplies at run time and rounds after each product
/// (`0.67f64.powi(4)` differs in the last bit). A multiplication folds to the
/// same bits it computes, so this gives one answer everywhere.
#[must_use]
pub fn det_powi(x: f64, n: i32) -> f64 {
    let mut base = x;
    let mut e = n.unsigned_abs();
    let mut r = 1.0;
    loop {
        if e & 1 == 1 {
            r *= base;
        }
        e >>= 1;
        if e == 0 {
            break;
        }
        base *= base;
    }
    if n < 0 { 1.0 / r } else { r }
}

#[cfg(test)]
mod tests {
    use super::det_powi;
    use std::hint::black_box;

    #[test]
    fn a_constant_base_gives_the_bits_a_variable_base_does() {
        // 0.67^4 is where `powi` of a constant folds to ...1b10 in an
        // optimised build and runs to ...1b11 unoptimised.
        assert_eq!(
            det_powi(0.67, 4).to_bits(),
            det_powi(black_box(0.67), black_box(4)).to_bits()
        );
        assert_eq!(det_powi(0.67, 4).to_bits(), 0x3fc9_cb1e_8c5d_1b11);
    }

    #[test]
    fn powers_follow_square_and_multiply() {
        let x = black_box(1.1_f64);
        assert_eq!(det_powi(x, 0), 1.0);
        assert_eq!(det_powi(x, 1), x);
        assert_eq!(det_powi(x, 3).to_bits(), (x * (x * x)).to_bits());
        let x2 = x * x;
        assert_eq!(det_powi(x, 4).to_bits(), (x2 * x2).to_bits());
        assert_eq!(det_powi(x, -2).to_bits(), (1.0 / x2).to_bits());
        assert_eq!(det_powi(10.0, -3), 1.0 / 1000.0);
        assert_eq!(det_powi(10.0, 22), 1e22);
    }
}
