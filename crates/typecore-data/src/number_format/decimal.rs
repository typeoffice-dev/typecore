//! The digits a number is written by.

/// How many significant digits a spreadsheet keeps of a number.
const SIGNIFICANT: usize = 15;

/// A number of at least zero by its significant digits.
///
/// A number is taken by its first fifteen digits, and rounded on those half away from zero: 1.005, which lies under
/// its decimal form, to 1.01, and 123456789012345678 to 123456789012346000. PowerPoint 16.114 for Mac wrote both so
/// (`testing/powerpoint-probes/number-formats` of the `TypeSlides` builder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Decimal {
    /// The digits from the first to the last that is not zero, none of zero.
    digits: Vec<u8>,
    /// The power of ten the first of them stands at.
    top: i32,
}

impl Decimal {
    pub(super) fn of(value: f64) -> Self {
        // A number too small to be held with all its digits counts as zero.
        let held = if value.is_normal() { value.abs() } else { 0.0 };
        let written = format!("{held:.*e}", SIGNIFICANT - 1);
        let (digits, power) = written.split_once('e').unwrap_or((&written, "0"));
        let digits = digits.bytes().filter(u8::is_ascii_digit);
        let mut out = Self {
            digits: digits.map(|digit| digit - b'0').collect(),
            top: power.parse().unwrap_or(0),
        };
        out.trim();
        out
    }

    fn trim(&mut self) {
        while self.digits.last() == Some(&0) {
            self.digits.pop();
        }
    }

    pub(super) fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    /// How many digits it has from the first to the last that is not zero.
    pub(super) fn significant(&self) -> usize {
        self.digits.len()
    }

    /// The power of ten of its first digit; that of zero is zero.
    pub(super) fn power(&self) -> i32 {
        if self.is_zero() { 0 } else { self.top }
    }

    /// The number times ten to the power `by`.
    pub(super) fn moved(mut self, by: i32) -> Self {
        self.top += by;
        self
    }

    /// Its digit at the power of ten `power`.
    pub(super) fn digit(&self, power: i32) -> u8 {
        let place = usize::try_from(self.top - power).ok();
        place
            .and_then(|place| self.digits.get(place))
            .copied()
            .unwrap_or(0)
    }

    /// How many digits it has before the point.
    pub(super) fn whole_digits(&self) -> usize {
        if self.is_zero() {
            return 0;
        }
        usize::try_from(self.top + 1).unwrap_or(0)
    }

    /// How many digits it has after the point, up to the last that is not zero.
    pub(super) fn decimals(&self) -> usize {
        let after = self.digits.len() as i64 - i64::from(self.top) - 1;
        if self.is_zero() {
            return 0;
        }
        usize::try_from(after).unwrap_or(0)
    }

    /// Rounded half away from zero to so many decimals.
    pub(super) fn rounded(mut self, decimals: usize) -> Self {
        let kept = i64::from(self.top) + 1 + decimals as i64;
        let Ok(kept) = usize::try_from(kept) else {
            self.digits.clear();
            return self;
        };
        if kept >= self.digits.len() {
            return self;
        }
        let up = self.digits[kept] >= 5;
        self.digits.truncate(kept);
        if up {
            // The nines at the end become zeros and the digit before them grows.
            while self.digits.last() == Some(&9) {
                self.digits.pop();
            }
            match self.digits.last_mut() {
                Some(last) => *last += 1,
                None => {
                    self.digits.push(1);
                    self.top += 1;
                }
            }
        }
        self.trim();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The digits of `value` rounded to `decimals`, and the power of ten the first stands at.
    fn rounded(value: f64, decimals: usize) -> (Vec<u8>, i32) {
        let number = Decimal::of(value).rounded(decimals);
        let power = number.power();
        (number.digits, power)
    }

    #[test]
    fn a_number_is_rounded_on_fifteen_digits() {
        assert_eq!(rounded(1.005, 2), (vec![1, 0, 1], 0));
        assert_eq!(rounded(2.675, 2), (vec![2, 6, 8], 0));
        assert_eq!(rounded(0.499_999_999_999_999_94, 0), (vec![1], 0));
        assert_eq!(rounded(999.96, 1), (vec![1], 3));
        assert_eq!(rounded(0.004, 2), (vec![], 0));
        assert_eq!(rounded(0.006, 2), (vec![1], -2));
        assert_eq!(rounded(0.6, 0), (vec![1], 0));
        assert_eq!(rounded(0.06, 0), (vec![], 0));
        assert_eq!(rounded(5e-324, 400), (vec![], 0));
    }

    #[test]
    fn a_digit_is_found_by_its_power_of_ten() {
        let number = Decimal::of(1234.5);
        let digits: Vec<u8> = (-2..=4).rev().map(|power| number.digit(power)).collect();
        assert_eq!(digits, [0, 1, 2, 3, 4, 5, 0]);
        assert_eq!((number.whole_digits(), number.decimals()), (4, 1));
        assert_eq!(number.moved(-3).whole_digits(), 1);
    }
}
