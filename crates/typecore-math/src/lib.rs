// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.

//! LaTeX and MathML to Office Math (OMML) converter for PowerPoint decks.
//!
//! Two entry points, one pipeline:
//!
//! - [`latex_to_omml`] parses LaTeX with `pulldown-latex`, renders it to
//!   MathML Core, and hands that to the second step.
//! - [`mathml_to_omml()`] parses a `<math>` tree, builds the OMML element
//!   tree, serialises it, and post-processes the result the way PowerPoint
//!   expects: Cambria Math on every run, `<m:ctrlPr>` in every structural
//!   property block, and an `<m:oMathPara>` wrapper.
//!
//! Both return the `<m:oMathPara>` element: what a parsed deck holds in
//! `RunProperties::math` and what a writer puts inside `<a14:m>`.
//! [`wrap_a14`] adds that outer element for a fragment that goes straight
//! into a DrawingML `<a:p>`.
//!
//! The output is deterministic: the same input produces the same bytes on
//! every call.
//!
//! [`omml_to_mathml()`] runs the pipeline backwards, which is what
//! [`typeset`] needs: a parsed deck holds an equation as OMML, and the
//! layout engine reads MathML.
//!
//! The MathML operator dictionary the converter consults is public as
//! [`op_dict`].

#![deny(missing_docs)]

mod latex_breaks;
mod mathml_to_omml;
mod omml_to_mathml;
mod postprocess;
pub mod typeset;

use std::convert::Infallible;
use std::fmt::Write;

use pulldown_latex::mathml::write_mathml;
use pulldown_latex::{Event, Parser, RenderConfig, Storage};
use quick_xml::Error as QuickXmlError;
use roxmltree::{Document, Node};
use thiserror::Error;

pub use mathml_to_omml::op_dict;
pub use omml_to_mathml::Justification;

/// Errors a LaTeX or MathML to OMML conversion can report.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MathError {
    /// The LaTeX source could not be parsed or rendered to MathML.
    #[error("LaTeX error: {0}")]
    Latex(String),
    /// The MathML tree is malformed: a wrong child count, an element
    /// outside the parent it belongs to, or an unclosed root.
    #[error("MathML structure error: {0}")]
    MathMl(String),
    /// The input XML was malformed or could not be decoded.
    #[error("XML error: {0}")]
    Xml(String),
    /// The input uses a construct the converter does not handle, such as an
    /// entity reference outside the MathML set it knows.
    #[error("unsupported: {0}")]
    Unsupported(String),
    /// The face the typesetter draws with could not be read. The face is
    /// carried in this crate, so this does not depend on the caller's
    /// input; the crate's own tests rule it out.
    #[error("math font error: {0}")]
    Font(String),
    /// A displayed equation broken by hand past what PowerPoint lays out: PowerPoint draws
    /// nothing for it, neither the equation nor its fallback.
    #[error("past the hand-broken equation limit: {0}")]
    PastLimit(String),
}

impl From<QuickXmlError> for MathError {
    fn from(e: QuickXmlError) -> Self {
        MathError::Xml(e.to_string())
    }
}

/// Convert a LaTeX equation string to PowerPoint-ready OMML XML.
///
/// Returns the `<m:oMathPara>` element, declaring the `m` namespace: the
/// form a parsed deck keeps in `RunProperties::math`. [`wrap_a14`] puts it
/// inside the `<a14:m>` a `<a:p>` paragraph holds it in.
///
/// A `\\` at the top of the formula breaks the line by hand: the next
/// line opens with an `m:brk` in the properties of its first run. An `&`
/// before an operator of the first line, with a later line that begins
/// with `&`, starts that line under the operator (`m:alnAt`), as the
/// lines of an `aligned` environment line up. What stands inside a
/// group, an environment or a `\left ... \right` pair is left to the
/// LaTeX parser.
///
/// # Errors
///
/// [`MathError::Latex`] when `pulldown-latex` rejects the source, or when
/// a `\\` or `&` stands where no line can be broken or aligned there;
/// [`MathError::Unsupported`] for a source broken into more than 256
/// lines; [`MathError::PastLimit`] for one broken past what PowerPoint
/// draws (more than 100 breaks, or 200 operators with a break), which it
/// would show as nothing; and the errors of [`mathml_to_omml()`] for the
/// MathML it produced.
pub fn latex_to_omml(latex: &str) -> Result<String, MathError> {
    let mathml = latex_to_mathml(latex)?;
    let omml = mathml_to_omml(&mathml)?;
    typeset::hand_broken_limit(&omml_to_mathml(&omml)?)?;
    Ok(omml)
}

/// Convert a MathML string to PowerPoint-ready OMML XML.
///
/// The input is a `<math>` element, with or without a namespace prefix.
/// Returns the `<m:oMathPara>` element, as [`latex_to_omml`] does.
pub fn mathml_to_omml(mathml: &str) -> Result<String, MathError> {
    let omml = mathml_to_omml::convert(mathml)?;
    postprocess::postprocess_omml(&omml)
}

/// Convert a PowerPoint OMML equation back to MathML Core.
///
/// The inverse of [`mathml_to_omml()`]. The input is an `<m:oMathPara>`,
/// an `<m:oMath>`, or a bare OMML fragment, with or without the `m`
/// prefix; the output is a `<math>` element. This is the front end of
/// [`typeset`], which draws an equation a parsed deck holds as OMML.
///
/// # Errors
///
/// [`MathError::Xml`] when the input is not well-formed,
/// [`MathError::MathMl`] when an element stands outside the parent it
/// belongs to, and [`MathError::Unsupported`] for an `m:` element the
/// converter does not know.
pub fn omml_to_mathml(omml: &str) -> Result<String, MathError> {
    omml_to_mathml::convert(omml)
}

/// The OMML `omml` set in text (inline) style rather than display style.
///
/// PowerPoint 16.113 for Mac sets an `m:oMath` in display style when it
/// is alone in its paragraph and in text style as soon as the paragraph
/// holds any text run beside it, a single space included: the fraction
/// drops to script size, n-ary limits move beside the operator and the
/// operator takes its small form. Two equations sharing a paragraph with
/// nothing else stay in display style. A caller that knows the paragraph
/// passes the equation through this before typesetting it; the result
/// carries an `m:mathPr` whose `m:dispDef` is off, which is how OMML says
/// an equation takes the inline defaults. An `m:oMathPara` stays a display
/// paragraph whatever this says.
#[must_use]
pub fn inline_omml(omml: &str) -> String {
    format!("{INLINE_DEFAULTS}{omml}")
}

/// What [`inline_omml`] puts ahead of an equation.
const INLINE_DEFAULTS: &str = "<m:mathPr><m:dispDef m:val=\"0\"/></m:mathPr>";

/// How the `m:oMathPara` of `omml` justifies its equations, or `None`
/// when it states no `m:jc`. PowerPoint 16.113 for Mac places a paragraph
/// holding only equations by this rather than by the `<a:pPr @algn>` of
/// the DrawingML paragraph: `left` and `right` put the equation against
/// that edge of the text box in a centred paragraph (math.pptx slide 14).
#[must_use]
pub fn paragraph_justification(omml: &str) -> Option<Justification> {
    omml_to_mathml::paragraph_justification(omml)
}

/// Whether PowerPoint draws the equation `omml` at all.
///
/// An `<a14:m>` that carries an `m:mathPr`, the document defaults Word
/// keeps in its settings part, draws nothing in PowerPoint 16.113 for
/// Mac: neither the equation nor the paragraph's `mc:Fallback` text
/// (math-settings.pptx, slides 1 to 4, every variant that states one).
#[must_use]
///
/// The `m:mathPr` [`inline_omml`] writes ahead of the markup is this
/// crate's own and is not counted, so the answer is the same before and
/// after an equation is set inline.
pub fn drawn_by_powerpoint(omml: &str) -> bool {
    let mut deck = omml;
    while let Some(rest) = deck.strip_prefix(INLINE_DEFAULTS) {
        deck = rest;
    }
    !omml_to_mathml::holds_document_defaults(deck)
}

/// Wrap an `<m:oMathPara>` (or `<m:oMath>`) element in `<a14:m>`, the
/// element a `<a:p>` paragraph holds an equation in. The `a14` prefix is
/// the PowerPoint 2010 drawing extension namespace
/// (`http://schemas.microsoft.com/office/drawing/2010/main`), which the
/// slide part must declare.
#[must_use]
pub fn wrap_a14(omml: &str) -> String {
    format!("<a14:m>{omml}</a14:m>")
}

/// Render LaTeX to MathML Core, breaking it into lines at the `\\` of its
/// top level ([`latex_breaks`]). A parse error stops the conversion
/// instead of being rendered as an `<merror>` element, which is what the
/// writer would do on its own.
fn latex_to_mathml(latex: &str) -> Result<String, MathError> {
    let lines = latex_breaks::split(latex)?;
    match lines.as_slice() {
        [only] => line_to_mathml(&only.text),
        _ => broken_lines_to_mathml(&lines),
    }
}

/// One line of LaTeX as a `<math>` element.
fn line_to_mathml(latex: &str) -> Result<String, MathError> {
    let storage = Storage::new();
    let events = Parser::new(latex, &storage)
        .collect::<Result<Vec<Event<'_>>, _>>()
        .map_err(|e| MathError::Latex(e.to_string()))?;
    let mut mathml = Vec::with_capacity(latex.len() * 8);
    write_mathml(
        &mut mathml,
        events.into_iter().map(Ok::<_, Infallible>),
        RenderConfig::default(),
    )
    .map_err(|e| MathError::Latex(e.to_string()))?;
    let mathml = String::from_utf8(mathml).map_err(|e| MathError::Latex(e.to_string()))?;
    Ok(escape_bare_ampersands(&mathml))
}

/// `mathml` with each `&` that does not begin a character reference
/// written as `&amp;`.
///
/// `pulldown-latex` writes the character of `\&` into an `<mo>` as it is,
/// which is not well-formed XML, and the same goes for any other `&` it
/// passes through; a reference it did write (`&lt;`, `&#x2212;`) is left
/// alone.
fn escape_bare_ampersands(mathml: &str) -> String {
    let mut out = String::with_capacity(mathml.len());
    let mut rest = mathml;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 1..];
        let reference = tail.find(';').is_some_and(|end| {
            end > 0
                && end <= 10
                && tail[..end]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '#')
        });
        out.push_str(if reference { "&" } else { "&amp;" });
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// A line that continues an equation, as a `<math>` element.
///
/// A formula's first atom has nothing to its left, so a `+` or a `-` that
/// opens it reads as a sign, an identifier among the letters, and is set
/// without the space an operator takes. The continued line of an equation
/// opens with its operator as a binary one, so the line is read after an
/// empty group, which is an ordinary atom the operator follows, and the
/// group is taken out of the result.
fn continued_line_to_mathml(latex: &str) -> Result<String, MathError> {
    const EMPTY_GROUP: &str = "<mrow></mrow>";
    let mathml = line_to_mathml(&format!("{{}}{latex}"))?;
    let (open, inner) = math_element_parts(&mathml)?;
    let rest = inner.strip_prefix(EMPTY_GROUP).unwrap_or(inner);
    Ok(format!("{open}{rest}</math>"))
}

/// The lines of a hand-broken equation as one `<math>` element, with an
/// `<mspace linebreak="newline"/>` between them, the MathML spelling of
/// an OMML `m:brk`. A line that began with `&` carries the number of the
/// first line's marked operator in `data-alnat`, the `m:alnAt` of its
/// break.
fn broken_lines_to_mathml(lines: &[latex_breaks::Line]) -> Result<String, MathError> {
    let rendered = lines
        .iter()
        .enumerate()
        .map(|(k, line)| {
            if k == 0 {
                line_to_mathml(&line.text)
            } else {
                continued_line_to_mathml(&line.text)
            }
        })
        .collect::<Result<Vec<String>, MathError>>()?;
    let aligned_at = if lines
        .iter()
        .any(|line| line.align == latex_breaks::Align::Leading)
    {
        Some(marked_operator(&lines[0])?)
    } else {
        None
    };
    // PowerPoint 16.113 for Mac honours a break only where the next line
    // opens with an operator (SlideGlance 1's `SlideGlance/slideglance:testing/corpus/probes/math_wrap.py`,
    // slide 9); one before a letter or a structure draws on one line.
    for (line, mathml) in lines.iter().zip(&rendered).skip(1) {
        if row_children(mathml)?.first().map(String::as_str) != Some("mo") {
            return Err(MathError::Latex(format!(
                "a line broken by hand opens with an operator such as `+` or `=`, \
                 which is where PowerPoint breaks; `{}` does not",
                line.text.trim()
            )));
        }
    }
    let mut out = String::new();
    for (k, (line, mathml)) in lines.iter().zip(&rendered).enumerate() {
        let (open, inner) = math_element_parts(mathml)?;
        if k == 0 {
            out.push_str(&open);
        } else {
            out.push_str("<mspace linebreak=\"newline\"");
            if let (latex_breaks::Align::Leading, Some(point)) = (line.align, aligned_at) {
                // Writing into a String cannot fail; the result is discarded.
                let _ = write!(out, " data-alnat=\"{point}\"");
            }
            out.push_str("/>");
        }
        out.push_str(inner);
    }
    out.push_str("</math>");
    Ok(out)
}

/// The number, among the operators of the first line, of the one its `&`
/// stands before: what a later line's `m:alnAt` names.
///
/// The count is of the operators that stand directly in the line's row,
/// which is what the typesetter lists for a line to start under; one in a
/// group, a fraction or a fence is inside another element and not
/// counted.
fn marked_operator(first: &latex_breaks::Line) -> Result<u16, MathError> {
    let latex_breaks::Align::Mark(at) = first.align else {
        return Err(MathError::Latex(
            "a line that starts with `&` aligns under an operator of the first line, \
             which needs an `&` before that operator"
                .to_owned(),
        ));
    };
    let (before, after) = first.text.split_at(at);
    let before = row_children(&line_to_mathml(before)?)?;
    let after = row_children(&continued_line_to_mathml(after)?)?;
    if after.first().map(String::as_str) != Some("mo") {
        return Err(MathError::Latex(
            "the `&` of the first line stands before an operator, which is what a later \
             line starts under"
                .to_owned(),
        ));
    }
    let preceding = before.iter().filter(|name| name.as_str() == "mo").count();
    u16::try_from(preceding + 1)
        .ok()
        .filter(|point| *point <= 255)
        .ok_or_else(|| {
            MathError::Unsupported(
                "an alignment point is one of the first 255 operators".to_owned(),
            )
        })
}

/// The element names of the children of the `<math>` in `mathml`: the
/// row an equation's line is, with nothing taken out of its groups.
fn row_children(mathml: &str) -> Result<Vec<String>, MathError> {
    let document = Document::parse(mathml).map_err(|e| MathError::Xml(e.to_string()))?;
    Ok(document
        .root_element()
        .children()
        .filter(Node::is_element)
        .map(|child| child.tag_name().name().to_owned())
        .collect())
}

/// The opening tag of the `<math>` element in `mathml`, and what it
/// holds.
fn math_element_parts(mathml: &str) -> Result<(String, &str), MathError> {
    let malformed = || MathError::MathMl("expected a <math> element".to_owned());
    let start = mathml.find("<math").ok_or_else(malformed)?;
    let tag_end = start + mathml[start..].find('>').ok_or_else(malformed)? + 1;
    let open = &mathml[start..tag_end];
    if let Some(unclosed) = open.strip_suffix("/>") {
        // `<math/>`: it holds nothing, and its tag is written open so the
        // lines joined into it have a parent.
        return Ok((format!("{unclosed}>"), ""));
    }
    let close = mathml.rfind("</math>").ok_or_else(malformed)?;
    if close < tag_end {
        return Err(malformed());
    }
    Ok((open.to_owned(), &mathml[tag_end..close]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_latex_to_omml_basic() {
        let result = latex_to_omml(r"x^2 + 3x - 7").unwrap();
        assert!(!result.contains("<a14:m>"));
        assert!(result.contains("Cambria Math"));
        assert!(result.contains("<m:oMathPara"));
    }

    #[test]
    fn wrap_a14_adds_the_paragraph_wrapper() {
        let result = wrap_a14(&latex_to_omml("x").unwrap());
        assert!(result.starts_with("<a14:m><m:oMathPara"));
        assert!(result.ends_with("</m:oMathPara></a14:m>"));
    }

    #[test]
    fn test_latex_parse_error_is_reported() {
        let err = latex_to_omml(r"\frac{1}").unwrap_err();
        assert!(matches!(err, MathError::Latex(_)), "{err}");
    }

    #[test]
    fn an_equation_carrying_document_defaults_is_not_drawn() {
        let plain = "<m:oMathPara><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara>";
        assert!(drawn_by_powerpoint(plain));
        assert!(drawn_by_powerpoint(&inline_omml(plain)));
        let with_defaults =
            format!("<m:mathPr><m:mathFont m:val=\"Cambria Math\"/></m:mathPr>{plain}");
        assert!(!drawn_by_powerpoint(&with_defaults));
        assert!(!drawn_by_powerpoint(&inline_omml(&with_defaults)));
    }

    #[test]
    fn a_paragraph_names_its_justification() {
        let para = |jc: &str| {
            format!(
                "<m:oMathPara><m:oMathParaPr><m:jc m:val=\"{jc}\"/></m:oMathParaPr>\
                 <m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara>"
            )
        };
        assert_eq!(
            paragraph_justification(&para("left")),
            Some(Justification::Left)
        );
        assert_eq!(
            paragraph_justification(&para("right")),
            Some(Justification::Right)
        );
        assert_eq!(
            paragraph_justification(&para("center")),
            Some(Justification::Center)
        );
        assert_eq!(
            paragraph_justification(&para("centerGroup")),
            Some(Justification::CenterGroup)
        );
        assert_eq!(paragraph_justification(&para("sideways")), None);
        assert_eq!(
            paragraph_justification("<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>"),
            None
        );
    }

    #[test]
    fn test_mathml_to_omml_wraps_the_paragraph() {
        let result = mathml_to_omml("<math><mi>x</mi></math>").unwrap();
        assert!(result.starts_with("<m:oMathPara"));
        assert!(result.ends_with("</m:oMathPara>"));
    }
}
