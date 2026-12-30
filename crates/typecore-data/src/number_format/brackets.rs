//! What stands in the square brackets of a section: a colour, a condition, a locale with the text before it, a system
//! of East Asian numbers, or all the hours, minutes or seconds of a time.

use super::FormatError;
use super::locale::{Locale, locale};

/// Red, green and blue.
pub type Rgb = [u8; 3];

/// All of a unit a time holds, in place of what is left over the next larger one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    Hours,
    Minutes,
    Seconds,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Bracket {
    Color(Rgb),
    Condition(Condition),
    /// `[$text-locale]`: text that stands for itself, a currency's sign, and what its locale changes.
    Locale(String, Locale),
    /// `[DBNum1]` to `[DBNum4]`.
    Spoken(u8),
    /// `[h]`, `[mm]`: a unit and how many digits it has at least.
    Elapsed(Unit, usize),
}

/// How a condition compares a value with its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comparison {
    Less,
    AtMost,
    Equal,
    Other,
    AtLeast,
    More,
}

/// The values a section is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Condition {
    comparison: Comparison,
    number: f64,
}

impl Condition {
    /// The values above zero, below zero, and from zero on: those of sections that state none.
    pub(super) const ABOVE_ZERO: Self = Self::new(Comparison::More, 0.0);
    pub(super) const BELOW_ZERO: Self = Self::new(Comparison::Less, 0.0);
    pub(super) const FROM_ZERO: Self = Self::new(Comparison::AtLeast, 0.0);

    const fn new(comparison: Comparison, number: f64) -> Self {
        Self { comparison, number }
    }

    pub(super) fn holds(self, value: f64) -> bool {
        match self.comparison {
            Comparison::Less => value < self.number,
            Comparison::AtMost => value <= self.number,
            Comparison::Equal => value == self.number,
            Comparison::Other => value != self.number,
            Comparison::AtLeast => value >= self.number,
            Comparison::More => value > self.number,
        }
    }

    /// Whether it holds for numbers below zero alone, so that its section writes them without a minus.
    pub(super) fn is_negative(self) -> bool {
        match self.comparison {
            Comparison::Less => self.number <= 0.0,
            Comparison::AtMost | Comparison::Equal => self.number < 0.0,
            _ => false,
        }
    }

    /// Whether the section behind it, which is for every other value, writes a number below zero without a minus: where
    /// it is for no number above zero, and where this one is for every number up to one below zero.
    pub(super) fn leaves_the_minus(self) -> bool {
        match self.comparison {
            Comparison::More | Comparison::AtLeast => self.number <= 0.0,
            Comparison::Other => self.number < 0.0,
            Comparison::Less | Comparison::AtMost => self.is_negative(),
            Comparison::Equal => false,
        }
    }
}

/// The colours a format names.
const COLORS: [(&str, Rgb); 8] = [
    ("Black", [0, 0, 0]),
    ("Blue", [0, 0, 255]),
    ("Cyan", [0, 255, 255]),
    ("Green", [0, 255, 0]),
    ("Magenta", [255, 0, 255]),
    ("Red", [255, 0, 0]),
    ("White", [255, 255, 255]),
    ("Yellow", [255, 255, 0]),
];

/// The colours `[Color1]` to `[Color56]` number.
///
/// PowerPoint 16.114 for Mac drew the labels of a chart in them (`testing/powerpoint-probes/number-formats` of the
/// `TypeSlides` builder).
const NUMBERED: [u32; 56] = [
    0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, 0x800000,
    0x008000, 0x000080, 0x808000, 0x800080, 0x008080, 0xC0C0C0, 0x808080, 0x9999FF, 0x993366,
    0xFFFFCC, 0xCCFFFF, 0x660066, 0xFF8080, 0x0066CC, 0xCCCCFF, 0x000080, 0xFF00FF, 0xFFFF00,
    0x00FFFF, 0x800080, 0x800000, 0x008080, 0x0000FF, 0x00CCFF, 0xCCFFFF, 0xCCFFCC, 0xFFFF99,
    0x99CCFF, 0xFF99CC, 0xCC99FF, 0xFFCC99, 0x3366FF, 0x33CCCC, 0x99CC00, 0xFFCC00, 0xFF9900,
    0xFF6600, 0x666699, 0x969696, 0x003366, 0x339966, 0x003300, 0x333300, 0x993300, 0x993366,
    0x333399, 0x333333,
];

/// What `inside` brackets says.
pub(super) fn bracket(inside: &str) -> Result<Bracket, FormatError> {
    let known = if let Some(currency) = inside.strip_prefix('$') {
        let (text, tag) = currency.split_once('-').unwrap_or((currency, ""));
        Some(Bracket::Locale(text.to_owned(), locale(tag)))
    } else if inside.starts_with(['<', '>', '=']) {
        condition(inside).map(Bracket::Condition)
    } else {
        color(inside.trim_end())
            .map(Bracket::Color)
            .or_else(|| spoken(inside))
            .or_else(|| elapsed(inside))
    };
    known.ok_or_else(|| FormatError(format!("`[{inside}]` is not in the formats of numbers")))
}

/// A condition by its sign and its number: what the text behind the sign starts with, and zero where that is none.
fn condition(inside: &str) -> Option<Condition> {
    let comparisons = [
        ("<=", Comparison::AtMost),
        ("<>", Comparison::Other),
        ("<", Comparison::Less),
        (">=", Comparison::AtLeast),
        (">", Comparison::More),
        ("=", Comparison::Equal),
    ];
    let (text, comparison) = comparisons
        .into_iter()
        .find_map(|(sign, comparison)| Some((inside.strip_prefix(sign)?, comparison)))?;
    let text = text.trim_start();
    let number = leading_number(text);
    if comparison == Comparison::Equal && number.is_none() {
        return None;
    }
    let (number, rest) = number.unwrap_or((0.0, text));
    // A power of ten without its digits is no number.
    let broken = number != 0.0 && rest.starts_with(['E', 'e']);
    (!broken).then(|| Condition::new(comparison, number))
}

/// The number `text` starts with and what stands behind it.
fn leading_number(text: &str) -> Option<(f64, &str)> {
    let digits = |from: usize| {
        let count = text[from..].bytes().take_while(u8::is_ascii_digit).count();
        from + count
    };
    let whole = usize::from(text.starts_with(['+', '-']));
    let mut end = digits(whole);
    let mut counted = end - whole;
    if text[end..].starts_with('.') {
        let last = digits(end + 1);
        counted += last - end - 1;
        end = last;
    }
    if counted == 0 {
        return None;
    }
    if text[end..].starts_with(['E', 'e']) {
        let signed = text[end + 1..].starts_with(['+', '-']);
        let from = end + 1 + usize::from(signed);
        let last = digits(from);
        if last > from {
            end = last;
        }
    }
    let number = text[..end].parse().ok()?;
    Some((number, &text[end..]))
}

fn color(name: &str) -> Option<Rgb> {
    let named = COLORS
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name));
    if let Some((_, color)) = named {
        return Some(*color);
    }
    let number = strip_word(name, "color")?.trim_start();
    if !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let place = number.parse::<usize>().ok()?.checked_sub(1)?;
    let [_, red, green, blue] = NUMBERED.get(place)?.to_be_bytes();
    Some([red, green, blue])
}

fn spoken(inside: &str) -> Option<Bracket> {
    match strip_word(inside, "dbnum")? {
        "1" => Some(Bracket::Spoken(1)),
        "2" => Some(Bracket::Spoken(2)),
        "3" => Some(Bracket::Spoken(3)),
        "4" => Some(Bracket::Spoken(4)),
        _ => None,
    }
}

fn elapsed(inside: &str) -> Option<Bracket> {
    let first = inside.chars().next()?;
    let unit = match first.to_ascii_lowercase() {
        'h' => Unit::Hours,
        'm' => Unit::Minutes,
        's' => Unit::Seconds,
        _ => return None,
    };
    let same = inside.chars().all(|c| c.eq_ignore_ascii_case(&first));
    same.then_some(Bracket::Elapsed(unit, inside.len()))
}

fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let start = text.get(..word.len())?;
    start
        .eq_ignore_ascii_case(word)
        .then(|| &text[word.len()..])
}
