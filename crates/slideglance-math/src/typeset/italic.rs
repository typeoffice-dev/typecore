//! The italic correction after an italic letter, set the way PowerPoint
//! sets it.
//!
//! The layout engine gives an italic letter its advance and nothing more,
//! so a letter that leans past its advance (an italic `x`, `a`, `f`)
//! crowds whatever follows it. PowerPoint adds the letter's `MATH` italic
//! correction after it, measured with Cambria Math at 20 pt in left- and
//! right-justified display paragraphs:
//!
//! - before an operator: `x+1` puts the `+` 15.68 pt after the `x`, its
//!   advance (10.64), its correction (0.61) and the medium space (4.43);
//! - at the end of a row: an equation `x` is 11.25 pt wide, a fraction
//!   of `a` over `b` 11.66, a radical over `x` 24.38, each its last
//!   letter's advance and correction;
//! - not between two italic letters: `xa` puts the `a` 10.64 pt after the
//!   `x`, the advance alone.
//!
//! The correction is not added to the base of a script or of a limit,
//! where it belongs to the placement of the script.

use roxmltree::{Document, Node};

use super::MathFace;

/// The class on the `<mspace>` this pass writes, so a second pass over
/// the same markup (a delimiter's content is typeset on its own) adds
/// nothing twice.
const CLASS: &str = "omml-italic-correction";

/// The markup with each italic letter's correction after it.
///
/// Markup that does not parse is handed back unchanged, so the layout
/// engine reports the error in its own words.
pub(super) fn prepare(mathml: &str, face: &MathFace) -> String {
    let Ok(doc) = Document::parse(mathml) else {
        return mathml.to_string();
    };
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for mi in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "mi")
    {
        let Some(letter) = italic_letter(mi) else {
            continue;
        };
        let Some(glyph) = face.glyph_of(letter) else {
            continue;
        };
        let correction = face.italic_correction_em(glyph);
        if correction <= 0.0 {
            continue;
        }
        let Some(parent) = mi.parent_element() else {
            continue;
        };
        // The correction is exact in PowerPoint's steps (to 0.003 pt at 14
        // to 32 pt, testing/powerpoint-probes/math-wrap); three decimals of
        // an em would take up to 0.009 pt off it at 18 pt.
        let space = format!(
            "<mspace width=\"{}em\" class=\"{CLASS}\"/>",
            super::fine(correction)
        );
        let range = mi.range();
        match place(parent, mi) {
            Place::InRow => {
                let next = mi.next_sibling_element();
                if next.is_some_and(|n| italic_letter(n).is_some() || is_correction(n)) {
                    continue;
                }
                edits.push((range.end, range.end, space));
            }
            Place::Wrapped => {
                edits.push((range.start, range.start, "<mrow>".to_string()));
                edits.push((range.end, range.end, format!("{space}</mrow>")));
            }
            Place::None => {}
        }
    }
    if edits.is_empty() {
        return mathml.to_string();
    }
    edits.sort_by_key(|(start, _, _)| *start);
    let mut markup = String::with_capacity(mathml.len() + edits.len() * 64);
    let mut cursor = 0;
    for (start, end, text) in edits {
        markup.push_str(&mathml[cursor..start]);
        markup.push_str(&text);
        cursor = end;
    }
    markup.push_str(&mathml[cursor..]);
    markup
}

/// Where a letter's correction goes, by what holds the letter.
enum Place {
    /// After the letter, among its siblings in a row.
    InRow,
    /// After the letter inside a row wrapped round it, where the parent
    /// counts its children (a fraction's numerator, a script).
    Wrapped,
    /// Nowhere: the letter is a base its scripts or limits are placed on.
    None,
}

/// Where the correction of `mi`, a child of `parent`, goes.
fn place(parent: Node, mi: Node) -> Place {
    let first = parent.first_element_child() == Some(mi);
    match parent.tag_name().name() {
        "math" | "mrow" | "mstyle" | "msqrt" | "mtd" | "mpadded" | "mphantom" | "menclose"
        | "merror" => Place::InRow,
        "mfrac" | "mroot" => Place::Wrapped,
        "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" | "mmultiscripts" => {
            if first {
                Place::None
            } else {
                Place::Wrapped
            }
        }
        _ => Place::None,
    }
}

/// Whether `node` is a correction this pass wrote.
fn is_correction(node: Node) -> bool {
    node.tag_name().name() == "mspace" && node.attribute("class") == Some(CLASS)
}

/// The math italic letter `node` draws: a single-letter `<mi>` with no
/// `mathvariant`, or `mathvariant="italic"`, which the layout engine maps
/// to the Mathematical Italic alphabet (Latin letters and lower-case
/// Greek); `None` for anything else.
fn italic_letter(node: Node) -> Option<char> {
    if node.tag_name().name() != "mi" {
        return None;
    }
    if !matches!(node.attribute("mathvariant"), None | Some("italic")) {
        return None;
    }
    let text = node.text()?.trim();
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let italic = match c {
        // The alphabet's `h` is the Planck constant, outside the block.
        'h' => '\u{210E}',
        'a'..='z' => char::from_u32(0x1D44E + (c as u32 - 'a' as u32))?,
        'A'..='Z' => char::from_u32(0x1D434 + (c as u32 - 'A' as u32))?,
        '\u{3B1}'..='\u{3C9}' => char::from_u32(0x1D6FC + (c as u32 - 0x3B1))?,
        // Already a math italic letter.
        '\u{1D434}'..='\u{1D467}' | '\u{1D6FC}'..='\u{1D71B}' => c,
        _ => return None,
    };
    Some(italic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeset::MathFontSource;

    fn with_face(check: impl FnOnce(&MathFace)) {
        let source = MathFontSource::bundled();
        let face = source.face().expect("the bundled face parses");
        check(&face);
    }

    fn math(body: &str) -> String {
        format!("<math xmlns=\"http://www.w3.org/1998/Math/MathML\">{body}</math>")
    }

    #[test]
    fn a_letter_before_an_operator_and_at_the_end_takes_its_correction() {
        with_face(|face| {
            let out = prepare(&math("<mi>x</mi><mo>+</mo><mn>1</mn><mi>x</mi>"), face);
            assert_eq!(out.matches(CLASS).count(), 2, "{out}");
            assert!(out.contains("<mi>x</mi><mspace"), "{out}");
        });
    }

    #[test]
    fn two_letters_in_a_row_take_one_correction_after_the_second() {
        with_face(|face| {
            let out = prepare(&math("<mi>x</mi><mi>y</mi>"), face);
            assert_eq!(out.matches(CLASS).count(), 1, "{out}");
            assert!(out.contains("<mi>x</mi><mi>y</mi><mspace"), "{out}");
        });
    }

    #[test]
    fn a_numerator_is_wrapped_and_a_script_base_is_left_alone() {
        with_face(|face| {
            let out = prepare(
                &math("<mfrac><mi>f</mi><mi>b</mi></mfrac><msup><mi>x</mi><mn>2</mn></msup>"),
                face,
            );
            assert!(out.contains("<mfrac><mrow><mi>f</mi><mspace"), "{out}");
            assert!(out.contains("<msup><mi>x</mi><mn>2</mn></msup>"), "{out}");
        });
    }

    #[test]
    fn a_second_pass_adds_nothing() {
        with_face(|face| {
            let once = prepare(&math("<mi>x</mi><mo>+</mo><mi>y</mi>"), face);
            assert_eq!(prepare(&once, face), once);
        });
    }

    #[test]
    fn an_upright_letter_takes_no_correction() {
        with_face(|face| {
            let body = math("<mi mathvariant=\"normal\">x</mi><mi>sin</mi><mn>2</mn>");
            assert_eq!(prepare(&body, face), body);
        });
    }
}
