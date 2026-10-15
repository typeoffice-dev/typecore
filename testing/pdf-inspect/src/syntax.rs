//! PDF syntax read without trusting the writer: a lexer that reports
//! where it failed instead of panicking, and the object values built on
//! it. The glyph reader uses it on files this project did not write.

use std::collections::BTreeMap;

use crate::glyph_error::GlyphError;

/// A dictionary: name (without its slash) to value.
pub(crate) type Dict = BTreeMap<String, Value>;

/// One PDF object value, or an operator of a content stream.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Null,
    Bool(bool),
    Num(f64),
    /// A literal or hexadecimal string, as bytes.
    Str(Vec<u8>),
    /// A name, without its slash and with `#xx` escapes resolved.
    Name(String),
    Array(Vec<Value>),
    Dict(Dict),
    /// An indirect reference: object number and generation.
    Ref(u32, u16),
    /// A bare keyword: a content-stream operator, `stream`, `endobj`.
    Keyword(String),
}

impl Value {
    pub(crate) fn as_num(&self) -> Option<f64> {
        match self {
            Value::Num(value) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn as_name(&self) -> Option<&str> {
        match self {
            Value::Name(name) => Some(name),
            _ => None,
        }
    }

    pub(crate) fn as_dict(&self) -> Option<&Dict> {
        match self {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }

    pub(crate) fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }
}

/// One lexical token.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Str(Vec<u8>),
    Name(String),
    ArrayStart,
    ArrayEnd,
    DictStart,
    DictEnd,
    Keyword(String),
}

fn is_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0')
}

fn is_delimiter(byte: u8) -> bool {
    is_whitespace(byte)
        || matches!(
            byte,
            b'[' | b']' | b'<' | b'>' | b'(' | b')' | b'/' | b'%' | b'{' | b'}'
        )
}

/// A cursor over PDF syntax. Cloning it is a lookahead.
#[derive(Clone)]
pub(crate) struct Lexer<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }

    fn error(&self, what: &str) -> GlyphError {
        GlyphError::Syntax {
            offset: self.pos,
            what: what.to_string(),
        }
    }

    /// Skip whitespace and comments.
    fn skip_blank(&mut self) {
        while let Some(&byte) = self.data.get(self.pos) {
            if is_whitespace(byte) {
                self.pos += 1;
            } else if byte == b'%' {
                while let Some(&next) = self.data.get(self.pos) {
                    if next == b'\n' || next == b'\r' {
                        break;
                    }
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
    }

    fn word_end(&self) -> usize {
        self.data[self.pos..]
            .iter()
            .position(|b| is_delimiter(*b))
            .map_or(self.data.len(), |offset| self.pos + offset)
    }

    fn next_token(&mut self) -> Result<Option<Token>, GlyphError> {
        self.skip_blank();
        let Some(&byte) = self.data.get(self.pos) else {
            return Ok(None);
        };
        let token = match byte {
            b'[' => {
                self.pos += 1;
                Token::ArrayStart
            }
            b']' => {
                self.pos += 1;
                Token::ArrayEnd
            }
            b'{' | b'}' => {
                // PostScript calculator braces carry nothing the reader
                // asks about; read them as keywords.
                self.pos += 1;
                Token::Keyword(char::from(byte).to_string())
            }
            b'<' if self.data.get(self.pos + 1) == Some(&b'<') => {
                self.pos += 2;
                Token::DictStart
            }
            b'>' if self.data.get(self.pos + 1) == Some(&b'>') => {
                self.pos += 2;
                Token::DictEnd
            }
            b'<' => Token::Str(self.hex_string()?),
            b'(' => Token::Str(self.literal_string()?),
            b'/' => {
                self.pos += 1;
                let end = self.word_end();
                let name = decode_name(&self.data[self.pos..end]);
                self.pos = end;
                Token::Name(name)
            }
            b'+' | b'-' | b'.' | b'0'..=b'9' => {
                let end = self.word_end();
                let text = String::from_utf8_lossy(&self.data[self.pos..end]).into_owned();
                let value = text
                    .parse::<f64>()
                    .map_err(|_| self.error(&format!("`{text}` is not a number")))?;
                self.pos = end;
                Token::Num(value)
            }
            b')' | b'>' => return Err(self.error("an unmatched string delimiter")),
            _ => {
                let end = self.word_end();
                let word = String::from_utf8_lossy(&self.data[self.pos..end]).into_owned();
                self.pos = end;
                Token::Keyword(word)
            }
        };
        Ok(Some(token))
    }

    fn hex_string(&mut self) -> Result<Vec<u8>, GlyphError> {
        let start = self.pos + 1;
        let Some(length) = self.data[start..].iter().position(|b| *b == b'>') else {
            return Err(self.error("a hexadecimal string with no `>`"));
        };
        let digits: Vec<u8> = self.data[start..start + length]
            .iter()
            .copied()
            .filter(|b| !is_whitespace(*b))
            .collect();
        let mut bytes = Vec::with_capacity(digits.len().div_ceil(2));
        for pair in digits.chunks(2) {
            let high = hex_value(pair[0]).ok_or_else(|| self.error("a non-hex digit"))?;
            let low = match pair.get(1) {
                Some(digit) => hex_value(*digit).ok_or_else(|| self.error("a non-hex digit"))?,
                None => 0,
            };
            bytes.push(high << 4 | low);
        }
        self.pos = start + length + 1;
        Ok(bytes)
    }

    fn literal_string(&mut self) -> Result<Vec<u8>, GlyphError> {
        let mut depth = 1;
        let mut bytes = Vec::new();
        self.pos += 1;
        while depth > 0 {
            let Some(&byte) = self.data.get(self.pos) else {
                return Err(self.error("a literal string with no `)`"));
            };
            self.pos += 1;
            match byte {
                b'\\' => {
                    let Some(&escaped) = self.data.get(self.pos) else {
                        return Err(self.error("a literal string ending in `\\`"));
                    };
                    self.pos += 1;
                    match escaped {
                        b'n' => bytes.push(b'\n'),
                        b'r' => bytes.push(b'\r'),
                        b't' => bytes.push(b'\t'),
                        b'b' => bytes.push(0x08),
                        b'f' => bytes.push(0x0c),
                        b'\r' => {
                            // A line continuation, `\r\n` included.
                            if self.data.get(self.pos) == Some(&b'\n') {
                                self.pos += 1;
                            }
                        }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            let mut value = u32::from(escaped - b'0');
                            for _ in 0..2 {
                                match self.data.get(self.pos) {
                                    Some(next @ b'0'..=b'7') => {
                                        value = value * 8 + u32::from(*next - b'0');
                                        self.pos += 1;
                                    }
                                    _ => break,
                                }
                            }
                            // Three octal digits reach 511; the high bit
                            // is dropped, as the specification says.
                            bytes.push((value & 0xff) as u8);
                        }
                        other => bytes.push(other),
                    }
                }
                b'(' => {
                    depth += 1;
                    bytes.push(byte);
                }
                b')' => {
                    depth -= 1;
                    if depth > 0 {
                        bytes.push(byte);
                    }
                }
                other => bytes.push(other),
            }
        }
        Ok(bytes)
    }

    /// The next value, or `None` at the end of the data. A keyword that
    /// is not `true`, `false` or `null` comes back as [`Value::Keyword`].
    pub(crate) fn next_value(&mut self) -> Result<Option<Value>, GlyphError> {
        let Some(token) = self.next_token()? else {
            return Ok(None);
        };
        self.value_from(token).map(Some)
    }

    fn value_from(&mut self, token: Token) -> Result<Value, GlyphError> {
        Ok(match token {
            Token::Num(value) => self.maybe_reference(value)?,
            Token::Str(bytes) => Value::Str(bytes),
            Token::Name(name) => Value::Name(name),
            Token::ArrayStart => {
                let mut items = Vec::new();
                loop {
                    match self.next_token()? {
                        None => return Err(self.error("an array with no `]`")),
                        Some(Token::ArrayEnd) => break,
                        Some(token) => items.push(self.value_from(token)?),
                    }
                }
                Value::Array(items)
            }
            Token::DictStart => {
                let mut dict = Dict::new();
                loop {
                    match self.next_token()? {
                        None => return Err(self.error("a dictionary with no `>>`")),
                        Some(Token::DictEnd) => break,
                        Some(Token::Name(key)) => {
                            let Some(token) = self.next_token()? else {
                                return Err(self.error("a dictionary key with no value"));
                            };
                            if token == Token::DictEnd {
                                // A key with no value reads as null.
                                dict.insert(key, Value::Null);
                                break;
                            }
                            let value = self.value_from(token)?;
                            dict.insert(key, value);
                        }
                        Some(_) => return Err(self.error("a dictionary key that is not a name")),
                    }
                }
                Value::Dict(dict)
            }
            Token::ArrayEnd => return Err(self.error("an unmatched `]`")),
            Token::DictEnd => return Err(self.error("an unmatched `>>`")),
            Token::Keyword(word) => match word.as_str() {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                "null" => Value::Null,
                _ => Value::Keyword(word),
            },
        })
    }

    /// `n g R` read as a reference; any other number as itself.
    fn maybe_reference(&mut self, first: f64) -> Result<Value, GlyphError> {
        if first >= 0.0 && first.fract() == 0.0 {
            let mut ahead = self.clone();
            if let (Some(Token::Num(generation)), Some(Token::Keyword(word))) =
                (ahead.next_token()?, ahead.next_token()?)
            {
                if word == "R" && generation >= 0.0 && generation.fract() == 0.0 {
                    *self = ahead;
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    return Ok(Value::Ref(first as u32, generation as u16));
                }
            }
        }
        Ok(Value::Num(first))
    }

    /// Skip an inline image's data after its `ID` keyword: one blank,
    /// then bytes up to an `EI` standing between blanks.
    pub(crate) fn skip_inline_image(&mut self) -> Result<(), GlyphError> {
        let start = self.pos + 1;
        let mut at = start;
        while at + 2 <= self.data.len() {
            let before = at == start || is_whitespace(self.data[at - 1]);
            let after = self.data.get(at + 2).is_none_or(|b| is_delimiter(*b));
            if before && after && &self.data[at..at + 2] == b"EI" {
                self.pos = at + 2;
                return Ok(());
            }
            at += 1;
        }
        Err(self.error("an inline image with no `EI`"))
    }
}

fn hex_value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}

/// A name's bytes with `#xx` escapes resolved.
fn decode_name(raw: &[u8]) -> String {
    let mut bytes = Vec::with_capacity(raw.len());
    let mut index = 0;
    while index < raw.len() {
        if raw[index] == b'#' {
            if let (Some(high), Some(low)) = (
                raw.get(index + 1).copied().and_then(hex_value),
                raw.get(index + 2).copied().and_then(hex_value),
            ) {
                bytes.push(high << 4 | low);
                index += 3;
                continue;
            }
        }
        bytes.push(raw[index]);
        index += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(text: &str) -> Vec<Value> {
        let mut lexer = Lexer::new(text.as_bytes(), 0);
        let mut out = Vec::new();
        while let Some(value) = lexer.next_value().expect("valid syntax") {
            out.push(value);
        }
        out
    }

    #[test]
    fn references_numbers_and_operators_are_told_apart() {
        assert_eq!(
            values("12 0 R 3 4 Td -.5 (a\\(b\\)\\101) <4142 4> /A#20B"),
            vec![
                Value::Ref(12, 0),
                Value::Num(3.0),
                Value::Num(4.0),
                Value::Keyword("Td".to_string()),
                Value::Num(-0.5),
                Value::Str(b"a(b)A".to_vec()),
                Value::Str(vec![0x41, 0x42, 0x40]),
                Value::Name("A B".to_string()),
            ]
        );
    }

    #[test]
    fn a_broken_string_is_an_error_not_a_panic() {
        let mut lexer = Lexer::new(b"(never closed", 0);
        assert!(matches!(lexer.next_value(), Err(GlyphError::Syntax { .. })));
    }
}
