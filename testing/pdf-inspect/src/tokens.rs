//! PDF syntax split into tokens, and the readers of a dictionary built
//! on it.

/// One token of a content stream or a dictionary.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    /// A number.
    Num(f64),
    /// A hexadecimal string, decoded to its bytes.
    Hex(Vec<u8>),
    /// A literal string, its escapes resolved.
    Literal(Vec<u8>),
    /// A name, without its slash.
    Name(String),
    /// `[`.
    ArrayStart,
    /// `]`.
    ArrayEnd,
    /// `<<`.
    DictStart,
    /// `>>`.
    DictEnd,
    /// An operator or keyword.
    Op(String),
}

/// Split PDF syntax into tokens. Enough of the grammar for the streams
/// and dictionaries this crate writes.
#[allow(clippy::too_many_lines)]
pub fn tokens(data: &[u8]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let byte = data[i];
        match byte {
            b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0' => i += 1,
            b'[' => {
                out.push(Token::ArrayStart);
                i += 1;
            }
            b']' => {
                out.push(Token::ArrayEnd);
                i += 1;
            }
            b'<' if data.get(i + 1) == Some(&b'<') => {
                out.push(Token::DictStart);
                i += 2;
            }
            b'>' if data.get(i + 1) == Some(&b'>') => {
                out.push(Token::DictEnd);
                i += 2;
            }
            b'<' => {
                let end = i + 1 + data[i + 1..].iter().position(|b| *b == b'>').expect("a >");
                let digits: Vec<u8> = data[i + 1..end]
                    .iter()
                    .copied()
                    .filter(u8::is_ascii_hexdigit)
                    .collect();
                let mut bytes = Vec::with_capacity(digits.len() / 2);
                for pair in digits.chunks(2) {
                    let text = String::from_utf8_lossy(pair).into_owned();
                    let value = u8::from_str_radix(&text, 16).expect("a hex byte");
                    bytes.push(if pair.len() == 2 { value } else { value << 4 });
                }
                out.push(Token::Hex(bytes));
                i = end + 1;
            }
            b'(' => {
                let mut depth = 1;
                let mut bytes = Vec::new();
                i += 1;
                while i < data.len() && depth > 0 {
                    match data[i] {
                        b'\\' => {
                            // The escapes a literal string carries: the
                            // named ones, a line continuation, and up to
                            // three octal digits for anything else.
                            match data.get(i + 1) {
                                Some(b'n') => bytes.push(b'\n'),
                                Some(b'r') => bytes.push(b'\r'),
                                Some(b't') => bytes.push(b'\t'),
                                Some(b'b') => bytes.push(0x08),
                                Some(b'f') => bytes.push(0x0c),
                                Some(b'\n' | b'\r') => {}
                                Some(digit @ b'0'..=b'7') => {
                                    let mut value = u32::from(*digit - b'0');
                                    let mut taken = 1;
                                    while taken < 3 {
                                        match data.get(i + 1 + taken) {
                                            Some(next @ b'0'..=b'7') => {
                                                value = value * 8 + u32::from(*next - b'0');
                                                taken += 1;
                                            }
                                            _ => break,
                                        }
                                    }
                                    bytes.push(value as u8);
                                    i += taken - 1;
                                }
                                Some(other) => bytes.push(*other),
                                None => {}
                            }
                            i += 2;
                        }
                        b'(' => {
                            depth += 1;
                            bytes.push(b'(');
                            i += 1;
                        }
                        b')' => {
                            depth -= 1;
                            if depth > 0 {
                                bytes.push(b')');
                            }
                            i += 1;
                        }
                        other => {
                            bytes.push(other);
                            i += 1;
                        }
                    }
                }
                out.push(Token::Literal(bytes));
            }
            b'/' => {
                let end = i
                    + 1
                    + data[i + 1..]
                        .iter()
                        .position(|b| is_delimiter(*b))
                        .unwrap_or(data.len() - i - 1);
                out.push(Token::Name(
                    String::from_utf8_lossy(&data[i + 1..end]).into_owned(),
                ));
                i = end;
            }
            b'+' | b'-' | b'.' | b'0'..=b'9' => {
                let end = i + data[i..]
                    .iter()
                    .position(|b| is_delimiter(*b))
                    .unwrap_or(data.len() - i);
                let text = String::from_utf8_lossy(&data[i..end]).into_owned();
                out.push(Token::Num(text.parse().expect("a number")));
                i = end;
            }
            _ => {
                let end = i + data[i..]
                    .iter()
                    .position(|b| is_delimiter(*b))
                    .unwrap_or(data.len() - i);
                out.push(Token::Op(
                    String::from_utf8_lossy(&data[i..end]).into_owned(),
                ));
                i = end;
            }
        }
    }
    out
}

fn is_delimiter(byte: u8) -> bool {
    matches!(
        byte,
        b' ' | b'\n'
            | b'\r'
            | b'\t'
            | b'\x0c'
            | b'\0'
            | b'['
            | b']'
            | b'<'
            | b'>'
            | b'('
            | b')'
            | b'/'
            | b'%'
            | b'{'
            | b'}'
    )
}

/// The numbers of the array under `/key`, with nesting flattened.
pub fn numbers_after(dict: &str, key: &str) -> Vec<f64> {
    let tokens = tokens(dict.as_bytes());
    let Some(at) = tokens
        .iter()
        .position(|token| *token == Token::Name(key.to_string()))
    else {
        return Vec::new();
    };
    let mut depth = 0;
    let mut out = Vec::new();
    for token in &tokens[at + 1..] {
        match token {
            Token::ArrayStart => depth += 1,
            Token::ArrayEnd => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Token::Num(value) => out.push(*value),
            _ => break,
        }
    }
    out
}

/// The object number of the indirect reference under `/key`.
pub fn ref_after(dict: &str, key: &str) -> Option<i32> {
    let tokens = tokens(dict.as_bytes());
    let at = tokens
        .iter()
        .position(|token| *token == Token::Name(key.to_string()))?;
    match (tokens.get(at + 1), tokens.get(at + 3)) {
        (Some(Token::Num(number)), Some(Token::Op(op))) if op == "R" => Some(*number as i32),
        _ => None,
    }
}

/// The PDF text string under `/key`: bare ASCII in a literal string, or
/// UTF-16BE behind a byte order mark.
pub fn text_after(dict: &str, key: &str) -> Option<String> {
    let tokens = tokens(dict.as_bytes());
    let at = tokens
        .iter()
        .position(|token| *token == Token::Name(key.to_string()))?;
    match tokens.get(at + 1)? {
        Token::Literal(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        Token::Hex(bytes) => {
            if bytes.starts_with(&[0xFE, 0xFF]) {
                let units: Vec<u16> = bytes[2..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                    .collect();
                Some(String::from_utf16_lossy(&units))
            } else {
                Some(String::from_utf8_lossy(bytes).into_owned())
            }
        }
        _ => None,
    }
}

/// Whether the dictionary states `/key /value`, read through the
/// tokenizer so the spacing the writer happens to use does not matter.
pub fn names(dict: &str, key: &str, value: &str) -> bool {
    let tokens = tokens(dict.as_bytes());
    tokens.windows(2).any(|window| {
        matches!(
            window,
            [Token::Name(found_key), Token::Name(found_value)]
                if found_key == key && found_value == value
        )
    })
}

/// The items of the array under `/key`, with the nesting flattened: the
/// `/W` and `/W2` arrays both hold one-element or three-element arrays
/// after each CID.
pub fn array_after(dict: &str, key: &str) -> Vec<Token> {
    let tokens = tokens(dict.as_bytes());
    let at = tokens
        .iter()
        .position(|token| *token == Token::Name(key.to_string()))
        .unwrap_or_else(|| panic!("no /{key} in {dict}"));
    let mut depth = 0;
    let mut out = Vec::new();
    for token in &tokens[at + 1..] {
        match token {
            Token::ArrayStart => depth += 1,
            Token::ArrayEnd => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Token::Num(value) => out.push(Token::Num(*value)),
            _ => break,
        }
    }
    out
}

/// A PDF text string: UTF-16BE behind a byte order mark, or bare ASCII.
pub fn utf16be(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}
