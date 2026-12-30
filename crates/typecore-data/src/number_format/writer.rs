//! Where the digits and the text of a number go out.

use super::decimal::Decimal;
use super::general::General;
use super::numerals::Numerals;
use super::tokens::Place;

/// The words of a number as they grow, its digits in the numerals of its section.
pub(super) struct Writer<'a> {
    out: &'a mut String,
    numerals: Numerals,
}

impl<'a> Writer<'a> {
    pub(super) fn new(out: &'a mut String, numerals: Numerals) -> Self {
        Self { out, numerals }
    }

    pub(super) fn text(&mut self, text: &str) {
        self.out.push_str(text);
    }

    pub(super) fn digit(&mut self, digit: u8) {
        self.out.push(self.numerals.digit(digit));
    }

    /// Writes the digits among the characters of `text` in its numerals, the others as they stand.
    pub(super) fn number(&mut self, text: &str) {
        self.numerals.digits(text, self.out);
    }

    /// Writes `value`, which is at least zero, by `general`, or as it is spoken in numerals that are words.
    pub(super) fn general(&mut self, value: f64, negative: bool, general: General) {
        let text = general.write(value, negative);
        if !self.numerals.is_spoken() {
            self.number(&text);
            return;
        }
        let spoken = match text.parse() {
            Ok(shown) if !self.numerals.is_counted() => shown,
            _ => value,
        };
        self.numerals.speak(&Decimal::of(spoken), self.out);
    }

    /// Writes what a place without a digit does; whether that is anything.
    pub(super) fn missing(&mut self, place: Place) -> bool {
        match place {
            Place::Zero => self.digit(0),
            Place::Blank => self.text(" "),
            Place::Hash => return false,
        }
        true
    }
}
