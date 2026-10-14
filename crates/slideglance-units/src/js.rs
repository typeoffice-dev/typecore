//! What JavaScript writes, for a listing read in that form.
//!
//! A reading is a string a client reads, spelled the way
//! `JSON.stringify`, `String(n)`, `Math.round` and
//! `Number.prototype.toFixed` spell it. Rust spells all four differently, so
//! they are spelled once here rather than in every module that formats
//! a line.
//!
//! They live at the bottom of the stack because a crate that needs one
//! must not have to depend on the MCP server to reach it: a name
//! reachable only by depending upward is not reachable.

use std::fmt::Write as _;

/// A string as `JSON.stringify` writes it, quotes and all.
#[must_use]
pub fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
/// `Math.round`: a half goes up rather than away from zero, so `-0.5`
/// rounds to zero and `f64::round` does not.
#[must_use]
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}
/// A number as `String(n)` writes it: an integral value with no decimal
/// point, no `-0`, and the exponent form outside the range JavaScript
/// writes out in full.
///
/// Rust's own `Display` writes the same digits inside that range and
/// never leaves it, so `1e21` comes out as twenty-two digits and `1e-7`
/// as `0.0000001`; JavaScript writes `1e+21` and `1e-7`. The two meet
/// at a magnitude of `1e-6` below and `1e21` above.
#[must_use]
pub fn number(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let magnitude = value.abs();
    if (1e-6..1e21).contains(&magnitude) {
        return format!("{value}");
    }
    let written = format!("{value:e}");
    match written.split_once('e') {
        Some((mantissa, exponent)) if !exponent.starts_with('-') => {
            format!("{mantissa}e+{exponent}")
        }
        _ => written,
    }
}
/// A number rounded as `Math.round` rounds it and written as `String(n)`
/// writes it, which is how a listing prints a coordinate.
#[must_use]
pub fn rounded(value: f64) -> String {
    number(round(value))
}
/// A number written the way `Number.prototype.toFixed` writes it.
///
/// The sign is taken off first, the magnitude's exact decimal value is
/// rounded at `digits` with a tie going up, and the sign is put back.
/// That is not what `{:.2}` does: Rust rounds a tie to the even digit,
/// so `300.125` comes out `300.12` there and `300.13` here.
///
/// A magnitude of 1e21 or more is written the way `String(n)` writes
/// it, which is what the other side falls back to.
#[must_use]
pub fn to_fixed(value: f64, digits: usize) -> String {
    if !value.is_finite() || value.abs() >= 1e21 {
        return number(value);
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let rounded = round_decimal(&exact_decimal(value.abs(), digits + 25), digits);
    // A magnitude that rounds to nothing keeps no sign, the way
    // `(-0).toFixed(2)` answers `0.00`.
    if rounded.chars().all(|c| c == '0' || c == '.') {
        return rounded;
    }
    format!("{sign}{rounded}")
}
/// The magnitude's decimal expansion, far enough past `digits` that a
/// tie shows as a five followed by zeros and anything else does not.
fn exact_decimal(magnitude: f64, places: usize) -> String {
    format!("{magnitude:.places$}")
}
/// A decimal string rounded at `digits`, with a tie going up.
fn round_decimal(text: &str, digits: usize) -> String {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let kept: Vec<u8> = fraction
        .bytes()
        .chain(std::iter::repeat(b'0'))
        .take(digits)
        .collect();
    // Everything past the cut decides the rounding: a leading five is
    // the tie and goes up, and anything above it goes up with it.
    let rest = fraction.get(digits..).unwrap_or("");
    let up = rest.bytes().next().is_some_and(|d| d >= b'5');
    let mut all: Vec<u8> = whole.bytes().chain(kept).collect();
    if up {
        carry_one(&mut all);
    }
    let whole_len = all.len() - digits;
    let (head, tail) = all.split_at(whole_len);
    let head = String::from_utf8_lossy(head).into_owned();
    if digits == 0 {
        return head;
    }
    format!("{head}.{}", String::from_utf8_lossy(tail))
}
/// One added to a string of digits, carrying left and growing when it
/// has to.
fn carry_one(digits: &mut Vec<u8>) {
    for at in (0..digits.len()).rev() {
        if digits[at] == b'9' {
            digits[at] = b'0';
        } else {
            digits[at] += 1;
            return;
        }
    }
    digits.insert(0, b'1');
}
