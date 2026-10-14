//! Style values written in CSS syntax with authored lengths (`"repeat(3, minmax(2cm, 1fr))"`,
//! `"span 2 / 4"`, `"8pt 1cm"`), read by taffy's own parser.
//!
//! taffy computes in EMU here and its parser reads a length only as `px`, so every
//! number followed by an authored length unit (`docs/design/model.md`, units: `cm`, `mm`,
//! `in`, `pt`, `pc`, `pi`, `px` at 96 to the inch, `emu`) is rewritten to that many EMU
//! as `px` before taffy sees it. Everything else reaches taffy as written: a percent, an
//! `fr`, a bare number (a line, a span, a repeat count) and a keyword, except a bare
//! zero, which CSS reads as a length and is rewritten to `0px`. A unit that is no
//! authored length (`em`, `vw`) reaches taffy unchanged and taffy refuses it, so no
//! length is ever read in a unit the author did not write. `calc()` is refused: taffy is
//! built without it, since resolving one needs a handle the caller dereferences.

use std::fmt;
use std::str::FromStr;

use slideglance_units::authored::emu_per;

/// A style value taffy could not read, with the value as the author wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CssError {
    pub value: String,
    pub reason: String,
}

impl fmt::Display for CssError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not a style value: {}", self.value, self.reason)
    }
}

impl std::error::Error for CssError {}

/// Reads `value` as a taffy style type, its authored lengths in EMU.
pub fn parse<T>(value: &str) -> Result<T, CssError>
where
    T: FromStr<Err = taffy::ParseError>,
{
    let error = |reason: String| CssError {
        value: value.to_owned(),
        reason,
    };
    if value.to_ascii_lowercase().contains("calc(") {
        return Err(error("calc() is not supported".to_owned()));
    }
    T::from_str(&in_emu(value)).map_err(|e| error(e.to_string()))
}

/// `value` with every authored length rewritten to its EMU as `px`.
pub fn in_emu(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let mut out = String::with_capacity(value.len());
    let mut i = 0;
    while i < chars.len() {
        match number_at(&chars, i) {
            Some(end) => {
                let unit_end = (end..chars.len())
                    .find(|&j| !chars[j].is_ascii_alphabetic())
                    .unwrap_or(chars.len());
                let number: String = chars[i..end].iter().collect();
                let unit: String = chars[end..unit_end].iter().collect();
                match (number.parse::<f64>(), emu_per(&unit)) {
                    (Ok(n), Some(per)) => {
                        out.push_str(&format!("{}px", n * per));
                    }
                    // CSS reads a bare zero as a length; taffy's parser does not.
                    (Ok(n), None) if unit.is_empty() && n == 0.0 && !in_function(&chars, i) => {
                        out.push_str("0px");
                    }
                    _ => {
                        out.push_str(&number);
                        out.push_str(&unit);
                    }
                }
                i = unit_end;
            }
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out
}

/// Whether position `i` is inside parentheses, where a bare number is an argument
/// (`repeat(0, ...)`) and not a length.
fn in_function(chars: &[char], i: usize) -> bool {
    let mut depth = 0i32;
    for c in &chars[..i] {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
    }
    depth > 0
}

/// Where a number starting at `i` ends, when a number starts there. A number starts at
/// a token boundary, so the digits of a line name such as `col2` are not one.
fn number_at(chars: &[char], i: usize) -> Option<usize> {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    if i > 0 && ident(chars[i - 1]) && !(chars[i - 1] == '-' && starts_number(chars, i - 1)) {
        return None;
    }
    let mut j = i;
    if matches!(chars.get(j), Some('+' | '-')) {
        j += 1;
    }
    let digits_from = j;
    while chars.get(j).is_some_and(char::is_ascii_digit) {
        j += 1;
    }
    if chars.get(j) == Some(&'.') && chars.get(j + 1).is_some_and(char::is_ascii_digit) {
        j += 1;
        while chars.get(j).is_some_and(char::is_ascii_digit) {
            j += 1;
        }
    }
    (j > digits_from && chars[digits_from..j].iter().any(char::is_ascii_digit)).then_some(j)
}

/// Whether the sign at `i` begins a number: it is followed by a digit or a point and
/// stands at a token boundary itself.
fn starts_number(chars: &[char], i: usize) -> bool {
    let boundary = i == 0 || !(chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_');
    boundary
        && chars
            .get(i + 1)
            .is_some_and(|c| c.is_ascii_digit() || *c == '.')
}
