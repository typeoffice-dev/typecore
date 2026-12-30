//! The digits of the scripts a code names, and numbers spoken in Chinese, Japanese and Korean.

use super::decimal::Decimal;
use super::locale::Region;

/// The numerals a number is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Numerals {
    /// The byte a locale names them with; 0 and 1 are the digits 0 to 9.
    system: u8,
    /// Whether `[DBNum1]` to `[DBNum4]` names them: `General` keeps every digit of a number beside it.
    counted: bool,
}

/// The digits of a number spoken in an East Asian language, and the words between them.
struct Speech {
    digits: &'static str,
    /// Ten, a hundred, a thousand.
    units: [&'static str; 3],
    /// Ten thousand, and that twice and three times over.
    myriads: [&'static str; 3],
    /// Whether a one stands before ten, a hundred and a thousand.
    ones: bool,
    /// Whether a zero stands for the places left out between two digits.
    zeros: bool,
}

/// The first byte of the systems [`SPEECHES`] holds.
const FIRST_SPEECH: u8 = 0x1B;

const FULL_WIDTH: &str = "０１２３４５６７８９";
const TENS: [&str; 3] = ["十", "百", "千"];

const fn speech(
    digits: &'static str,
    units: [&'static str; 3],
    myriads: [&'static str; 3],
    ones: bool,
    zeros: bool,
) -> Speech {
    Speech {
        digits,
        units,
        myriads,
        ones,
        zeros,
    }
}

/// The systems of Japanese, Chinese in China, Chinese in Taiwan and Korean, as `[DBNum1]` and so on count them.
///
/// PowerPoint 16.114 for Mac wrote these digits and these words (`testing/powerpoint-probes/number-formats` of the
/// `TypeSlides` builder).
const SPEECHES: [Speech; 13] = [
    speech(
        "〇一二三四五六七八九",
        TENS,
        ["万", "億", "兆"],
        false,
        false,
    ),
    speech(
        "〇壱弐参四伍六七八九",
        ["拾", "百", "阡"],
        ["萬", "億", "兆"],
        true,
        false,
    ),
    speech(FULL_WIDTH, TENS, ["万", "億", "兆"], false, false),
    speech("○一二三四五六七八九", TENS, ["万", "亿", "兆"], true, true),
    speech(
        "零壹贰叁肆伍陆柒捌玖",
        ["拾", "佰", "仟"],
        ["万", "亿", "兆"],
        true,
        true,
    ),
    speech(FULL_WIDTH, TENS, ["万", "亿", "兆"], true, true),
    speech("○一二三四五六七八九", TENS, ["萬", "億", "兆"], true, true),
    speech(
        "零壹貳參肆伍陸柒捌玖",
        ["拾", "佰", "仟"],
        ["萬", "億", "兆"],
        true,
        true,
    ),
    speech(FULL_WIDTH, TENS, ["萬", "億", "兆"], true, true),
    speech(
        "０一二三四五六七八九",
        TENS,
        ["万", "億", "兆"],
        true,
        false,
    ),
    speech(
        "零壹貳參四伍六七八九",
        ["拾", "百", "阡"],
        ["萬", "億", "兆"],
        true,
        false,
    ),
    speech(FULL_WIDTH, TENS, ["万", "億", "兆"], false, false),
    speech(
        "영일이삼사오육칠팔구",
        ["십", "백", "천"],
        ["만", "억", "조"],
        true,
        false,
    ),
];

/// The first of the systems of each language in [`SPEECHES`].
const JAPANESE: u8 = 0x1B;
const CHINESE: u8 = 0x1E;
const TAIWANESE: u8 = 0x21;
const KOREAN: u8 = 0x24;

impl Numerals {
    pub(super) fn of(system: u8) -> Self {
        Self {
            system,
            counted: false,
        }
    }

    /// The numerals of `[DBNum1]` to `[DBNum4]` in a language, that of `region` where the code names none. The fourth is
    /// Korean alone; the others write the digits 0 to 9 by it.
    pub(super) fn spoken(system: u8, lcid: u16, region: Region) -> Self {
        let first = match lcid & 0x3FF {
            0x11 => JAPANESE,
            0x04 if matches!(lcid, 0x0404 | 0x0C04 | 0x1404) => TAIWANESE,
            0x04 => CHINESE,
            0x12 => KOREAN,
            _ => match region {
                Region::Japan => JAPANESE,
                Region::China => CHINESE,
                Region::Taiwan => TAIWANESE,
                Region::Korea | Region::Other => KOREAN,
            },
        };
        if system > 3 && first != KOREAN {
            return Self::default();
        }
        Self {
            system: first + system - 1,
            counted: true,
        }
    }

    pub(super) fn digit(self, digit: u8) -> char {
        let digit = digit.min(9);
        let zero = match self.system {
            0x02 => '\u{0660}',
            0x03 => '\u{06F0}',
            0x04 => '\u{0966}',
            0x05 => '\u{09E6}',
            0x06 => '\u{0A66}',
            0x07 => '\u{0AE6}',
            0x08 => '\u{0B66}',
            // Tamil and Ethiopic write no zero of their own.
            0x09 if digit > 0 => '\u{0BE6}',
            0x0A => '\u{0C66}',
            0x0B => '\u{0CE6}',
            0x0C => '\u{0D66}',
            0x0D => '\u{0E50}',
            0x0E => '\u{0ED0}',
            0x0F => '\u{0F20}',
            0x10 => '\u{1040}',
            0x11 if digit > 0 => '\u{1368}',
            0x12 => '\u{17E0}',
            0x13 => '\u{1810}',
            _ => match self.speech() {
                Some(speech) => {
                    return speech.digits.chars().nth(digit.into()).unwrap_or_default();
                }
                None => '0',
            },
        };
        char::from_u32(zero as u32 + u32::from(digit)).unwrap_or(zero)
    }

    fn speech(self) -> Option<&'static Speech> {
        SPEECHES.get(usize::from(self.system.checked_sub(FIRST_SPEECH)?))
    }

    /// Whether `General` writes a number as it is spoken.
    pub(super) fn is_spoken(self) -> bool {
        self.speech().is_some()
    }

    pub(super) fn is_counted(self) -> bool {
        self.counted
    }

    /// The number of a day, an hour and so on as it is spoken, with `width` digits at least: from ten to nineteen
    /// without its one, and digit by digit in full width.
    pub(super) fn count(self, count: i64, width: usize, out: &mut String) {
        let padded = format!("{count:0width$}");
        let spoken = self.speech().filter(|speech| speech.digits != FULL_WIDTH);
        match spoken {
            Some(speech) if count >= 10 => {
                let number = Decimal::of(count as f64);
                let start = out.len();
                speech.write_whole(&number, out);
                let one = speech.digits.chars().nth(1).unwrap_or_default();
                let ten = speech.units[0];
                // A formal ten keeps its one.
                if count < 20 && ten != "拾" && out[start..].starts_with(one) {
                    out.replace_range(start..start + one.len_utf8(), "");
                }
            }
            _ => self.digits(&padded, out),
        }
    }

    /// The digits of `text` one by one.
    pub(super) fn digits(self, text: &str, out: &mut String) {
        for c in text.chars() {
            match c.to_digit(10) {
                Some(digit) => out.push(self.digit(digit as u8)),
                None => out.push(c),
            }
        }
    }

    /// `number` as it is spoken, its decimals digit by digit.
    pub(super) fn speak(self, number: &Decimal, out: &mut String) {
        let Some(speech) = self.speech() else {
            return;
        };
        if number.whole_digits() == 0 {
            out.push(self.digit(0));
        } else {
            speech.write_whole(number, out);
        }
        if number.decimals() > 0 {
            out.push('.');
        }
        for place in 1..=number.decimals() {
            out.push(self.digit(number.digit(-(place as i32))));
        }
    }
}

impl Speech {
    fn digit(&self, digit: u8) -> char {
        self.digits.chars().nth(digit.into()).unwrap_or_default()
    }

    /// The whole part of `number`, which is not zero.
    fn write_whole(&self, number: &Decimal, out: &mut String) {
        let digits = number.whole_digits();
        let groups = digits.div_ceil(4).min(self.myriads.len() + 1);
        let last = self.myriads.len();
        // Zeros left out since the last digit written.
        let mut skipped = false;
        let mut written = false;
        for group in (0..groups).rev() {
            let lowest = group * 4;
            let highest = if group == last {
                digits
            } else {
                (lowest + 4).min(digits)
            };
            let mut any = false;
            if highest - lowest > 4 {
                // Behind the last word a number has no more: it is read digit by digit.
                for power in (lowest..highest).rev() {
                    out.push(self.digit(number.digit(power as i32)));
                }
                any = true;
                skipped = false;
            } else {
                for place in (0..highest - lowest).rev() {
                    let digit = number.digit((lowest + place) as i32);
                    if digit == 0 {
                        skipped = true;
                        continue;
                    }
                    if skipped && written && self.zeros {
                        out.push(self.digit(0));
                    }
                    skipped = false;
                    if place == 0 || digit > 1 || self.ones {
                        out.push(self.digit(digit));
                    }
                    if place > 0 {
                        out.push_str(self.units[place - 1]);
                    }
                    any = true;
                    written = true;
                }
                // The zeros at the end of a group are not spoken, those of a whole group are.
                skipped = !any;
            }
            if any && group > 0 {
                out.push_str(self.myriads[group - 1]);
            }
            written |= any;
        }
    }
}
