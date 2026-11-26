//! The label `PowerPoint` gives a number in each `a:buAutoNum` scheme.
//!
//! Read from PowerPoint 16.114 for Mac's PDF of a list per scheme, each paragraph starting
//! its own list at the number it names (`testing/powerpoint-probes/not-drawn`, `autonum`
//! and `autonum2`):
//!
//! - **Letters** count as a letter repeated: past the alphabet's last letter the first comes
//!   back twice, then three times (`z.`, `aa.`, `bb.`, ... `zz.`, `aaa.`). The number wraps
//!   first: a left-to-right alphabet (Latin, Thai, Devanagari) starts again after 780, so 781
//!   is `a.`; an Arabic or Hebrew one after 392.
//! - **Hebrew** writes the letter of what is left of a full alphabet, then one `ת` (400 in
//!   Hebrew numerals) for every full alphabet (`ת-`, `את-`, ... `תת-`, `אתת-`, in reading
//!   order): PowerPoint drew 45 as `-`, `ת`, `ת`, `א` left to right in a right-to-left
//!   paragraph and `ת`, `ת`, `א`, `-` in a left-to-right one (`unprobed-rows`, `effects`
//!   slide 16), as its paragraph's direction lays out `אתת-`.
//! - **Thai letters** repeat their last letter once more past the first alphabet: 41 is `ฮ.`,
//!   82 `ฮฮฮ.`, 779 twenty of them.
//! - **Roman numerals** never wrap: 4000 is `MMMM.`.
//! - **Circled numbers** of the Wingdings schemes (`circleNumWd*`) run 1 to 10 and start
//!   again; `circleNumDbPlain` runs 1 to 20 and then writes the digits.
//! - **East Asian numerals**: the Simplified Chinese scheme writes tens below 100 (`十一`,
//!   `二十一`, `九十九`), the Traditional one only between 10 and 19 (`十九`, `二○`), the
//!   Japanese and Korean ones never (`一○`); from 100 on every scheme writes digit by digit
//!   with `○` for zero (`一○一`).
//! - **Digits** of other scripts (full-width, Thai, Devanagari) replace the Arabic digits one
//!   for one.

use slideglance_font::text_model::AutoNumScheme;

const LATIN: &[char] = &[
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z',
];
const LATIN_UPPER: &[char] = &[
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S',
    'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
];
/// Arabic letters in alphabetical (hijāʾī) order, as `arabic1Minus` counts.
const ARABIC_ALPHABETICAL: &[char] = &[
    'أ', 'ب', 'ت', 'ث', 'ج', 'ح', 'خ', 'د', 'ذ', 'ر', 'ز', 'س', 'ش', 'ص', 'ض', 'ط', 'ظ', 'ع', 'غ',
    'ف', 'ق', 'ك', 'ل', 'م', 'ن', 'ه', 'و', 'ي',
];
/// Arabic letters in abjad order, as `arabic2Minus` counts.
const ARABIC_ABJAD: &[char] = &[
    'أ', 'ب', 'ج', 'د', 'ه', 'و', 'ز', 'ح', 'ط', 'ي', 'ك', 'ل', 'م', 'ن', 'س', 'ع', 'ف', 'ص', 'ق',
    'ر', 'ش', 'ت', 'ث', 'خ', 'ذ', 'ض', 'غ', 'ظ',
];
const HEBREW: &[char] = &[
    'א', 'ב', 'ג', 'ד', 'ה', 'ו', 'ז', 'ח', 'ט', 'י', 'כ', 'ל', 'מ', 'נ', 'ס', 'ע', 'פ', 'צ', 'ק',
    'ר', 'ש', 'ת',
];
const THAI: &[char] = &[
    'ก', 'ข', 'ค', 'ง', 'จ', 'ฉ', 'ช', 'ซ', 'ฌ', 'ญ', 'ฎ', 'ฏ', 'ฐ', 'ฑ', 'ฒ', 'ณ', 'ด', 'ต', 'ถ',
    'ท', 'ธ', 'น', 'บ', 'ป', 'ผ', 'ฝ', 'พ', 'ฟ', 'ภ', 'ม', 'ย', 'ร', 'ล', 'ว', 'ศ', 'ษ', 'ส', 'ห',
    'ฬ', 'อ', 'ฮ',
];
/// Devanagari vowels, as `hindiAlphaPeriod` counts.
const HINDI_VOWELS: &[char] = &[
    'अ', 'आ', 'इ', 'ई', 'उ', 'ऊ', 'ऋ', 'ऌ', 'ऍ', 'ऎ', 'ए', 'ऐ', 'ऑ', 'ऒ', 'ओ', 'औ',
];
/// Devanagari consonants, as `hindiAlpha1Period` counts.
const HINDI_CONSONANTS: &[char] = &[
    'क', 'ख', 'ग', 'घ', 'ङ', 'च', 'छ', 'ज', 'झ', 'ञ', 'ट', 'ठ', 'ड', 'ढ', 'ण', 'त', 'थ', 'द', 'ध',
    'न', 'प', 'फ', 'ब', 'भ', 'म', 'य', 'र', 'ल', 'ळ', 'व', 'श', 'ष', 'स', 'ह',
];
const FULL_WIDTH_DIGITS: [char; 10] = ['０', '１', '２', '３', '４', '５', '６', '７', '８', '９'];
const THAI_DIGITS: [char; 10] = ['๐', '๑', '๒', '๓', '๔', '๕', '๖', '๗', '๘', '๙'];
const HINDI_DIGITS: [char; 10] = ['०', '१', '२', '३', '४', '५', '६', '७', '८', '९'];
/// The digits East Asian numerals write digit by digit, `○` for zero.
const EA_DIGITS: [char; 10] = ['○', '一', '二', '三', '四', '五', '六', '七', '八', '九'];

/// Where a left-to-right alphabet's count starts again.
const LTR_WRAP: u32 = 780;
/// Where an Arabic or Hebrew alphabet's count starts again.
const RTL_WRAP: u32 = 392;

/// Format `index` (1-based) for the given auto-numbering scheme.
#[must_use]
pub fn format_auto_num(scheme: AutoNumScheme, index: u32) -> String {
    use AutoNumScheme as S;
    let roman = || to_roman(index);
    let latin = |upper: bool| letters(if upper { LATIN_UPPER } else { LATIN }, index, LTR_WRAP);
    match scheme {
        S::ArabicPeriod => format!("{index}."),
        S::ArabicParenR => format!("{index})"),
        S::ArabicPlain => format!("{index}"),
        S::ArabicParenBoth => format!("({index})"),
        S::RomanUcPeriod => format!("{}.", roman()),
        S::RomanLcPeriod => format!("{}.", roman().to_lowercase()),
        S::RomanUcParenR => format!("{})", roman()),
        S::RomanLcParenR => format!("{})", roman().to_lowercase()),
        S::RomanUcParenBoth => format!("({})", roman()),
        S::RomanLcParenBoth => format!("({})", roman().to_lowercase()),
        S::AlphaUcPeriod => format!("{}.", latin(true)),
        S::AlphaLcPeriod => format!("{}.", latin(false)),
        S::AlphaUcParenR => format!("{})", latin(true)),
        S::AlphaLcParenR => format!("{})", latin(false)),
        S::AlphaUcParenBoth => format!("({})", latin(true)),
        S::AlphaLcParenBoth => format!("({})", latin(false)),
        S::CircleNumDbPlain => circled(index, 20, 0x245F).unwrap_or_else(|| index.to_string()),
        S::CircleNumWdWhitePlain => circled(cycle(index, 10), 10, 0x245F).unwrap_or_default(),
        S::CircleNumWdBlackPlain => circled(cycle(index, 10), 10, 0x2775).unwrap_or_default(),
        S::ArabicDbPeriod => format!("{}．", digits(index, &FULL_WIDTH_DIGITS)),
        S::ArabicDbPlain => digits(index, &FULL_WIDTH_DIGITS),
        S::Ea1ChsPeriod => format!("{}.", east_asian(index, Tens::Below100)),
        S::Ea1ChsPlain => east_asian(index, Tens::Below100),
        S::Ea1ChtPeriod => format!("{}.", east_asian(index, Tens::Teens)),
        S::Ea1ChtPlain => east_asian(index, Tens::Teens),
        S::Ea1JpnChsDbPeriod => format!("{}．", east_asian(index, Tens::Never)),
        S::Ea1JpnKorPlain => east_asian(index, Tens::Never),
        S::Ea1JpnKorPeriod => format!("{}.", east_asian(index, Tens::Never)),
        S::Arabic1Minus => format!("{}-", letters(ARABIC_ALPHABETICAL, index, RTL_WRAP)),
        S::Arabic2Minus => format!("{}-", letters(ARABIC_ABJAD, index, RTL_WRAP)),
        S::Hebrew2Minus => format!("{}-", hebrew(index)),
        S::ThaiAlphaPeriod => format!("{}.", thai(index)),
        S::ThaiAlphaParenR => format!("{})", thai(index)),
        S::ThaiAlphaParenBoth => format!("({})", thai(index)),
        S::ThaiNumPeriod => format!("{}.", digits(index, &THAI_DIGITS)),
        S::ThaiNumParenR => format!("{})", digits(index, &THAI_DIGITS)),
        S::ThaiNumParenBoth => format!("({})", digits(index, &THAI_DIGITS)),
        S::HindiAlphaPeriod => format!("{}.", letters(HINDI_VOWELS, index, LTR_WRAP)),
        S::HindiAlpha1Period => format!("{}.", letters(HINDI_CONSONANTS, index, LTR_WRAP)),
        S::HindiNumPeriod => format!("{}.", digits(index, &HINDI_DIGITS)),
        S::HindiNumParenR => format!("{})", digits(index, &HINDI_DIGITS)),
    }
}

/// `index` counted from 1 to `period` and round again; 0 stays 0.
fn cycle(index: u32, period: u32) -> u32 {
    if index == 0 {
        0
    } else {
        (index - 1) % period + 1
    }
}

/// The circled number `index` (1 to `last`) from the run of code points after `before`.
fn circled(index: u32, last: u32, before: u32) -> Option<String> {
    (1..=last)
        .contains(&index)
        .then(|| char::from_u32(before + index))
        .flatten()
        .map(String::from)
}

/// `index` as letters of `alphabet`, the letter repeated once for every full alphabet
/// before it, counted again from 1 after `wrap`. Nothing for 0.
fn letters(alphabet: &[char], index: u32, wrap: u32) -> String {
    let Some(m) = cycle(index, wrap).checked_sub(1) else {
        return String::new();
    };
    let len = alphabet.len() as u32;
    let letter = alphabet[(m % len) as usize];
    std::iter::repeat_n(letter, (m / len + 1) as usize).collect()
}

/// `index` in Thai letters: as [`letters`], with the last letter once more after the first
/// alphabet.
fn thai(index: u32) -> String {
    let mut out = letters(THAI, index, LTR_WRAP);
    let m = cycle(index, LTR_WRAP);
    let len = THAI.len() as u32;
    if m > len && m.is_multiple_of(len) {
        out.push(THAI[THAI.len() - 1]);
    }
    out
}

/// `index` in Hebrew letters, in reading order: the letter of what is left of a full
/// alphabet, then one `ת` for every full alphabet.
fn hebrew(index: u32) -> String {
    let Some(m) = cycle(index, RTL_WRAP).checked_sub(1) else {
        return String::new();
    };
    let len = HEBREW.len() as u32;
    let mut out = String::from(HEBREW[(m % len) as usize]);
    out.extend(std::iter::repeat_n(
        HEBREW[HEBREW.len() - 1],
        (m / len) as usize,
    ));
    out
}

/// `index`'s decimal digits mapped one for one.
fn digits(index: u32, table: &[char; 10]) -> String {
    index
        .to_string()
        .chars()
        .map(|d| table[d.to_digit(10).unwrap_or(0) as usize])
        .collect()
}

/// Which numbers an East Asian scheme writes with `十`.
#[derive(Clone, Copy)]
enum Tens {
    /// 10 to 99: `十`, `十一`, `二十`, `二十一`.
    Below100,
    /// 10 to 19: `十`, `十一`; 20 is `二○`.
    Teens,
    /// None: 10 is `一○`.
    Never,
}

fn east_asian(index: u32, tens: Tens) -> String {
    let (ten, one) = (index / 10, index % 10);
    let unit = |d: u32| {
        if d == 0 {
            String::new()
        } else {
            EA_DIGITS[d as usize].to_string()
        }
    };
    match tens {
        Tens::Below100 if (10..100).contains(&index) => {
            let lead = if ten == 1 { String::new() } else { unit(ten) };
            format!("{lead}十{}", unit(one))
        }
        Tens::Teens if (10..20).contains(&index) => format!("十{}", unit(one)),
        _ => digits(index, &EA_DIGITS),
    }
}

fn to_roman(num: u32) -> String {
    const ROMAN: &[(u32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut result = String::new();
    let mut remaining = num;
    for &(value, symbol) in ROMAN {
        while remaining >= value {
            result.push_str(symbol);
            remaining -= value;
        }
    }
    result
}
