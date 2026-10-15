//! Manual line breaks and alignment points in LaTeX source.
//!
//! An equation in PowerPoint breaks by hand with `m:brk`, and the new
//! line may start under one of the operators of the first line
//! (`m:alnAt`). LaTeX writes the same two things as `\\` and `&`, but
//! only inside an environment such as `aligned`; at the top of a formula
//! the parser refuses both. This module reads them at the top, where an
//! author writing one equation in a text box means them:
//!
//! - `\\` breaks the line. A length after it (`\\[4pt]`) is read and
//!   dropped, since a break in OMML carries no extra space.
//! - `&` standing directly before an operator of the first line marks the
//!   alignment point. A later line that begins with `&` starts under that
//!   operator, as the lines of `aligned` do: `a &= b \\ &= c`.
//!
//! What stands inside a group, an environment or a `\left … \right` pair
//! is not at the top and is left to the LaTeX parser.

use std::iter::Peekable;
use std::str::CharIndices;

use crate::MathError;

/// The most lines a source may be broken into by hand.
///
/// A line costs the typesetter one pass over the row, so the count a
/// document can ask for is bounded the way the members of an automatic
/// break are; no equation holds hundreds of hand-broken lines.
pub(crate) const MAX_LINES: usize = 256;

/// How a line takes its alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    /// The line carries no `&`.
    None,
    /// The first line's `&`, at this byte offset of its text, which
    /// stands before the operator the later lines may start under.
    Mark(usize),
    /// A later line that begins with `&`: it starts under the first
    /// line's marked operator.
    Leading,
}

/// One line of the source, with its `\\` and `&` taken out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    /// The line's LaTeX.
    pub text: String,
    /// What its `&` says.
    pub align: Align,
}

/// How deep the scan is inside what is not the top of the formula.
#[derive(Default)]
struct Depth {
    groups: u32,
    environments: u32,
    delimiters: u32,
}

impl Depth {
    fn at_top(&self) -> bool {
        self.groups == 0 && self.environments == 0 && self.delimiters == 0
    }
}

/// `latex` split into its hand-broken lines: one line when it holds no
/// top-level `\\`.
///
/// # Errors
///
/// [`MathError::Latex`] for a line that is empty between two breaks, for
/// a `&` that does not stand at the start of a continued line or in the
/// first line, or for a line with two; [`MathError::Unsupported`] past
/// [`MAX_LINES`] lines.
pub(crate) fn split(latex: &str) -> Result<Vec<Line>, MathError> {
    if latex.trim().is_empty() {
        return Ok(vec![Line {
            text: latex.to_owned(),
            align: Align::None,
        }]);
    }
    let mut lines: Vec<Line> = Vec::new();
    let mut text = String::new();
    let mut align = Align::None;
    let mut depth = Depth::default();
    let mut chars = latex.char_indices().peekable();

    while let Some((_, c)) = chars.next() {
        match c {
            '\\' => match chars.peek().map(|(_, next)| *next) {
                Some('\\') => {
                    chars.next();
                    if !depth.at_top() {
                        text.push_str("\\\\");
                        continue;
                    }
                    skip_spacing_length(latex, &mut chars);
                    finish_line(&mut lines, &mut text, &mut align)?;
                }
                Some(next) if next.is_ascii_alphabetic() => {
                    let mut name = String::new();
                    while let Some((_, letter)) = chars.peek().copied() {
                        if !letter.is_ascii_alphabetic() {
                            break;
                        }
                        name.push(letter);
                        chars.next();
                    }
                    match name.as_str() {
                        "begin" => depth.environments += 1,
                        "end" => depth.environments = depth.environments.saturating_sub(1),
                        "left" => depth.delimiters += 1,
                        "right" => depth.delimiters = depth.delimiters.saturating_sub(1),
                        _ => {}
                    }
                    text.push('\\');
                    text.push_str(&name);
                }
                Some(next) => {
                    // An escaped character: `\{`, `\&`, `\%`, `\,`.
                    chars.next();
                    text.push('\\');
                    text.push(next);
                }
                None => text.push('\\'),
            },
            '{' => {
                depth.groups += 1;
                text.push(c);
            }
            '}' => {
                depth.groups = depth.groups.saturating_sub(1);
                text.push(c);
            }
            '%' => {
                // A comment runs to the end of its line and holds no
                // break or alignment point.
                text.push(c);
                for (_, rest) in chars.by_ref() {
                    text.push(rest);
                    if rest == '\n' {
                        break;
                    }
                }
            }
            '&' if depth.at_top() => {
                if align != Align::None {
                    return Err(MathError::Latex(
                        "a line holds one `&`, the point it is aligned at".to_owned(),
                    ));
                }
                let first_line = lines.is_empty();
                let leading = text.trim().is_empty();
                align = if first_line {
                    Align::Mark(text.len())
                } else if leading {
                    Align::Leading
                } else {
                    return Err(MathError::Latex(
                        "a continued line is aligned by an `&` at its start".to_owned(),
                    ));
                };
            }
            _ => text.push(c),
        }
    }

    // A break at the very end ends the last line and starts none.
    if !text.trim().is_empty() {
        finish_line(&mut lines, &mut text, &mut align)?;
    } else if align != Align::None {
        return Err(MathError::Latex(
            "an `&` ends a line with nothing after it to align".to_owned(),
        ));
    }
    Ok(lines)
}

/// Close the line being read, refusing an empty one and a source of too
/// many lines.
fn finish_line(
    lines: &mut Vec<Line>,
    text: &mut String,
    align: &mut Align,
) -> Result<(), MathError> {
    if text.trim().is_empty() {
        let reason = if lines.is_empty() {
            "an equation does not start with a `\\\\` break"
        } else {
            "a line between two `\\\\` breaks is empty"
        };
        return Err(MathError::Latex(reason.to_owned()));
    }
    if lines.len() >= MAX_LINES {
        return Err(MathError::Unsupported(format!(
            "an equation is broken into at most {MAX_LINES} lines by hand"
        )));
    }
    lines.push(Line {
        text: std::mem::take(text),
        align: std::mem::replace(align, Align::None),
    });
    Ok(())
}

/// Skip the `[4pt]` that may follow a `\\`, when it is a length.
fn skip_spacing_length(latex: &str, chars: &mut Peekable<CharIndices<'_>>) {
    let Some((start, '[')) = chars.peek().copied() else {
        return;
    };
    let rest = &latex[start + 1..];
    let Some(end) = rest.find(']') else {
        return;
    };
    if !is_length(&rest[..end]) {
        return;
    }
    // The bracket, its content and the closing bracket.
    let stop = start + 1 + end + 1;
    while chars.peek().is_some_and(|(at, _)| *at < stop) {
        chars.next();
    }
}

/// Whether `text` is a TeX length: a number and a unit.
fn is_length(text: &str) -> bool {
    const UNITS: [&str; 11] = [
        "pt", "em", "ex", "mm", "cm", "in", "bp", "pc", "sp", "mu", "dd",
    ];
    let text = text.trim();
    let number_end = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(number_end);
    number.chars().any(|c| c.is_ascii_digit()) && UNITS.contains(&unit.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(latex: &str) -> Vec<String> {
        split(latex)
            .expect("splits")
            .into_iter()
            .map(|line| line.text.trim().to_owned())
            .collect()
    }

    #[test]
    fn a_source_with_no_break_is_one_line() {
        let lines = split(r"a + \frac{b}{c}").expect("splits");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, r"a + \frac{b}{c}");
        assert_eq!(lines[0].align, Align::None);
    }

    #[test]
    fn a_top_level_break_splits_the_source() {
        assert_eq!(texts(r"a + b \\ + c \\ + d"), ["a + b", "+ c", "+ d"]);
    }

    #[test]
    fn a_break_inside_a_group_an_environment_or_a_delimiter_pair_is_left_alone() {
        for source in [
            r"{a \\ b}",
            r"\begin{aligned} a \\ b \end{aligned}",
            r"\left( a \\ b \right)",
        ] {
            assert_eq!(texts(source).len(), 1, "{source}");
        }
    }

    #[test]
    fn an_escaped_character_is_not_a_break_or_an_alignment_point() {
        assert_eq!(texts(r"a \& b \{ c"), [r"a \& b \{ c"]);
    }

    #[test]
    fn a_comment_holds_no_break() {
        assert_eq!(texts("a % x \\\\ y\n + b").len(), 1);
    }

    #[test]
    fn a_spacing_length_after_a_break_is_dropped() {
        assert_eq!(texts(r"a \\[4pt] + b"), ["a", "+ b"]);
        // A bracket that is not a length is the next line's own text.
        assert_eq!(texts(r"a \\[x] + b"), ["a", "[x] + b"]);
    }

    #[test]
    fn a_break_at_the_end_starts_no_line() {
        assert_eq!(texts(r"a + b \\"), ["a + b"]);
    }

    #[test]
    fn an_empty_line_between_breaks_is_refused() {
        assert!(matches!(split(r"a \\ \\ b"), Err(MathError::Latex(_))));
        assert!(matches!(split(r"\\ a"), Err(MathError::Latex(_))));
    }

    #[test]
    fn an_ampersand_marks_the_first_line_and_leads_a_later_one() {
        let lines = split(r"a &= b \\ &= c").expect("splits");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].align, Align::Mark(2));
        assert_eq!(&lines[0].text[..2], "a ");
        assert_eq!(lines[1].align, Align::Leading);
        assert_eq!(lines[1].text.trim(), "= c");
    }

    #[test]
    fn an_ampersand_in_the_middle_of_a_continued_line_is_refused() {
        assert!(matches!(
            split(r"a &= b \\ c &= d"),
            Err(MathError::Latex(_))
        ));
        assert!(matches!(split(r"a & = & b"), Err(MathError::Latex(_))));
    }

    #[test]
    fn the_work_of_a_split_is_bounded_by_its_line_count() {
        let at_limit = vec!["a"; MAX_LINES].join(r" \\ ");
        assert_eq!(split(&at_limit).expect("splits").len(), MAX_LINES);
        let past = vec!["a"; MAX_LINES + 1].join(r" \\ ");
        assert!(matches!(split(&past), Err(MathError::Unsupported(_))));
    }
}
