//! Numbers written by the places of a code: whole and decimal digits, groups, percent and powers of ten.

use super::FormatError;
use super::decimal::Decimal;
use super::section::text_of;
use super::tokens::{Place, Token};
use super::writer::Writer;

/// A part of a number's code.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Part {
    Text(String),
    Place(Place),
    Point,
}

/// The places of a section and the text between them.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pattern {
    /// What stands before the point; all of it where the code has none.
    whole: Vec<Part>,
    /// The point and what stands after it.
    rest: Vec<Part>,
    /// Commas between the digits, every three.
    grouped: bool,
    /// The power of ten the number is written by: two for `%`, three less for each comma behind the places.
    scale: i32,
    percent: bool,
    power: Option<Power>,
}

/// `E+` and what stands after it.
#[derive(Debug, Clone, PartialEq)]
struct Power {
    /// Whether a plus stands before a power that is not negative.
    signed: bool,
    /// Text between `E` and the sign.
    before: String,
    /// The places of the power, and what stands behind them.
    parts: Vec<Part>,
}

impl Pattern {
    pub(super) fn of(tokens: Vec<Token>) -> Result<Self, FormatError> {
        let at = tokens
            .iter()
            .position(|token| matches!(token, Token::Exponent { .. }));
        let (number, power) = match at {
            Some(at) => (&tokens[..at], Some(&tokens[at..])),
            None => (&tokens[..], None),
        };
        let colon = tokens.iter().position(|token| *token == Token::Colon);
        if colon.is_some_and(|at| tokens[at..].iter().any(|t| matches!(t, Token::Place(_)))) {
            return Err(FormatError(
                "`:` parts hours, minutes and seconds, no places for digits".to_owned(),
            ));
        }
        let point = number.iter().position(|token| *token == Token::Point);
        let (whole, decimals) = number.split_at(point.unwrap_or(number.len()));
        let (whole, grouped, behind) = whole_parts(whole);
        let (rest, further) = decimal_parts(decimals);
        let percent = tokens.contains(&Token::Percent);
        let power = power.map(Power::of).transpose()?;
        let mut scale = -3 * (behind + further);
        if power.is_some() {
            if percent {
                return Err(FormatError(
                    "`%` does not stand beside a power of ten".to_owned(),
                ));
            }
            if !whole.iter().chain(&rest).any(is_place) {
                return Err(FormatError(
                    "a power of ten stands behind places for digits".to_owned(),
                ));
            }
            // Commas scale no number a power of ten does.
            scale = 0;
        } else if percent {
            scale += 2;
        }
        Ok(Self {
            whole,
            rest,
            grouped,
            scale,
            percent,
            power,
        })
    }

    /// Whether it writes a number as it is, not in hundredths or powers of ten.
    pub(super) fn is_plain(&self) -> bool {
        self.power.is_none() && !self.percent
    }

    /// Writes `number`; the answer is whether a digit other than zero was.
    pub(super) fn write(&self, number: Decimal, out: &mut Writer<'_>) -> bool {
        let decimals = self.rest.iter().filter(|part| is_place(part)).count();
        match &self.power {
            None => {
                let number = number.moved(self.scale).rounded(decimals);
                self.write_places(&number, false, out);
                !number.is_zero()
            }
            Some(power) => {
                let places = self.whole.iter().filter(|part| is_place(part)).count();
                let (number, exponent) = scientific(number, places, decimals);
                // Zero fills every place before the point.
                self.write_places(&number, number.is_zero(), out);
                power.write(exponent, out);
                !number.is_zero()
            }
        }
    }

    fn write_places(&self, number: &Decimal, filled: bool, out: &mut Writer<'_>) {
        write_whole(&self.whole, number, self.grouped, filled, out);
        if !self.whole.iter().any(is_place) && !self.rest.is_empty() {
            // A point alone keeps the whole number before it.
            for power in (0..number.whole_digits()).rev() {
                out.digit(number.digit(power as i32));
            }
        }
        let mut place = 0;
        for part in &self.rest {
            match part {
                Part::Text(text) => out.text(text),
                Part::Point => out.text("."),
                Part::Place(kind) => {
                    place += 1;
                    if place <= number.decimals() {
                        out.digit(number.digit(-(place as i32)));
                    } else {
                        out.missing(*kind);
                    }
                }
            }
        }
    }
}

/// Writes the whole part of `number` by `parts`. The first place takes every digit the others leave.
pub(super) fn write_whole(
    parts: &[Part],
    number: &Decimal,
    grouped: bool,
    filled: bool,
    out: &mut Writer<'_>,
) {
    let places = parts.iter().filter(|part| is_place(part)).count();
    let digits = number.whole_digits();
    let mut left = places;
    for part in parts {
        match part {
            Part::Text(text) => out.text(text),
            Part::Point => out.text("."),
            Part::Place(kind) => {
                let first = left == places;
                left -= 1;
                let from = if first { digits.max(places) } else { left + 1 };
                for power in (left..from).rev() {
                    let comma = grouped && power > 0 && power % 3 == 0;
                    if power < digits || filled {
                        out.digit(number.digit(power as i32));
                    } else if !out.missing(*kind) {
                        continue;
                    }
                    if comma {
                        let blank = *kind == Place::Blank && power >= digits && !filled;
                        out.text(if blank { " " } else { "," });
                    }
                }
            }
        }
    }
}

/// Writes the number zero by `parts`, a digit in the last place whatever its kind.
pub(super) fn write_zero(parts: &[Part], out: &mut Writer<'_>) {
    let last = parts.iter().rposition(is_place);
    for (at, part) in parts.iter().enumerate() {
        match part {
            Part::Text(text) => out.text(text),
            Part::Point => out.text("."),
            Part::Place(_) if Some(at) == last => out.digit(0),
            Part::Place(kind) => {
                out.missing(*kind);
            }
        }
    }
}

pub(super) fn is_place(part: &Part) -> bool {
    matches!(part, Part::Place(_))
}

/// The mantissa of `number` rounded to `decimals`, and its power of ten: a multiple of the whole places, so that
/// `##0.0E+0` writes thousands, millions and so on. Without one the mantissa is below one.
fn scientific(number: Decimal, places: usize, decimals: usize) -> (Decimal, i32) {
    if number.is_zero() {
        return (number, 0);
    }
    let step = places.max(1) as i32;
    let below = i32::from(places == 0);
    let mut exponent = (number.power() + below).div_euclid(step) * step;
    let mut mantissa = number.moved(-exponent).rounded(decimals);
    if mantissa.whole_digits() > places {
        // Rounding brought it to the next power of ten.
        exponent += step;
        mantissa = mantissa.moved(-step).rounded(decimals);
    }
    (mantissa, exponent)
}

/// The parts before the point, whether commas group their digits, and how many commas stand behind the last place.
pub(super) fn whole_parts(tokens: &[Token]) -> (Vec<Part>, bool, i32) {
    let mut parts = Vec::new();
    let mut grouped = false;
    let mut behind = 0;
    for (i, token) in tokens.iter().enumerate() {
        if *token == Token::Comma && follows_place(&tokens[..i]) {
            if tokens[i..].iter().any(|t| matches!(t, Token::Place(_))) {
                grouped = true;
            } else {
                behind += 1;
            }
            continue;
        }
        push(&mut parts, token, i.checked_sub(1).map(|i| &tokens[i]));
    }
    (parts, grouped, behind)
}

/// The parts from the point on, and how many commas stand behind the last place.
fn decimal_parts(tokens: &[Token]) -> (Vec<Part>, i32) {
    let mut parts = Vec::new();
    let mut behind = 0;
    for (i, token) in tokens.iter().enumerate() {
        if *token == Token::Comma && (i == 1 || follows_place(&tokens[..i])) {
            if !tokens[i..].iter().any(|t| matches!(t, Token::Place(_))) {
                behind += 1;
            }
            continue;
        }
        push(&mut parts, token, i.checked_sub(1).map(|i| &tokens[i]));
    }
    (parts, behind)
}

/// Whether the last of `tokens` is a place, or commas directly behind one.
fn follows_place(tokens: &[Token]) -> bool {
    let last = tokens.iter().rfind(|token| **token != Token::Comma);
    matches!(last, Some(Token::Place(_)))
}

/// Adds the part `token` is to `parts`, `before` the token before it.
fn push(parts: &mut Vec<Part>, token: &Token, before: Option<&Token>) {
    let mut one = [0; 4];
    let text = match token {
        Token::Place(place) => {
            parts.push(Part::Place(*place));
            return;
        }
        Token::Point if !parts.contains(&Part::Point) => {
            parts.push(Part::Point);
            return;
        }
        Token::Text(text) => text.as_str(),
        Token::Digit(digit) => digit.encode_utf8(&mut one),
        Token::Point => ".",
        Token::Colon => ":",
        Token::Percent => "%",
        Token::Comma if before != Some(&Token::Comma) => ",",
        _ => return,
    };
    if let Some(Part::Text(held)) = parts.last_mut() {
        held.push_str(text);
    } else {
        parts.push(Part::Text(text.to_owned()));
    }
}

impl Power {
    fn of(tokens: &[Token]) -> Result<Self, FormatError> {
        let signed = matches!(tokens.first(), Some(Token::Exponent { signed: true }));
        let tokens = &tokens[1..];
        let place = tokens
            .iter()
            .position(|token| matches!(token, Token::Place(_)));
        let known = tokens
            .iter()
            .all(|token| !matches!(token, Token::Exponent { .. }));
        let Some(place) = place.filter(|_| known) else {
            return Err(FormatError(
                "`E+` stands once in a section, with places for its power behind it".to_owned(),
            ));
        };
        let (before, tokens) = tokens.split_at(place);
        let mut parts = Vec::new();
        for (i, token) in tokens.iter().enumerate() {
            if *token != Token::Comma {
                push(&mut parts, token, i.checked_sub(1).map(|i| &tokens[i]));
            }
        }
        Ok(Self {
            signed,
            before: text_of(before),
            parts,
        })
    }

    fn write(&self, exponent: i32, out: &mut Writer<'_>) {
        out.text("E");
        out.text(&self.before);
        if exponent < 0 {
            out.text("-");
        } else if self.signed {
            out.text("+");
        }
        let at = self.parts.iter().position(|part| *part == Part::Point);
        let (places, rest) = self.parts.split_at(at.unwrap_or(self.parts.len()));
        let power = Decimal::of(f64::from(exponent));
        // A power of zero has its digit too.
        write_whole(places, &power, false, power.is_zero(), out);
        for part in rest {
            match part {
                Part::Text(text) => out.text(text),
                Part::Point => out.text("."),
                Part::Place(kind) => {
                    out.missing(*kind);
                }
            }
        }
    }
}
