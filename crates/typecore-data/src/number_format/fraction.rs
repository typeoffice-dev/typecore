//! Numbers written as fractions: `# ?/?`, `?/?`, `# ??/100`.

use super::FormatError;
use super::decimal::Decimal;
use super::numerals::Numerals;
use super::places::{Part, is_place, whole_parts, write_whole, write_zero};
use super::section::text_of;
use super::tokens::{Place, Token};
use super::writer::Writer;

/// The most places of a denominator that are counted.
const MOST_PLACES: usize = 9;

/// What stands under the slash.
#[derive(Debug, Clone, PartialEq)]
enum Denominator {
    /// The nearest number of at most so many digits.
    Places(Vec<Place>),
    /// The number the code states, and its digits.
    Fixed(f64, String),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Fraction {
    /// The places of the whole number and the text around it up to the last of them; none where the fraction holds the
    /// whole number too.
    whole: Vec<Part>,
    grouped: bool,
    /// What stands between the whole number and the numerator, or before the numerator.
    between: String,
    numerator: Vec<Place>,
    /// The slash, and the text beside it.
    slash: String,
    denominator: Denominator,
    after: String,
    percent: bool,
}

impl Fraction {
    pub(super) fn of(tokens: Vec<Token>) -> Result<Self, FormatError> {
        let refused = || FormatError("a fraction stands as `# ?/?` or `?/8`".to_owned());
        let slash = tokens.iter().position(|token| *token == Token::Slash);
        let slash = slash.ok_or_else(refused)?;
        let (over, under) = (&tokens[..slash], &tokens[slash + 1..]);
        let single = |token: &Token| {
            !matches!(
                token,
                Token::Slash | Token::Point | Token::Colon | Token::Exponent { .. }
            )
        };
        if !over.iter().chain(under).all(single) {
            return Err(refused());
        }
        let over_text = trailing_text(over);
        let (over, beside) = over.split_at(over.len() - over_text);
        let places = over.iter().rev().map_while(place_of).count();
        let (head, numerator) = over.split_at(over.len() - places);
        if places == 0 || head.last() == Some(&Token::Comma) {
            return Err(refused());
        }
        let last = head
            .iter()
            .rposition(|token| matches!(token, Token::Place(_)))
            .map_or(0, |at| at + 1);
        // Commas behind the last whole place group nothing and scale nothing.
        let (whole, between) = head.split_at(last);
        let (whole, grouped, _) = whole_parts(whole);
        let under_text = under.iter().take_while(|token| is_text(token)).count();
        let (behind, under) = under.split_at(under_text);
        let (denominator, after) = Denominator::of(under).ok_or_else(refused)?;
        if after.iter().any(|token| matches!(token, Token::Place(_))) {
            return Err(refused());
        }
        Ok(Self {
            whole,
            grouped,
            between: text_of(between),
            numerator: numerator.iter().filter_map(place_of).collect(),
            slash: format!("{}/{}", text_of(beside), text_of(behind)),
            denominator,
            after: text_of(after),
            percent: tokens.contains(&Token::Percent),
        })
    }

    /// Writes `value`, which is at least zero. The answer is whether it stands for more than zero: beside a whole
    /// number a fraction always does.
    pub(super) fn write(&self, value: f64, out: &mut Writer<'_>) -> bool {
        let value = if self.percent { value * 100.0 } else { value };
        let (over, under) = self.denominator.nearest(value);
        if !self.whole.iter().any(is_place) {
            out.text(&self.between);
            self.write_parts(over, under, out);
            out.text(&self.after);
            return over > 0.0;
        }
        let whole = (over / under).floor();
        let rest = over - whole * under;
        let written = Decimal::of(whole);
        let nothing = rest == 0.0 && !self.numerator.contains(&Place::Zero);
        if nothing && written.is_zero() {
            // A number without a fraction shows its zero.
            write_zero(&self.whole, out);
        } else {
            write_whole(&self.whole, &written, self.grouped, false, out);
        }
        if nothing {
            if self.numerator.contains(&Place::Blank) || self.denominator.is_padded() {
                // The room of the fraction `0/1`.
                let mut fraction = String::new();
                let mut room = Writer::new(&mut fraction, Numerals::default());
                self.write_parts(0.0, 1.0, &mut room);
                let width = self.between.chars().count() + fraction.chars().count();
                out.text(&" ".repeat(width));
            }
        } else {
            if !written.is_zero() || self.whole.contains(&Part::Place(Place::Zero)) {
                out.text(&self.between);
            } else if self.numerator.first() == Some(&Place::Blank) {
                out.text(&" ".repeat(self.between.chars().count()));
            }
            self.write_parts(rest, under, out);
        }
        out.text(&self.after);
        true
    }

    fn write_parts(&self, over: f64, under: f64, out: &mut Writer<'_>) {
        let numerator: Vec<Part> = self.numerator.iter().copied().map(Part::Place).collect();
        write_least(&numerator, &Decimal::of(over), out);
        out.text(&self.slash);
        match &self.denominator {
            Denominator::Fixed(_, digits) => out.number(digits),
            Denominator::Places(places) if places.first() == Some(&Place::Zero) => {
                let places: Vec<Part> = places.iter().copied().map(Part::Place).collect();
                write_least(&places, &Decimal::of(under), out);
            }
            // Without a zero in front the digits stand at the left, and the places left over behind them.
            Denominator::Places(places) => {
                let digits = Decimal::of(under);
                let count = digits.whole_digits();
                for power in (0..count).rev() {
                    out.digit(digits.digit(power as i32));
                }
                for place in places.iter().skip(count) {
                    out.missing(*place);
                }
            }
        }
    }
}

/// Writes a whole number by `places`, a zero for the number zero at least.
fn write_least(places: &[Part], number: &Decimal, out: &mut Writer<'_>) {
    if number.is_zero() {
        write_zero(places, out);
    } else {
        write_whole(places, number, false, false, out);
    }
}

impl Denominator {
    /// The denominator `tokens` start with, and the tokens behind it.
    fn of(tokens: &[Token]) -> Option<(Self, &[Token])> {
        if matches!(tokens.first(), Some(Token::Digit(_))) {
            let digit = |token: &Token| match token {
                Token::Digit(digit) => Some(*digit),
                Token::Place(Place::Zero) => Some('0'),
                _ => None,
            };
            let digits: String = tokens.iter().map_while(digit).collect();
            let number = digits.parse().ok()?;
            return Some((Self::Fixed(number, digits.clone()), &tokens[digits.len()..]));
        }
        let places: Vec<Place> = tokens.iter().map_while(place_of).collect();
        let after = &tokens[places.len()..];
        let known = !places.is_empty() && !matches!(after.first(), Some(Token::Digit(_)));
        known.then_some((Self::Places(places), after))
    }

    fn is_padded(&self) -> bool {
        matches!(self, Self::Places(places) if places.contains(&Place::Blank))
    }

    /// The fraction nearest to `value`, its numerator with the whole number.
    ///
    /// Over a stated number it is rounded half up; else it is the last of the fractions the value unfolds to whose
    /// denominator fits its places, each step on the remainder of a double (PowerPoint 16.114 writes 0.333333 by
    /// `# ??/??` as 1/3 and 0.108 as 4/37).
    fn nearest(&self, value: f64) -> (f64, f64) {
        let whole = value.floor();
        let mut rest = value - whole;
        let places = match self {
            Self::Fixed(number, _) => {
                return (whole * number + (rest * number + 0.5).floor(), *number);
            }
            Self::Places(places) => places.len().min(MOST_PLACES),
        };
        let most = (10_u64.pow(places as u32) - 1) as f64;
        let (mut before, mut last) = ((1.0, 0.0), (whole, 1.0));
        while rest > 0.0 {
            let inverse = 1.0 / rest;
            let step = inverse.floor();
            let next = (step * last.0 + before.0, step * last.1 + before.1);
            if next.1 > most {
                break;
            }
            (before, last) = (last, next);
            rest = inverse - step;
        }
        last
    }
}

fn place_of(token: &Token) -> Option<Place> {
    match token {
        Token::Place(place) => Some(*place),
        _ => None,
    }
}

fn is_text(token: &Token) -> bool {
    matches!(token, Token::Text(_) | Token::Percent | Token::Comma)
}

/// How many tokens at the end of `tokens` are text.
fn trailing_text(tokens: &[Token]) -> usize {
    let text = |token: &&Token| is_text(token) || matches!(token, Token::Digit(_));
    tokens.iter().rev().take_while(text).count()
}
