//! `General`: a number by as many digits as its place has room for.

use super::decimal::Decimal;

/// What the point and the exponent of a power of ten take of the room of its digits: `.E+05`.
const POWER_ROOM: usize = 5;

/// How a caller writes a number by `General`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum General {
    /// By at most so many characters, the point among them, and its minus too where `sign` says so. A number that keeps
    /// more of its digits by a power of ten is written with one.
    Within { characters: usize, sign: bool },
    /// By the shortest decimal digits that name the number.
    Shortest,
}

impl General {
    /// What a cell and a label have room for (ECMA-376 Part 1, 18.8.30: eleven characters).
    pub const LABEL: Self = Self::Within {
        characters: 11,
        sign: false,
    };
    /// What the data table of a chart has room for, as PowerPoint 16.114 for Mac draws it: -1234567.89.
    pub const TABLE: Self = Self::Within {
        characters: 11,
        sign: true,
    };
    /// What the labels of a value axis have room for, as PowerPoint 16.114 for Mac draws them: 13.333333, -6.666667.
    pub const AXIS: Self = Self::Within {
        characters: 9,
        sign: true,
    };
    /// What the numbers of a trendline's equation have room for, as PowerPoint 16.114 for Mac draws them: 1234.6, 2E-05.
    pub const EQUATION: Self = Self::Within {
        characters: 6,
        sign: false,
    };

    /// `value`, which is at least zero, in digits; `negative` where its minus takes a character of its room.
    /// `value`, which is finite, with its sign.
    pub fn number(self, value: f64) -> String {
        let negative = value < 0.0;
        let digits = self.write(value.abs(), negative);
        if negative {
            format!("-{digits}")
        } else {
            digits
        }
    }

    pub(super) fn write(self, value: f64, negative: bool) -> String {
        match self {
            Self::Shortest => format!("{value}"),
            Self::Within { characters, sign } => {
                within(value, characters - usize::from(sign && negative))
            }
        }
    }
}

/// `value` by at most `room` characters.
///
/// Both forms are measured on the digits before they are rounded: a decimal one keeps the digits its room holds, a
/// power of ten those beside its exponent, and one less beside an exponent of 99 and more. The form that keeps more is
/// written, the decimal one where both keep as many: in eleven characters 0.0000999999999 as 1E-04, 0.000099999 as
/// 0.000099999.
fn within(value: f64, room: usize) -> String {
    let number = Decimal::of(value);
    if number.is_zero() {
        return "0".to_owned();
    }
    let power = number.power();
    let whole = number.whole_digits();
    // `0.` stands before the decimals of a number below one, a point behind the digits of another.
    let decimals = room.saturating_sub(whole.max(1) + 1);
    let kept_decimal = if whole > room {
        0
    } else {
        // The zeros in front of its digits take their room too.
        let digits = i64::from(power) + 1 + decimals as i64;
        usize::try_from(digits).unwrap_or(0)
    };
    let long = usize::from(power.abs() >= 99);
    let kept_power = room.saturating_sub(POWER_ROOM + long).max(1);
    let significant = number.significant();
    let decimal = kept_decimal.min(significant);
    if whole <= room && decimal > 0 && decimal >= kept_power.min(significant) {
        let rounded = number.clone().rounded(decimals);
        if rounded.whole_digits() <= room {
            return plain(&rounded);
        }
    }
    by_power(number, kept_power)
}

/// The digits of `number` with a point, as they are.
fn plain(number: &Decimal) -> String {
    let mut out = String::new();
    for power in (0..number.whole_digits().max(1)).rev() {
        out.push(char::from(b'0' + number.digit(power as i32)));
    }
    if number.decimals() > 0 {
        out.push('.');
    }
    for place in 1..=number.decimals() {
        out.push(char::from(b'0' + number.digit(-(place as i32))));
    }
    out
}

/// `number` by `digits` digits and a power of ten of two digits at least.
fn by_power(number: Decimal, digits: usize) -> String {
    let mut power = number.power();
    let mut mantissa = number.moved(-power).rounded(digits - 1);
    if mantissa.whole_digits() > 1 {
        power += 1;
        mantissa = mantissa.moved(-1);
    }
    let sign = if power < 0 { '-' } else { '+' };
    format!("{}E{sign}{:02}", plain(&mantissa), power.abs())
}

#[cfg(test)]
mod tests {
    use super::General;

    /// PowerPoint 16.114 for Mac drew these on a value axis, in a data table and in the equations of trendlines
    /// (`testing/powerpoint-probes/number-formats` of the `TypeSlides` builder).
    #[test]
    fn a_number_takes_the_form_its_room_holds() {
        for (value, text) in [
            (2.0 / 3.0, "0.6666667"),
            (-2.0 / 3.0, "-0.666667"),
            (-200.0 / 3.0, "-66.66667"),
            (999_999_999.0, "999999999"),
            (1e9, "1E+09"),
            (-2.5e8, "-2.5E+08"),
            (1_234_567_890.0, "1.235E+09"),
            (0.000_123_456_789, "0.0001235"),
            (0.000_098_765_431_2, "9.877E-05"),
            (0.000_03, "0.00003"),
            (7.5e-8, "7.5E-08"),
            (-1_234.568_8, "-1234.569"),
            (9.876_543_12e99, "9.88E+99"),
        ] {
            assert_eq!(General::AXIS.number(value), text);
        }
        for (value, text) in [
            (1.0 / 3.0, "0.333333333"),
            (-1_234_567.891_234, "-1234567.89"),
            (12_345_678_901.0, "12345678901"),
        ] {
            assert_eq!(General::TABLE.number(value), text);
        }
        for (value, text) in [
            (2.5, "2.5"),
            (1_234.567, "1234.6"),
            (0.000_015, "2E-05"),
            (0.000_002_5, "3E-06"),
            (15_000_000.0, "2E+07"),
            (2_500_000.0, "3E+06"),
            (10.522_9, "10.523"),
            (0.080_8, "0.0808"),
        ] {
            assert_eq!(General::EQUATION.number(value), text);
        }
    }
}
