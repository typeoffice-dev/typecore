//! A `ToUnicode` CMap as any writer states it: `bfchar` and `bfrange`
//! sections (a range's destination a string or an array of strings),
//! codes of one to four bytes, destinations in UTF-16BE.

use std::collections::BTreeMap;

use crate::glyph_error::GlyphError;
use crate::syntax::{Lexer, Value};

/// Character code (its byte length and value) to the text it reads as.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct UnicodeMap {
    map: BTreeMap<(usize, u32), String>,
}

impl UnicodeMap {
    /// The text `code`, `length` bytes long, reads as.
    pub(crate) fn get(&self, length: usize, code: u32) -> Option<&str> {
        self.map.get(&(length, code)).map(String::as_str)
    }

    /// Read a `ToUnicode` CMap stream.
    pub(crate) fn parse(data: &[u8]) -> Result<Self, GlyphError> {
        let mut lexer = Lexer::new(data, 0);
        let mut operands: Vec<Value> = Vec::new();
        let mut section: Option<&'static str> = None;
        let mut out = Self::default();
        while let Some(value) = lexer.next_value()? {
            match value {
                Value::Keyword(word) => {
                    match word.as_str() {
                        "beginbfchar" => section = Some("bfchar"),
                        "beginbfrange" => section = Some("bfrange"),
                        "endbfchar" => {
                            for pair in operands.chunks(2) {
                                if let [Value::Str(source), destination] = pair {
                                    if let (Some(code), Some(text)) =
                                        (code_of(source), text_of(destination))
                                    {
                                        out.map.insert((source.len(), code), text);
                                    }
                                }
                            }
                            section = None;
                        }
                        "endbfrange" => {
                            for triple in operands.chunks(3) {
                                if let [Value::Str(low), Value::Str(high), destination] = triple {
                                    out.insert_range(low, high, destination);
                                }
                            }
                            section = None;
                        }
                        _ => {}
                    }
                    operands.clear();
                }
                other if section.is_some() => operands.push(other),
                _ => operands.clear(),
            }
        }
        Ok(out)
    }

    fn insert_range(&mut self, low: &[u8], high: &[u8], destination: &Value) {
        let (Some(first), Some(last)) = (code_of(low), code_of(high)) else {
            return;
        };
        if last < first {
            return;
        }
        let length = low.len();
        match destination {
            Value::Str(start) => {
                let mut units = utf16_units(start);
                for code in first..=last {
                    self.map
                        .insert((length, code), String::from_utf16_lossy(&units));
                    // The range steps the last code unit of the
                    // destination, as every writer means it.
                    if let Some(unit) = units.last_mut() {
                        *unit = unit.wrapping_add(1);
                    }
                }
            }
            Value::Array(items) => {
                for (code, item) in (first..=last).zip(items) {
                    if let Some(text) = text_of(item) {
                        self.map.insert((length, code), text);
                    }
                }
            }
            _ => {}
        }
    }
}

/// A code's bytes as one big-endian number; `None` past four bytes.
fn code_of(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || bytes.len() > 4 {
        return None;
    }
    Some(
        bytes
            .iter()
            .fold(0_u32, |code, byte| code << 8 | u32::from(*byte)),
    )
}

fn utf16_units(bytes: &[u8]) -> Vec<u16> {
    bytes
        .chunks(2)
        .map(|pair| u16::from_be_bytes([pair[0], pair.get(1).copied().unwrap_or(0)]))
        .collect()
}

fn text_of(destination: &Value) -> Option<String> {
    match destination {
        Value::Str(bytes) => Some(String::from_utf16_lossy(&utf16_units(bytes))),
        // A glyph name destination: the name itself is the best reading
        // the map offers.
        Value::Name(name) => Some(name.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_chars_and_array_ranges_all_read() {
        let cmap = b"1 begincodespacerange\n<00><FF>\nendcodespacerange\n\
            2 beginbfrange\n<27><29><0031>\n<40><41>[<0041> <D83DDE00>]\nendbfrange\n\
            1 beginbfchar\n<0003> <0020>\nendbfchar\n";
        let map = UnicodeMap::parse(cmap).expect("a CMap");
        assert_eq!(map.get(1, 0x27), Some("1"));
        assert_eq!(map.get(1, 0x28), Some("2"));
        assert_eq!(map.get(1, 0x29), Some("3"));
        assert_eq!(map.get(1, 0x2a), None);
        assert_eq!(map.get(1, 0x40), Some("A"));
        assert_eq!(map.get(1, 0x41), Some("\u{1F600}"));
        assert_eq!(map.get(2, 0x0003), Some(" "));
        assert_eq!(
            map.get(1, 0x03),
            None,
            "a two-byte code is not a one-byte one"
        );
    }
}
