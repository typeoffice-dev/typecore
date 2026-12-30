//! A code cut into its sections and their tokens.

use super::FormatError;
use super::brackets::{Bracket, bracket};

/// The most sections a code has: for the numbers above zero, below zero and zero, and for text.
const SECTIONS: usize = 4;

/// The most characters of a code.
const CHARACTERS: usize = 255;

/// The room a code has for its text and the parts of a date. A character takes [`BARE`] of it, one in quotes [`QUOTED`],
/// each pair of quotes [`QUOTED`] too, and a run of letters [`PART`]: PowerPoint 16.114 for Mac takes 120 characters in quotes, 80
/// without and five dates in a row, and writes a number by `General` where a code holds 150, 84 or ten.
const TEXT_ROOM: usize = 250;
const BARE: usize = 3;
const QUOTED: usize = 2;
const PART: usize = 9;

/// A place for a digit, by what it writes where the number has none there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// `0`: a zero.
    Zero,
    /// `#`: nothing.
    Hash,
    /// `?`: a blank.
    Blank,
}

/// A part of a date or a time, named by a run of one letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Letter {
    Year,
    /// `m`, which stands for minutes beside an hour or a second.
    Month,
    Day,
    Hour,
    Second,
    /// `aaa` and longer.
    Weekday,
    /// `e`: the year of an era.
    EraYear,
    /// `g`: the era.
    Era,
    /// `b`: the year of the Buddhist era.
    Buddhist,
}

/// The half of a day `AM/PM` writes: its two words as the code spells them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Halves {
    pub(super) before_noon: String,
    pub(super) after_noon: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Token {
    /// Characters that stand for themselves, and the blank a `_x` leaves.
    Text(String),
    /// A bare digit from `1` to `9`: text, or a part of the number a fraction is written over.
    Digit(char),
    Place(Place),
    Point,
    Comma,
    Colon,
    Slash,
    Percent,
    /// `E+` or `E-`: the powers of ten, whether a sign stands before those that are not negative.
    Exponent {
        signed: bool,
    },
    General,
    /// `@`: the text of a cell.
    Words,
    /// A run of so many of a letter.
    Letters(Letter, usize),
    Halves(Halves),
    /// `b1` and `b2`: the days after it in the Gregorian or the Hijri calendar.
    Hijri(bool),
    Bracket(Bracket),
}

/// The words of `AM/PM` a code may hold, those of Chinese among them.
const HALVES: [(&str, &str); 3] = [
    ("AM", "PM"),
    ("A", "P"),
    ("\u{4E0A}\u{5348}", "\u{4E0B}\u{5348}"),
];

/// How the letters for years and eras, `b`, `e` and `g`, and `n` are read outside quotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reserved {
    Read,
    Text,
}

/// The tokens of each section of `code`.
pub(super) fn sections(code: &str, reserved: Reserved) -> Result<Vec<Vec<Token>>, FormatError> {
    if code.chars().count() > CHARACTERS {
        return Err(FormatError(format!(
            "a format has at most {CHARACTERS} characters"
        )));
    }
    let mut out = vec![Vec::new()];
    let mut room = TEXT_ROOM;
    let mut rest = code;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        if c == ';' {
            out.push(Vec::new());
            if out.len() > SECTIONS {
                return Err(FormatError(format!(
                    "`{code}`: a format has at most four sections"
                )));
            }
            rest = after;
            continue;
        }
        let (token, left) = token(c, rest, after, reserved)?;
        let taken = match &token {
            Some(Token::Text(text)) if c == '"' => QUOTED + QUOTED * text.chars().count(),
            Some(Token::Text(text)) => BARE * text.chars().count(),
            Some(Token::Slash) => BARE,
            Some(Token::Letters(..)) => PART,
            _ => 0,
        };
        room = room.checked_sub(taken).ok_or_else(|| {
            FormatError(format!(
                "`{code}`: a format holds no more than 124 characters of text"
            ))
        })?;
        if let (Some(token), Some(section)) = (token, out.last_mut()) {
            push(section, token);
        }
        rest = left;
    }
    Ok(out)
}

/// Adds `token` to `section`, one text with the text before it.
fn push(section: &mut Vec<Token>, token: Token) {
    if let (Some(Token::Text(before)), Token::Text(text)) = (section.last_mut(), &token) {
        before.push_str(text);
    } else {
        section.push(token);
    }
}

/// The token `rest` starts with, its first character `c` and what stands `after` that, and the rest behind the
/// token. `*x`, which fills a cell with its character, is none: nothing drawn is a cell.
fn token<'a>(
    c: char,
    rest: &'a str,
    after: &'a str,
    reserved: Reserved,
) -> Result<(Option<Token>, &'a str), FormatError> {
    let single = |token| Ok((Some(token), after));
    match c {
        '"' => {
            let (text, left) = after
                .split_once('"')
                .ok_or_else(|| FormatError(format!("`{rest}`: a quote is not closed")))?;
            Ok((
                (!text.is_empty()).then(|| Token::Text(text.to_owned())),
                left,
            ))
        }
        '\\' | '_' | '*' => {
            let next = after
                .chars()
                .next()
                .ok_or_else(|| FormatError(format!("`{c}` ends the format")))?;
            let token = match c {
                '\\' => Some(Token::Text(next.to_string())),
                '_' => Some(Token::Text(" ".to_owned())),
                _ => None,
            };
            Ok((token, &after[next.len_utf8()..]))
        }
        '[' => {
            let (inside, left) = after
                .split_once(']')
                .ok_or_else(|| FormatError(format!("`{rest}`: a bracket is not closed")))?;
            Ok((Some(Token::Bracket(bracket(inside)?)), left))
        }
        '0' => single(Token::Place(Place::Zero)),
        '#' => single(Token::Place(Place::Hash)),
        '?' => single(Token::Place(Place::Blank)),
        '.' => single(Token::Point),
        ',' => single(Token::Comma),
        ':' => single(Token::Colon),
        '/' => single(Token::Slash),
        '%' => single(Token::Percent),
        '@' => single(Token::Words),
        '1'..='9' => single(Token::Digit(c)),
        'E' => match after.chars().next() {
            Some(sign @ ('+' | '-')) => {
                let signed = sign == '+';
                Ok((Some(Token::Exponent { signed }), &after[1..]))
            }
            _ if reserved == Reserved::Text => single(Token::Text("E".to_owned())),
            _ => Err(FormatError(
                "`E` without a sign writes no power of ten".to_owned(),
            )),
        },
        _ => word(c, rest, after, reserved),
    }
}

/// The token of a letter, or of a character that stands for itself.
fn word<'a>(
    c: char,
    rest: &'a str,
    after: &'a str,
    reserved: Reserved,
) -> Result<(Option<Token>, &'a str), FormatError> {
    if let Some(left) = without_prefix(rest, "general") {
        return Ok((Some(Token::General), left));
    }
    for (before_noon, after_noon) in HALVES {
        let (first, second) = (before_noon.len(), after_noon.len());
        let left = without_prefix(rest, before_noon)
            .and_then(|left| left.strip_prefix('/'))
            .and_then(|left| without_prefix(left, after_noon));
        if let Some(left) = left {
            let halves = Halves {
                before_noon: rest[..first].to_owned(),
                after_noon: rest[first + 1..=first + second].to_owned(),
            };
            return Ok((Some(Token::Halves(halves)), left));
        }
    }
    let run = rest.chars().take_while(|x| x.eq_ignore_ascii_case(&c));
    let run = run.count();
    let letter = match c.to_ascii_lowercase() {
        'y' => Letter::Year,
        'm' => Letter::Month,
        'd' => Letter::Day,
        'h' => Letter::Hour,
        's' => Letter::Second,
        'a' if run >= 3 => Letter::Weekday,
        'b' | 'e' | 'g' | 'n' if reserved == Reserved::Text => {
            return Ok((Some(Token::Text(c.to_string())), after));
        }
        'e' => Letter::EraYear,
        'g' => Letter::Era,
        'b' if after.starts_with(['1', '2']) => {
            let hijri = after.starts_with('2');
            return Ok((Some(Token::Hijri(hijri)), &after[1..]));
        }
        'b' => Letter::Buddhist,
        _ if is_reserved(c) => {
            return Err(FormatError(format!(
                "`{c}` is a letter of formats: text that holds it stands in quotes"
            )));
        }
        _ => return Ok((Some(Token::Text(c.to_string())), after)),
    };
    Ok((Some(Token::Letters(letter, run)), &rest[run..]))
}

/// `text` behind `prefix`, in capitals or not.
fn without_prefix<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let start = text.get(..prefix.len())?;
    start
        .eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

/// Whether a code cannot hold `c` outside quotes: `n`, and the letters a code reads (`b`, `d`, `e`, `g`, `h`, `m`,
/// `n`, `s` and `y`) with an accent or in full width.
fn is_reserved(c: char) -> bool {
    matches!(c,
        'n' | 'N' | 'È'..='Ë' | 'è'..='ë' | 'Ñ' | 'ñ' | 'Ý' | 'ý' | 'ÿ'
        | 'Ď'..='ħ' | 'Ń'..='ň' | 'Ś'..='š' | 'Ŷ'..='Ÿ' | 'Ș' | 'ș'
        | 'Ｂ' | 'Ｄ' | 'Ｅ' | 'Ｇ' | 'Ｈ' | 'Ｍ' | 'Ｎ' | 'Ｓ' | 'Ｙ'
        | 'ｂ' | 'ｄ' | 'ｅ' | 'ｇ' | 'ｈ' | 'ｍ' | 'ｎ' | 'ｓ' | 'ｙ')
}
