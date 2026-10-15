//! Text written into an SVG document: numbers, escaped XML and base64.
//!
//! Numbers are written in the shortest form that reads back as the same
//! `f64`, with no decimal point on an integral value and `-0` written as
//! `0`, so the same display list always gives the same bytes (SlideGlance
//! 1's `geometry/fmt.rs`).

use std::fmt;

/// A number as SVG reads it: integral values without a decimal point,
/// `-0` as `0`, every other value in the shortest form that reads back as
/// the same `f64`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Num(pub f64);

impl fmt::Display for Num {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = self.0;
        if value == 0.0 {
            // Covers -0, which `{}` would write with its sign.
            return f.write_str("0");
        }
        if value.fract() == 0.0 && value.abs() < 1.0e16 {
            // Integral and exactly representable: `{}` writes no decimal for
            // an integral f64 only on some compiler versions, so the integer
            // is written as one.
            return write!(f, "{}", value as i64);
        }
        write!(f, "{value}")
    }
}

/// Whether XML 1.0 allows `ch` in a document: tab, newline, carriage
/// return and everything from the space up, bar U+FFFE and U+FFFF.
fn is_xml_char(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\r') || (ch >= ' ' && ch != '\u{FFFE}' && ch != '\u{FFFF}')
}

/// `input` escaped for a double-quoted attribute value: `&`, `"`, `<` and
/// `>` as entities, tab, newline and carriage return as character
/// references (an XML parser folds a raw one to a space), and a character
/// XML does not allow left out, since it would make the document
/// unparseable.
pub(crate) fn escape_attr(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            other if is_xml_char(other) => out.push(other),
            _ => {}
        }
    }
    out
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `bytes` in standard base64 with padding (RFC 4648 section 4), as a
/// `data:` URL carries them.
pub(crate) fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let sextet = |shift: u32| char::from(BASE64[((n >> shift) & 0x3F) as usize]);
        out.push(sextet(18));
        out.push(sextet(12));
        out.push(if chunk.len() > 1 { sextet(6) } else { '=' });
        out.push(if chunk.len() > 2 { sextet(0) } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integral_numbers_have_no_decimal_and_minus_zero_is_zero() {
        assert_eq!(Num(0.0).to_string(), "0");
        assert_eq!(Num(-0.0).to_string(), "0");
        assert_eq!(Num(96.0).to_string(), "96");
        assert_eq!(Num(-1.0).to_string(), "-1");
    }

    #[test]
    fn fractional_numbers_keep_their_shortest_form() {
        assert_eq!(Num(0.5).to_string(), "0.5");
        assert_eq!(Num(-1.25).to_string(), "-1.25");
        assert_eq!(Num(0.1 + 0.2).to_string(), "0.30000000000000004");
        assert_eq!(Num(1.0e17).to_string(), "100000000000000000");
    }

    #[test]
    fn an_attribute_value_escapes_its_quotes_and_markup() {
        assert_eq!(
            escape_attr("a & b \"c\" <d> >e<"),
            "a &amp; b &quot;c&quot; &lt;d&gt; &gt;e&lt;"
        );
        assert_eq!(escape_attr("it's"), "it's");
        assert_eq!(escape_attr("한국어 \"日\""), "한국어 &quot;日&quot;");
    }

    #[test]
    fn escaping_keeps_a_value_inside_its_attribute_and_drops_what_xml_forbids() {
        assert_eq!(
            escape_attr("A\" onload=\"x\u{0}\u{1b}\nB\t&"),
            "A&quot; onload=&quot;x&#10;B&#9;&amp;"
        );
        assert_eq!(escape_attr("a\u{8}b\u{FFFF}c"), "abc");
    }

    #[test]
    fn base64_pads_a_short_last_group() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xFB, 0xFF]), "+/8=");
    }
}
