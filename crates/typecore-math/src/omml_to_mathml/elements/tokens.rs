//! A run's text as MathML tokens: numbers, identifiers and operators, and the
//! `mathvariant` a run's script and style name.

/// The MathML token element a stretch of run text belongs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenKind {
    /// Digits, and the decimal and group separators inside them: `<mn>`.
    Number,
    /// Letters, including the Greek and the mathematical alphabets:
    /// `<mi>`.
    Identifier,
    /// Whitespace: `<mtext>`, which is what MathML calls space-like.
    Space,
    /// Everything else, which in an equation is an operator: `<mo>`.
    Operator,
}

impl TokenKind {
    /// The MathML element name for the kind.
    pub(crate) fn element(self) -> &'static str {
        match self {
            TokenKind::Number => "mn",
            TokenKind::Identifier => "mi",
            TokenKind::Space => "mtext",
            TokenKind::Operator => "mo",
        }
    }

    fn of(ch: char) -> Self {
        if ch.is_numeric() {
            TokenKind::Number
        } else if ch.is_alphabetic() {
            TokenKind::Identifier
        } else if ch.is_whitespace() {
            TokenKind::Space
        } else {
            TokenKind::Operator
        }
    }
}

/// Split a run's text into the longest stretches that belong in one MathML
/// token element.
///
/// An OMML run carries no token classification: `<m:t>x+1</m:t>` is one
/// run, and MathML wants `<mi>x</mi><mo>+</mo><mn>1</mn>`. A decimal point
/// or a group separator between two digits stays inside the number, so
/// `3.14` is one `<mn>` rather than three tokens.
pub(crate) fn split_tokens(text: &str) -> Vec<(TokenKind, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens: Vec<(TokenKind, String)> = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        let kind = if in_number(&chars, index) {
            TokenKind::Number
        } else {
            TokenKind::of(ch)
        };
        // PowerPoint 16.113 for Mac draws the hyphen-minus a run types as
        // the minus sign, U+2212, at the width and height of a binary
        // operator (math_wrap.py, slide 1).
        let ch = if ch == '-' && kind == TokenKind::Operator {
            '\u{2212}'
        } else {
            ch
        };
        match tokens.last_mut() {
            Some((last, buffer)) if *last == kind => buffer.push(ch),
            _ => tokens.push((kind, ch.to_string())),
        }
        index += 1;
    }
    tokens
}

/// Whether the character at `index` belongs to a number: a digit, or a
/// separator with a digit on each side.
fn in_number(chars: &[char], index: usize) -> bool {
    let ch = chars[index];
    if ch.is_numeric() {
        return true;
    }
    if ch != '.' && ch != ',' {
        return false;
    }
    let before = index.checked_sub(1).and_then(|i| chars.get(i));
    let after = chars.get(index + 1);
    before.is_some_and(|c| c.is_numeric()) && after.is_some_and(|c| c.is_numeric())
}

// ---------------------------------------------------------------------------
// Run style
// ---------------------------------------------------------------------------

/// The `mathvariant` value for an OMML script and style pair.
///
/// The inverse of `mathml_to_omml::elements::make_run_style`: `m:scr`
/// names the alphabet and `m:sty` the weight and slope, and MathML joins
/// the two into one keyword.
pub(crate) fn math_variant(script: Option<&str>, style: Option<&str>) -> Option<String> {
    let bold = matches!(style, Some("b" | "bi"));
    let italic = matches!(style, Some("i" | "bi"));
    let variant = match script {
        Some("script") => {
            if bold {
                "bold-script"
            } else {
                "script"
            }
        }
        Some("fraktur") => {
            if bold {
                "bold-fraktur"
            } else {
                "fraktur"
            }
        }
        Some("double-struck") => "double-struck",
        Some("sans-serif") => match (bold, italic) {
            (true, true) => "sans-serif-bold-italic",
            (true, false) => "bold-sans-serif",
            (false, true) => "sans-serif-italic",
            (false, false) => "sans-serif",
        },
        Some("monospace") => "monospace",
        // `roman` is the serif alphabet MathML already renders by default,
        // so the weight and the slope alone decide the keyword.
        Some("roman") => plain_variant(bold, italic),
        // A run with no alphabet and no style is what MathML renders by
        // default, so it needs no keyword at all.
        None if style.is_none() => return None,
        None => plain_variant(bold, italic),
        // `m:scr` is a closed list in the schema; a document outside it
        // gets the default alphabet rather than a rejected equation.
        Some(_) => return None,
    };
    Some(variant.to_string())
}

/// The `mathvariant` keyword for the serif alphabet at a weight and slope.
fn plain_variant(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (true, true) => "bold-italic",
        (true, false) => "bold",
        (false, true) => "italic",
        (false, false) => "normal",
    }
}
