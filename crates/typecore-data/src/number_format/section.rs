//! A section of a code: the values it is for, its colour, and what it writes by kind.

use super::FormatError;
use super::brackets::{Bracket, Condition, Rgb};
use super::fraction::Fraction;
use super::locale::{Locale, Region, System};
use super::moment::Moment;
use super::numerals::Numerals;
use super::places::Pattern;
use super::tokens::{Reserved, Token, sections};

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Section {
    pub(super) color: Option<Rgb>,
    pub(super) condition: Option<Condition>,
    pub(super) numerals: Numerals,
    pub(super) body: Body,
}

/// What a section writes.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Body {
    /// Text alone, or nothing.
    Text(String),
    /// `@`: a number as `General` writes it, without what else stands in the section.
    Words,
    /// `General` between text before and after it.
    General(String, String),
    Number(Pattern),
    Fraction(Fraction),
    Moment(Moment),
}

impl Section {
    /// The section of `tokens` on a machine of `region`, its dates parted by `slash`.
    pub(super) fn of(tokens: Vec<Token>, region: Region, slash: &str) -> Result<Self, FormatError> {
        let mut color = None;
        let mut condition = None;
        let mut locale = None;
        let mut spoken = None;
        let mut body = Vec::new();
        for token in tokens {
            let once = match token {
                Token::Bracket(Bracket::Color(stated)) => color.replace(stated).is_none(),
                Token::Bracket(Bracket::Condition(stated)) => condition.replace(stated).is_none(),
                Token::Bracket(Bracket::Spoken(stated)) => spoken.replace(stated).is_none(),
                Token::Bracket(Bracket::Locale(text, stated)) => {
                    if !text.is_empty() {
                        body.push(Token::Text(text));
                    }
                    locale.replace(stated).is_none()
                }
                token => {
                    body.push(token);
                    true
                }
            };
            if !once {
                return Err(FormatError(
                    "a section states a colour, a condition, a language and a system of numbers once"
                        .to_owned(),
                ));
            }
        }
        let locale = locale.unwrap_or_default();
        if let Some(system) = locale.system {
            let own = system_section(system, region)?;
            return Ok(Self {
                color,
                condition,
                ..own
            });
        }
        let mut body = Body::of(body, &locale, region, slash)?;
        let numerals = match spoken {
            Some(system) => {
                if !body.is_spoken() {
                    return Err(FormatError(
                        "`[DBNum1]` stands beside no percent, no power of ten and no fraction"
                            .to_owned(),
                    ));
                }
                Numerals::spoken(system, locale.lcid, region)
            }
            None => locale.numerals,
        };
        // A section that states only what it is for writes its numbers by `General`.
        let stated = color.is_some() || condition.is_some() || spoken.is_some();
        if stated && body == Body::Text(String::new()) {
            body = Body::General(String::new(), String::new());
        }
        Ok(Self {
            color,
            condition,
            numerals,
            body,
        })
    }

    /// Whether it states no colour, no system its numbers are counted in and nothing beside `General`.
    pub(super) fn is_plain(&self) -> bool {
        let accompanied = matches!(
            &self.body,
            Body::General(before, after) if !before.is_empty() || !after.is_empty()
        );
        self.color.is_none() && !self.numerals.is_counted() && !accompanied
    }
}

/// The long date or the time of `region`, which `[$-F800]` and `[$-F400]` write in place of their section.
fn system_section(system: System, region: Region) -> Result<Section, FormatError> {
    let tokens = sections(region.own(system), Reserved::Read)?.swap_remove(0);
    Section::of(tokens, region, region.date_separator())
}

impl Body {
    fn of(
        tokens: Vec<Token>,
        locale: &Locale,
        region: Region,
        slash: &str,
    ) -> Result<Self, FormatError> {
        let count = |wanted: fn(&Token) -> bool| tokens.iter().filter(|t| wanted(t)).count();
        let percents = count(|t| matches!(t, Token::Percent));
        let generals = count(|t| matches!(t, Token::General));
        let words = count(|t| matches!(t, Token::Words));
        let places = count(|t| matches!(t, Token::Place(_)));
        let powers = count(|t| matches!(t, Token::Exponent { .. }));
        let slashes = count(|t| matches!(t, Token::Slash));
        let moments = count(|t| {
            matches!(
                t,
                Token::Letters(..)
                    | Token::Halves(_)
                    | Token::Hijri(_)
                    | Token::Bracket(Bracket::Elapsed(..))
            )
        });
        if words > 0 {
            if places + moments + generals + percents + powers + slashes > 0 {
                return Err(FormatError(
                    "`@` stands with text alone in a section".to_owned(),
                ));
            }
            return Ok(Self::Words);
        }
        if generals > 0 && tokens.contains(&Token::Point) {
            return Err(FormatError(
                "a point stands beside places for digits".to_owned(),
            ));
        }
        if moments > 0 {
            return Moment::of(tokens, locale, region, slash).map(Self::Moment);
        }
        if percents > 1 {
            return Err(FormatError("`%` stands once in a section".to_owned()));
        }
        if generals > 0 {
            if generals > 1 || places + powers + slashes > 0 {
                return Err(FormatError(
                    "`General` stands once in a section, and without places for digits".to_owned(),
                ));
            }
            let at = tokens.iter().position(|t| *t == Token::General);
            let (before, after) = tokens.split_at(at.unwrap_or(0));
            return Ok(Self::General(text_of(before), text_of(&after[1..])));
        }
        if slashes > 0 {
            return Fraction::of(tokens).map(Self::Fraction);
        }
        if places == 0 && powers == 0 && !tokens.contains(&Token::Point) {
            return Ok(Self::Text(text_of(&tokens)));
        }
        Pattern::of(tokens).map(Self::Number)
    }

    /// Whether its numbers may be spoken.
    fn is_spoken(&self) -> bool {
        match self {
            Self::Number(pattern) => pattern.is_plain(),
            Self::General(before, after) => !before.contains('%') && !after.contains('%'),
            Self::Fraction(_) | Self::Words => false,
            Self::Text(_) | Self::Moment(_) => true,
        }
    }
}

/// The characters of `tokens` that stand for themselves where no digit does. Of commas side by side the first does.
pub(super) fn text_of(tokens: &[Token]) -> String {
    let mut out = String::new();
    for (i, token) in tokens.iter().enumerate() {
        match token {
            Token::Text(text) => out.push_str(text),
            Token::Digit(digit) => out.push(*digit),
            Token::Comma if i > 0 && tokens[i - 1] == Token::Comma => {}
            Token::Comma => out.push(','),
            Token::Point => out.push('.'),
            Token::Colon => out.push(':'),
            Token::Percent => out.push('%'),
            _ => {}
        }
    }
    out
}
