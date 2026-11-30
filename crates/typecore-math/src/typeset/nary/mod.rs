//! Laying out an n-ary operator (`m:nary`) and its limits the way
//! PowerPoint sets them: every one in display style, and in text style
//! every one but an integral.
//!
//! The layout engine draws a display operator in the first size variant
//! reaching `DisplayOperatorMinHeight` and offers no other choice.
//! PowerPoint takes a larger one for an integral, so an n-ary operator in
//! display style is taken out of the markup (see [`super::parts`]) and its
//! operator, limits and scripts are placed here. The operand stays in the
//! markup after the box that stands in for them.
//!
//! The rule, measured in PowerPoint 16.113 for Mac with Cambria Math at
//! 20 pt and 40 pt (`∫ ∬ ∮ ∑ ∏ ⋃ ⨁`, limits above and below, beside, and
//! hidden, glyphs read from PDF exports):
//!
//! - The operator is the first vertical variant whose height reaches
//!   `DisplayOperatorMinHeight`, and for an integral the variant after it:
//!   the integral's ink is 43.02 pt tall at 20 pt and 86.04 pt at 40 pt
//!   (the variant 4406 units tall where the minimum picks the 2769 unit
//!   one), while a sum, a product, a union and a circled plus keep the
//!   minimum's variant. The installed faces cannot tell "the next variant"
//!   from a height threshold between 1.11 and 1.76 times the minimum;
//!   STIX Two Math lists one display variant, which both readings take.
//! - The operator is centred on the math axis.
//! - Limits above and below are centred on the operator, the upper one
//!   moved right and the lower one left by half the operator's italic
//!   correction (7.37 pt apart for the integral at 20 pt), and stand off it
//!   by the `UpperLimit` and `LowerLimit` constants.
//! - Limits beside the operator follow the script constants: the upper one
//!   starts at the operator's advance and the lower one its italic
//!   correction to the left of it, with no kern and no space after them.
//! - With both limits hidden the operator keeps [`HIDDEN_LIMIT_ROOM_EM`]
//!   above it.
//!
//! A limit is typeset on its own at the first script level, in text
//! style, and not cramped: a superscript inside a lower limit stands where
//! it would in an ordinary script.
//!
//! In text style (an equation inline with text), measured the same way
//! with Cambria Math at 10 to 54 pt (`∑ ∏ ⋃`, limits beside, below only
//! and hidden, and `∑` with its limits placed above and below, which text
//! style sets beside):
//!
//! - The operator is its base glyph, centred on the math axis like the
//!   display one: the sum and the product stand 0.041 em above the
//!   baseline (0.48 pt at 10 pt, 2.16 pt at 54) and the union 0.036 below.
//! - The limits stand beside it at the script shifts each moved
//!   [`INLINE_LIMIT_SPREAD_EM`] further from the baseline, whatever the
//!   operator: the upper limit's baseline 0.408 em above the baseline and
//!   the lower one's 0.247 below for all three.
//! - The operand stands [`super::boxes::INLINE_OPERAND_GAP_EM`] after the
//!   limits.
//! - The box reaches [`INLINE_UPPER_LIMIT_REACH_EM`] above the upper
//!   limit's ink.
//!
//! An integral in text style is left to the layout engine
//! ([`super::boxes`]).

use roxmltree::Node;

use super::parts::{Placed, transform};
use super::{
    Drawable, Glyph, MathFace, Typeset, TypesetOptions, stepped_advance, style, typeset_mathml_with,
};
use crate::MathError;

mod shifts;
use shifts::*;

/// The class the OMML converter puts on the `<mo>` of every n-ary
/// operator.
pub const NARY_CLASS: &str = "omml-nary";

/// The room above a display n-ary operator with hidden limits, in em:
/// the baseline moved 5.0 pt at 20 pt.
pub(crate) const HIDDEN_LIMIT_ROOM_EM: f64 = 0.25;

/// How much further from the baseline than an ordinary script each limit
/// beside a text-style n-ary operator stands, in em: PowerPoint 16.113 for
/// Mac put the upper limit of a sum, a product and a union 0.408 em above
/// the baseline where `SuperscriptShiftUp` is 0.366, and the lower one
/// 0.247 below where `SubscriptShiftDown` is 0.204, at 10 to 54 pt, a
/// lower limit alone included.
pub(crate) const INLINE_LIMIT_SPREAD_EM: f64 = 0.042;

/// How far above the ink of its upper limit the box of a text-style n-ary
/// operator reaches, in em.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Cambria Math: boxes
/// of three lines, Calibri `H` and an inline sum or product from `i` to
/// `n` of `x` twice and then `Hx`, at 10 to 54 pt (and the product at
/// 12.5, 17.5, 22.5, 27.5 and 50 pt), and the sum at 14 to 31 pt beside
/// `H` at 20 pt. The upper limit sets the equation's top and every line is
/// taller than its ink with the room above an equation puts it: at the
/// ink 22 of those 180 baselines are a point high, and a reach of 0.027
/// to 0.028 em sets all but 2 where PowerPoint does. A sum with only its
/// lower limit, whose sign sets its top, reaches no higher than a line of
/// text and was drawn as the text's line.
pub(crate) const INLINE_UPPER_LIMIT_REACH_EM: f64 = 0.0275;

/// The elements an n-ary operator carries its limits in.
const SCRIPTED: [&str; 6] = ["msub", "msup", "msubsup", "munder", "mover", "munderover"];

/// Whether `node` is an n-ary part: the element carrying an n-ary
/// operator and its limits, or the operator alone where both limits are
/// hidden, in display style, or in text style where the operator is not an
/// integral.
pub(super) fn is_part(node: Node) -> bool {
    operator_of(node).is_some_and(|op| style::display_style(op) || !is_integral_operator(op))
}

/// Whether the `<mo>` `op` is an integral sign.
fn is_integral_operator(op: Node) -> bool {
    op.text()
        .and_then(|t| t.trim().chars().next())
        .is_some_and(is_integral)
}

/// The n-ary `<mo>` of a part rooted at `node`.
fn operator_of<'a, 'input>(node: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    if !node.is_element() {
        return None;
    }
    let name = node.tag_name().name();
    if name == "mo" && is_nary(node) {
        let carried = node.parent_element().is_some_and(|p| {
            SCRIPTED.contains(&p.tag_name().name()) && p.first_element_child() == Some(node)
        });
        return (!carried).then_some(node);
    }
    if SCRIPTED.contains(&name) {
        return node.first_element_child().filter(|b| is_nary(*b));
    }
    None
}

/// Whether `node` is an `<mo>` the converter marked as an n-ary operator.
fn is_nary(node: Node) -> bool {
    node.tag_name().name() == "mo"
        && node
            .attribute("class")
            .is_some_and(|class| class.split_whitespace().any(|t| t == NARY_CLASS))
}

/// Whether a length attribute is zero whatever its unit.
fn is_zero(length: &str) -> bool {
    length
        .trim()
        .trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%')
        .parse::<f64>()
        .is_ok_and(|v| v == 0.0)
}

/// Whether `c` is an integral sign.
fn is_integral(c: char) -> bool {
    crate::omml_to_mathml::INTEGRALS.contains(c)
}

/// Lay out the part rooted at `node`, and the markup that follows the box
/// standing in for it: the space the operator keeps after it.
///
/// # Errors
///
/// The errors of typesetting a limit.
pub(super) fn lay_out(
    source: &str,
    node: Node,
    options: TypesetOptions,
    face: &MathFace,
    warnings: &mut Vec<String>,
) -> Result<(Placed, String), MathError> {
    let Some(op) = operator_of(node) else {
        return Err(MathError::Unsupported(
            "an n-ary part holds no operator".to_string(),
        ));
    };
    // The operator's own space after it, which the box standing in for it
    // no longer carries.
    let after = op
        .attribute("rspace")
        .filter(|space| !is_zero(space))
        .map(|space| format!("<mspace width=\"{space}\"/>"))
        .unwrap_or_default();
    let size = options.font_size_pt;
    let display = style::display_style(op);
    let operator = operator_glyph(op, face, options, display);
    let (Some(operator), Some(constants)) = (operator, face.nary_constants()) else {
        // A face without the character, or without the constants, is set
        // by the engine as it stands: the class that brought the part here
        // is taken off, so it does not come back.
        let unmarked = source[node.range()].replace(NARY_CLASS, "");
        let set = typeset_mathml_with(
            &format!(
                "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\">{unmarked}</math>"
            ),
            options,
            face,
        )?;
        warnings.extend(set.warnings.iter().cloned());
        return Ok((
            Placed {
                width: set.width,
                ascent: set.ascent,
                descent: set.descent,
                drawables: set.drawables,
            },
            String::new(),
        ));
    };
    let em = |v: f64| v * size;

    let scripts: Vec<Node> = if node == op {
        Vec::new()
    } else {
        node.children().filter(Node::is_element).skip(1).collect()
    };
    let (lower, upper) = limits(source, node, &scripts, options, face, warnings)?;
    let under_over = matches!(node.tag_name().name(), "munder" | "mover" | "munderover");

    let mut out = Frame::new(&operator);
    if display && scripts.is_empty() {
        out.ascent += em(HIDDEN_LIMIT_ROOM_EM);
    } else if display && under_over {
        let centre = operator.width / 2.0;
        if let Some(upper) = upper {
            let rise = operator.ascent
                + em(constants.upper_limit_baseline_rise_min)
                    .max(em(constants.upper_limit_gap_min) + upper.descent);
            let x = centre - upper.width / 2.0 + operator.italic / 2.0;
            out.place(upper, x, -rise);
        }
        if let Some(lower) = lower {
            let drop = operator.descent
                + em(constants.lower_limit_baseline_drop_min)
                    .max(em(constants.lower_limit_gap_min) + lower.ascent);
            let x = centre - lower.width / 2.0 - operator.italic / 2.0;
            out.place(lower, x, drop);
        }
    } else {
        let (sup_shift, sub_shift) = if display {
            script_shifts(
                &constants,
                size,
                &operator,
                upper.as_ref(),
                lower.as_ref(),
                cramped(node),
            )
        } else {
            text_limit_shifts(
                &constants,
                size,
                upper.as_ref(),
                lower.as_ref(),
                cramped(node),
            )
        };
        if let Some(upper) = upper {
            let top = upper.ascent + sup_shift;
            out.place(upper, operator.width, -sup_shift);
            if !display {
                out.ascent = out.ascent.max(top + em(INLINE_UPPER_LIMIT_REACH_EM));
            }
        }
        if let Some(lower) = lower {
            out.place(lower, operator.width - operator.italic, sub_shift);
        }
        if !display && !scripts.is_empty() {
            out.right += em(super::boxes::INLINE_OPERAND_GAP_EM);
        }
    }
    Ok((out.finish(), after))
}

/// The operator as drawn: its variant, its box around the baseline and its
/// italic correction, in points.
struct Operator {
    glyph: Glyph,
    width: f64,
    ascent: f64,
    descent: f64,
    italic: f64,
}

/// The lower and upper limits among `scripts`, each typeset on its own.
fn limits(
    source: &str,
    node: Node,
    scripts: &[Node],
    options: TypesetOptions,
    face: &MathFace,
    warnings: &mut Vec<String>,
) -> Result<(Option<Typeset>, Option<Typeset>), MathError> {
    let limit = |n: Node, warnings: &mut Vec<String>| -> Result<Typeset, MathError> {
        let set = typeset_mathml_with(
            &format!(
                "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"inline\"><mstyle scriptlevel=\"1\">{}</mstyle></math>",
                &source[n.range()]
            ),
            options,
            face,
        )?;
        warnings.extend(set.warnings.iter().cloned());
        Ok(set)
    };
    Ok(match (node.tag_name().name(), scripts) {
        ("msub" | "munder", [a]) => (Some(limit(*a, warnings)?), None),
        ("msup" | "mover", [a]) => (None, Some(limit(*a, warnings)?)),
        ("msubsup" | "munderover", [a, b]) => {
            (Some(limit(*a, warnings)?), Some(limit(*b, warnings)?))
        }
        _ => (None, None),
    })
}

/// Whether the part at `node` sits under a radical, which cramps its
/// scripts.
fn cramped(node: Node) -> bool {
    node.ancestors()
        .skip(1)
        .any(|a| a.has_tag_name("msqrt") || a.has_tag_name("mroot"))
}

/// The operator `op` names, centred on the axis: in display style its
/// display variant, in text style its base glyph. `None` where the face
/// does not cover its character.
///
/// The operator is laid out at the exact size and drawn at the whole point,
/// as every glyph the layout engine places is (`SIZE_STEP_PT`).
fn operator_glyph(
    op: Node,
    face: &MathFace,
    options: TypesetOptions,
    display: bool,
) -> Option<Operator> {
    let text = op.text()?.trim();
    let mut chars = text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let base = face.glyph_of(c)?;
    if !display {
        return Some(centred(face, base, options));
    }
    let min_height = face.nary_constants()?.display_operator_min_height;
    let variants = face.vertical_variants(base);
    let reaching = variants
        .iter()
        .position(|(_, height)| *height >= min_height)
        .or_else(|| variants.len().checked_sub(1));
    let chosen = match reaching {
        Some(i) if is_integral(c) => variants.get(i + 1).or_else(|| variants.get(i)),
        Some(i) => variants.get(i),
        None => None,
    }
    .map_or(base, |(glyph, _)| *glyph);
    Some(centred(face, chosen, options))
}

/// The glyph `chosen` as an operator centred on the axis.
fn centred(face: &MathFace, chosen: u16, options: TypesetOptions) -> Operator {
    let size = options.font_size_pt;
    let (bottom, top) = face.ink_extent_em(chosen).unwrap_or((0.0, 0.0));
    let raise = face.axis_height_em() - f64::midpoint(bottom, top);
    let advance = stepped_advance(face.advance_em(chosen) * size);
    Operator {
        glyph: Glyph {
            id: chosen,
            path_data: face.outline(chosen).unwrap_or_default(),
            x: 0.0,
            y: -raise * size,
            size: options.drawn_size_pt(),
            advance,
            mirrored: false,
            color: None,
            opacity: 1.0,
        },
        width: advance,
        ascent: (top + raise) * size,
        descent: -(bottom + raise) * size,
        italic: face.italic_correction_em(chosen) * size,
    }
}

/// A part being assembled around the operator, whose left edge is at
/// `x = 0`: what it draws and how far it reaches, a limit hanging left of
/// the operator included.
struct Frame {
    left: f64,
    right: f64,
    ascent: f64,
    descent: f64,
    drawables: Vec<Drawable>,
}

impl Frame {
    fn new(operator: &Operator) -> Self {
        Self {
            left: 0.0,
            right: operator.width,
            ascent: operator.ascent,
            descent: operator.descent,
            drawables: vec![Drawable::Glyph(operator.glyph.clone())],
        }
    }

    /// Put `set` with its origin at `(x, y)`.
    fn place(&mut self, set: Typeset, x: f64, y: f64) {
        self.right = self.right.max(x + set.width);
        self.left = self.left.min(x);
        self.ascent = self.ascent.max(set.ascent - y);
        self.descent = self.descent.max(set.descent + y);
        self.drawables
            .extend(set.drawables.into_iter().map(|d| transform(d, x, y, 1.0)));
    }

    /// The part with its box starting at `x = 0`.
    fn finish(self) -> Placed {
        let dx = -self.left.min(0.0);
        Placed {
            width: self.right + dx,
            ascent: self.ascent,
            descent: self.descent,
            drawables: self
                .drawables
                .into_iter()
                .map(|d| transform(d, dx, 0.0, 1.0))
                .collect(),
        }
    }
}
