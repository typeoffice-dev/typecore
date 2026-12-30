//! The codes of number formats: read once, then written for each value.
//!
//! The language is that of ECMA-376 Part 1, 18.8.30 and 18.8.31: up to four sections for the numbers above zero, below
//! zero and zero and for text, conditions and colours in brackets, places for digits (`0`, `#`, `?`), groups, percent,
//! powers of ten, fractions, dates and times, languages, calendars and numerals. Where the standard leaves open what a code
//! writes, it writes what PowerPoint 16.114 for Mac draws in a chart: `testing/powerpoint-probes/number-formats` of the
//! `TypeSlides` builder holds the readings. PowerPoint writes a number by `General` where a code is none it reads;
//! [`NumberFormat::read`] says why, and its caller decides.

mod brackets;
mod calendar;
mod decimal;
mod fraction;
mod general;
mod locale;
mod moment;
mod names;
mod numerals;
mod places;
mod section;
mod tokens;
mod umm_al_qura;
mod writer;

use std::fmt;

use brackets::Condition;
use decimal::Decimal;
use section::{Body, Section};
use tokens::{Reserved, sections};
use writer::Writer;

pub use brackets::Rgb;
pub use calendar::{DateSystem, MAX_SERIAL, civil_from_days, date_of, days_from_civil};
pub use general::General;
pub use locale::Region;
pub use names::Names;

/// Why a code cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError(pub String);

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FormatError {}

/// How values are written by a format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Writing {
    pub dates: DateSystem,
    pub general: General,
}

/// The words of a value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Written {
    pub text: String,
    /// The colour its section states.
    pub color: Option<Rgb>,
}

/// A code that has been read.
#[derive(Debug, Clone, PartialEq)]
pub struct NumberFormat {
    /// The sections for numbers, one to three.
    sections: Vec<Section>,
    /// Whether a section for text stands behind them.
    has_words: bool,
}

/// What writes a value.
enum Choice<'a> {
    /// A section, and whether it leaves the minus of a negative number to its own text.
    Section(&'a Section, bool),
    /// `General`, where a lone section is not for the value; whether it leaves the minus out.
    General(bool),
    Nothing,
}

impl NumberFormat {
    /// Reads `code` as a machine of `region` does.
    pub fn read(code: &str, region: Region) -> Result<Self, FormatError> {
        let own = region.code(code).unwrap_or(code);
        Self::of(own, region, Reserved::Read, region.date_separator())
    }

    /// Reads `code` with the letters for years and eras (`b`, `e`, `g`) and `n` as the text they are: `0kg`, which
    /// [`Self::read`] refuses.
    pub fn read_with_text(code: &str, region: Region) -> Result<Self, FormatError> {
        Self::of(code, region, Reserved::Text, region.date_separator())
    }

    /// Reads `code` as an extended chart does on a machine of `region`: its slashes and its short dates stand as it
    /// writes them, and it holds no colour, no `[DBNum1]` and no text beside `General`.
    pub fn read_extended(code: &str, region: Region) -> Result<Self, FormatError> {
        let read = Self::of(code, region, Reserved::Read, "/")?;
        if read.sections.iter().all(Section::is_plain) {
            return Ok(read);
        }
        Err(FormatError(format!(
            "`{code}`: an extended chart reads no colour, no `[DBNum1]` and no text beside `General`"
        )))
    }

    /// Reads `code`, whose dates are parted by `slash`.
    fn of(
        code: &str,
        region: Region,
        reserved: Reserved,
        slash: &str,
    ) -> Result<Self, FormatError> {
        let mut read = Vec::new();
        for tokens in sections(code, reserved)? {
            read.push(Section::of(tokens, region, slash)?);
        }
        if let [only] = read.as_mut_slice()
            && only.body == Body::Words
        {
            // A format for text alone writes every number by `General`, whatever else it states.
            only.color = None;
            only.condition = None;
        }
        let words = read
            .iter()
            .position(|section| section.body == Body::Words)
            .unwrap_or(read.len());
        if words + 1 < read.len() {
            return Err(FormatError(format!(
                "`{code}`: the section with `@` is the last"
            )));
        }
        let conditioned = |section: &Section| section.condition.is_some();
        if read.get(2).is_some_and(conditioned) {
            return Err(FormatError(format!(
                "`{code}`: the third section is for every value the first two are not, and states no condition"
            )));
        }
        let is_number = |section: &Section| {
            matches!(
                section.body,
                Body::Number(_) | Body::Fraction(_) | Body::Moment(_)
            )
        };
        if read.get(3).is_some_and(is_number) {
            return Err(FormatError(format!(
                "`{code}`: the fourth section is for text"
            )));
        }
        let has_words = read.len() > 3 || read.len() > 1 && words < read.len();
        if has_words {
            read.pop();
        }
        Ok(Self {
            sections: read,
            has_words,
        })
    }

    /// Whether one of its sections writes a part of a date: a day, a month, a year or an era, not a time of day alone.
    pub fn writes_date(&self) -> bool {
        self.sections
            .iter()
            .any(|section| matches!(&section.body, Body::Moment(moment) if moment.has_day()))
    }

    /// Whether what it writes numbers above zero by is a date or a time.
    pub fn is_date(&self) -> bool {
        let first = self.sections.first();
        first.is_some_and(|section| matches!(section.body, Body::Moment(_)))
    }

    /// Whether it is `General` alone, which has the room of the place it is written in.
    pub fn is_general(&self) -> bool {
        let [only] = self.sections.as_slice() else {
            return false;
        };
        let bare = Body::General(String::new(), String::new());
        only.is_plain() && only.condition.is_none() && only.body == bare && !self.has_words
    }

    /// Whether one of its sections for numbers writes the number itself, not text alone.
    pub fn writes_value(&self) -> bool {
        self.sections
            .iter()
            .any(|section| !matches!(section.body, Body::Text(_)))
    }

    /// The words of `value`, which is finite; none where its section writes a date or a time and it counts none.
    pub fn write(&self, value: f64, by: &Writing) -> Option<Written> {
        match self.choice(value) {
            Choice::Nothing => Some(Written::default()),
            Choice::General(unsigned) => {
                let value = if unsigned { value.abs() } else { value };
                Some(Written {
                    text: by.general.number(value),
                    color: None,
                })
            }
            Choice::Section(section, unsigned) => {
                let mut text = String::new();
                let signed = value < 0.0 && !unsigned;
                if let Body::Moment(moment) = &section.body {
                    text = moment.write(value, by.dates, section.numerals)?;
                } else if !section.write(value, signed, by, &mut text) && signed {
                    // Nothing of the number is left but zeros, which have no sign: they are those of the number
                    // without its minus.
                    return self.write(-value, by);
                }
                Some(Written {
                    text,
                    color: section.color,
                })
            }
        }
    }

    /// The section `value` is written by.
    fn choice(&self, value: f64) -> Choice<'_> {
        let own = |at: usize| self.sections.get(at).and_then(|section| section.condition);
        match self.sections.as_slice() {
            [only] => {
                let Some(condition) = only.condition else {
                    return Choice::Section(only, false);
                };
                let bare = only.body == Body::General(String::new(), String::new());
                if condition.holds(value) {
                    return Choice::Section(only, condition.is_negative() && !bare);
                }
                if self.has_words || bare {
                    return Choice::Nothing;
                }
                Choice::General(condition.leaves_the_minus())
            }
            [first, second] => {
                let condition = first.condition.unwrap_or(match second.condition {
                    Some(_) => Condition::ABOVE_ZERO,
                    None => Condition::FROM_ZERO,
                });
                if condition.holds(value) {
                    return Choice::Section(first, condition.is_negative());
                }
                match second.condition {
                    None => Choice::Section(second, condition.leaves_the_minus()),
                    Some(stated) if stated.holds(value) => {
                        Choice::Section(second, stated.is_negative())
                    }
                    Some(_) => Choice::Nothing,
                }
            }
            [first, second, third] => {
                let conditions = [
                    (first, own(0).unwrap_or(Condition::ABOVE_ZERO)),
                    (second, own(1).unwrap_or(Condition::BELOW_ZERO)),
                ];
                conditions
                    .into_iter()
                    .find(|(_, condition)| condition.holds(value))
                    .map_or(Choice::Section(third, false), |(section, condition)| {
                        Choice::Section(section, condition.is_negative())
                    })
            }
            _ => Choice::Nothing,
        }
    }
}

impl Section {
    /// Writes `value` into `out`, with its minus before it where it is `signed`. The answer is whether what is written
    /// stands for a number other than zero, or for none.
    fn write(&self, value: f64, signed: bool, by: &Writing, out: &mut String) -> bool {
        if signed {
            out.push('-');
        }
        let value = value.abs();
        let mut writer = Writer::new(out, self.numerals);
        match &self.body {
            Body::Text(text) => writer.text(text),
            Body::Words => writer.number(&by.general.write(value, signed)),
            Body::General(before, after) => {
                writer.text(before);
                writer.general(value, signed, by.general);
                writer.text(after);
            }
            Body::Number(pattern) => return pattern.write(Decimal::of(value), &mut writer),
            Body::Fraction(fraction) => return fraction.write(value, &mut writer),
            Body::Moment(_) => {}
        }
        true
    }
}

#[cfg(test)]
mod tests;
