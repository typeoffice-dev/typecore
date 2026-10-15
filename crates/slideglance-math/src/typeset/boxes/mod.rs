//! The boxes of radicals and text-style n-ary operators, reported the way
//! PowerPoint reserves room for them.
//!
//! The layout engine reports a box for each construct from the `MATH`
//! constants alone. These take a different room in PowerPoint 16.113 for
//! Mac, measured with Cambria Math at 20 pt and 40 pt in top-anchored
//! boxes with no inset:
//!
//! - A radical's box reaches [`RADICAL_REACH_ABOVE_RULE_EM`] above its
//!   rule, in either style, not `RadicalExtraAscender` (0.065 em in Cambria
//!   Math): lines of `H` and a square root of `x` or `b`, or a cube root of
//!   `x+1`, at 10 to 54 pt, three to a box, put every baseline where that
//!   box and the room above an equation
//!   (`slideglance_text::EQUATION_ROOM_ABOVE_EM`) put it, where a box that
//!   stops at the rule sets 67 of those 90 baselines one to three points
//!   high.
//! - In display style the radical sign stands lower than the layout
//!   engine centres it on the radicand: PowerPoint keeps
//!   `RadicalDisplayStyleVerticalGap` between the radicand's bottom and
//!   the sign's where the sign is tall enough for that and for the same gap
//!   above the radicand, and otherwise the gap above; the sign's top came
//!   within 0.13 pt of that rule for `x`, `1`, `b`, `f`, `x+1`, `x` squared
//!   and a fraction at both sizes, where the engine's centring put it up to
//!   1.0 pt higher. The box keeps the room the centred sign takes.
//! - In text style the operand of an n-ary operator stands
//!   [`INLINE_OPERAND_GAP_EM`] after its limits, and the lower limit of one
//!   other than an integral hangs from the subscript shift alone, not from
//!   the operator's depth: the lower limit of a sum ended 3.25 pt higher
//!   than a baseline drop below the sign puts it, while an integral's did
//!   not. A display n-ary operator is laid out by `nary`.
//!
//! Each construct is typeset on its own through the same entry point as
//! the whole equation, and wrapped in an `<mpadded>` whose height, width
//! or offset is the room PowerPoint takes.

use std::ops::Range;

use roxmltree::{Document, Node};

use super::{Drawable, MathFace, Typeset, TypesetOptions, style, typeset_mathml_with};
use crate::MathError;

/// The class the OMML converter puts on the script element of an n-ary
/// operator whose limits stand beside it.
pub const NARY_LIMITS_BESIDE_CLASS: &str = "omml-nary-beside";

/// The class this pass puts on the `<mpadded>` it writes, so a second
/// pass over the same markup (a construct typeset on its own) adds
/// nothing twice.
const CLASS: &str = "omml-reported-box";

/// The markup with each radical and text-style n-ary operator in the box
/// PowerPoint reserves for it.
///
/// Markup that does not parse is handed back unchanged, so the layout
/// engine reports the error in its own words.
///
/// # Errors
///
/// The errors of typesetting a construct on its own.
pub(super) fn prepare(
    mathml: &str,
    options: TypesetOptions,
    face: &MathFace,
) -> Result<String, MathError> {
    let Ok(doc) = Document::parse(mathml) else {
        return Ok(mathml.to_string());
    };
    let root = doc.root_element();
    let size = options.font_size_pt;
    let (script_space_em, radical_ascender_em) = face.script_space_and_radical_ascender_em();
    let em = |pt: f64| super::coord(pt / size);
    // A construct typeset on its own, in the style it has here.
    let alone = |markup: &str, display: bool| -> Result<Typeset, MathError> {
        typeset_mathml_with(
            &format!(
                "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"{}\"><mrow class=\"{CLASS}\">{markup}</mrow></math>",
                if display { "block" } else { "inline" }
            ),
            options,
            face,
        )
    };

    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for node in root.descendants().filter(Node::is_element) {
        if node.parent_element().is_some_and(is_ours) || is_ours(node) {
            continue;
        }
        let name = node.tag_name().name();
        let display = style::display_style(node);
        let own = |node: Node| alone(&mathml[node.range()], display);
        let wrap = |edits: &mut Vec<(Range<usize>, String)>, node: Node, attribute: String| {
            let range = node.range();
            edits.push((
                range.start..range.start,
                format!("<mpadded class=\"{CLASS}\" {attribute}>"),
            ));
            edits.push((range.end..range.end, "</mpadded>".to_string()));
        };
        if (name == "msqrt" || name == "mroot") && radical_ascender_em > 0.0 {
            let set = own(node)?;
            let reach = RADICAL_REACH_ABOVE_RULE_EM * size;
            if !display {
                let height = (set.ascent - radical_ascender_em * size + reach).max(0.0);
                wrap(&mut edits, node, format!("height=\"{}em\"", em(height)));
                continue;
            }
            let Some(radicand) = radicand_range(node) else {
                continue;
            };
            let content = alone(&mathml[radicand.clone()], true)?;
            let centred = alone(
                &format!("<msqrt>{}</msqrt>", &mathml[radicand.clone()]),
                true,
            )?;
            let rule_top = centred.ascent - radical_ascender_em * size;
            let drop = sign_drop(
                rule_top,
                content.ascent,
                face.radical_display_gap_em() * size,
                face.radical_rule_thickness_em() * size,
            );
            // The sign and the degree move down; the radicand is moved up
            // inside the radical by as much, so it stays where it was.
            let ink = ink_top(&set, face).map_or(rule_top, |top| top - drop);
            let height = (rule_top + reach).max(ink).max(0.0);
            wrap(
                &mut edits,
                node,
                format!("height=\"{}em\" voffset=\"{}em\"", em(height), em(-drop)),
            );
            edits.push((
                radicand.start..radicand.start,
                format!("<mpadded class=\"{CLASS}\" voffset=\"{}em\">", em(drop)),
            ));
            edits.push((radicand.end..radicand.end, "</mpadded>".to_string()));
        } else if is_outermost_script(node) {
            let Some(base) = node.first_element_child() else {
                continue;
            };
            let set = own(node)?;
            // Only where the script, not the base, sets the equation's top.
            if set.ascent > own(base)?.ascent {
                let height = (set.ascent - SUPERSCRIPT_BOX_BELOW_INK_EM * size).max(0.0);
                wrap(&mut edits, node, format!("height=\"{}em\"", em(height)));
            }
        } else if !display
            && has_class(node, NARY_LIMITS_BESIDE_CLASS)
            && node.first_element_child().is_some_and(is_integral)
        {
            // Every other text-style n-ary operator is laid out by `nary`.
            let set = own(node)?;
            let width =
                (set.width - script_space_em * size + INLINE_OPERAND_GAP_EM * size).max(0.0);
            wrap(&mut edits, node, format!("width=\"{}em\"", em(width)));
        }
    }
    if edits.is_empty() {
        return Ok(mathml.to_string());
    }
    // Stable by start, so a wrap's opening tag written at the same place
    // as another edit keeps the order the walk produced.
    edits.sort_by_key(|(range, _)| range.start);
    let mut markup = String::with_capacity(mathml.len() + edits.len() * 48);
    let mut cursor = 0;
    for (range, text) in edits {
        markup.push_str(&mathml[cursor..range.start]);
        markup.push_str(&text);
        cursor = range.end;
    }
    markup.push_str(&mathml[cursor..]);
    Ok(markup)
}

/// How far below the layout engine's place PowerPoint draws a display
/// radical sign, in points: `rule_top` is where the engine puts the top of
/// the rule, which centres the sign's spare height on the radicand
/// (reaching `ascent` above the baseline) around `gap`; PowerPoint keeps
/// `gap` below the radicand and gives the top the rest, or `gap` above
/// where the sign is too short for both.
fn sign_drop(rule_top: f64, ascent: f64, gap: f64, thickness: f64) -> f64 {
    // The engine's clearance above the radicand is the gap and half the
    // spare, so the spare and gap together are twice it less the gap.
    let clearance = rule_top - ascent - thickness;
    let room = 2.0 * clearance - gap;
    let above = gap.max(room - gap);
    clearance - above
}

/// The byte range of a radical's radicand: every child of a square root,
/// the first of a root with a degree. `None` for an empty radical.
fn radicand_range(node: Node) -> Option<Range<usize>> {
    let children: Vec<Node> = node.children().filter(Node::is_element).collect();
    match node.tag_name().name() {
        "mroot" => children.first().map(Node::range),
        _ => match (children.first(), children.last()) {
            (Some(first), Some(last)) => Some(first.range().start..last.range().end),
            _ => None,
        },
    }
}

/// How far the ink of the glyphs in `set` reaches above its baseline, in
/// points, or `None` when it draws no glyph.
fn ink_top(set: &Typeset, face: &MathFace) -> Option<f64> {
    set.drawables
        .iter()
        .filter_map(|d| match d {
            Drawable::Glyph(g) => face.ink_extent_em(g.id).map(|(_, top)| top * g.size - g.y),
            Drawable::Rule(r) => Some(-r.y),
            Drawable::Line(l) => Some(-l.y1.min(l.y2)),
        })
        .reduce(f64::max)
}

/// How far above the top of its rule a radical's box reaches, in em.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Cambria Math, lines of
/// `H` and a square root of `x`, of `b`, or a cube root of `x+1` at 10 to
/// 54 pt: the first baselines and the steps between lines put the line's
/// top 0.166 to 0.174 em above the rule of a square root and 0.170 to
/// 0.172 above that of the cube root, of which
/// `slideglance_text::EQUATION_ROOM_ABOVE_EM` is the room every equation
/// takes above its box.
pub(crate) const RADICAL_REACH_ABOVE_RULE_EM: f64 = 0.027;

/// How far below its ink the box of a superscript that sets an equation's
/// top reaches, in em: PowerPoint leaves less room above a script than
/// above a fraction or a matrix.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Cambria Math: boxes
/// of three lines, Calibri `H` and an inline `b` squared, `b` to the `x`
/// squared or `b` to the `x` to the 2 squared twice and then `Hx`, at 10
/// to 54 pt and at 12.5, 17.5, 22.5, 27.5 and 50 pt. Of their 120
/// baselines 8 miss PowerPoint's whole point with a room of 0.112 em above
/// the script, and 9 or more with any other from 0.100 to 0.125, where the
/// 0.144 above a fraction (`slideglance_text::EQUATION_ROOM_ABOVE_EM`)
/// misses 103: the box stops the difference, 0.032 em, below the ink, so
/// that room leaves 0.112 above it (9 miss through the box, its height
/// written to the markup's precision). Only an outermost script whose top is
/// higher than its base's takes it.
pub(crate) const SUPERSCRIPT_BOX_BELOW_INK_EM: f64 = 0.032;

/// The space between the limits of a text-style n-ary operator and its
/// operand, in em: the operand of a sum from `i=1` to `n` stood 2.0 pt, and
/// that of an integral from 0 to 1 2.25 pt, right of where the script
/// space alone puts it at 20 pt, 2.83 pt and 3.08 pt after the limits' box.
pub(crate) const INLINE_OPERAND_GAP_EM: f64 = 0.15;

/// Whether `node` is the `<mo>` of an integral sign.
fn is_integral(node: Node) -> bool {
    node.tag_name().name() == "mo"
        && node.text().is_some_and(|t| {
            let mut chars = t.chars();
            chars
                .next()
                .is_some_and(|c| crate::omml_to_mathml::INTEGRALS.contains(c))
                && chars.next().is_none()
        })
}

/// Whether `node` is a superscript at the equation's outermost level, the
/// script of no n-ary operator: every element above it only groups (a
/// row, a style, the root), so nothing it is inside reports a box of its
/// own.
fn is_outermost_script(node: Node) -> bool {
    matches!(node.tag_name().name(), "msup" | "msubsup")
        && !has_class(node, NARY_LIMITS_BESIDE_CLASS)
        && !super::nary::is_part(node)
        && node.ancestors().skip(1).filter(Node::is_element).all(|a| {
            matches!(
                a.tag_name().name(),
                "mrow" | "mstyle" | "math" | "semantics"
            )
        })
}

/// Whether `node` carries `class` among its class tokens.
fn has_class(node: Node, class: &str) -> bool {
    node.attribute("class")
        .is_some_and(|classes| classes.split_whitespace().any(|t| t == class))
}

/// Whether `node` is a box this pass already wrote.
fn is_ours(node: Node) -> bool {
    has_class(node, CLASS)
}

#[cfg(test)]
mod tests;
