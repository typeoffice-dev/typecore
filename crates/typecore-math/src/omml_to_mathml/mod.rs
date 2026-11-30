// OMML-to-MathML converter: the inverse of `mathml_to_omml`.
//
// This module parses Office Math (OMML) with `roxmltree` and builds a tree
// of `MathNode` values that serialise to MathML. Where `mathml_to_omml`
// reads a `<math>` element and writes `<m:oMathPara>`, this one reads
// `<m:oMathPara>`, `<m:oMath>` or a bare OMML fragment and writes `<math>`.
//
// Elements are matched by local name, so a document that binds the Office
// Math namespace to another prefix, or writes the fragment without one,
// converts the same way. An element in a foreign namespace is host markup
// rather than equation content and is skipped: the `<a:rPr>` PowerPoint
// puts in every math run is the one that turns up in practice.

mod elements;

use roxmltree::{Document, Error as XmlError, Node};
use std::mem;

use crate::MathError;
use crate::mathml_to_omml::op_dict::{OpForm, op_lookup};
use elements::{
    MathElement, MathNode, Structure, TokenKind, is_qualifier, local_part, math_variant, serialise,
    split_tokens, structure_of,
};

mod defaults;
mod measures;
mod runs;
mod structures_a_to_f;
mod structures_g_to_s;
mod tree;
use defaults::*;
use measures::*;
use runs::*;
use structures_a_to_f::*;
use structures_g_to_s::*;
use tree::*;

/// The Office Math namespace, which the `m` prefix conventionally binds.
const MATH_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// The MathML namespace the output declares.
const MATHML_NS: &str = "http://www.w3.org/1998/Math/MathML";

/// The default accent of `m:acc`: the combining circumflex.
const DEFAULT_ACCENT: &str = "\u{0302}";

/// The default grouping character of `m:groupChr`: the bottom curly
/// bracket.
const DEFAULT_GROUP_CHAR: &str = "\u{23DF}";

/// The default operator of `m:nary`: the integral sign.
const DEFAULT_NARY_CHAR: &str = "\u{222B}";

/// The integral signs, which take their default limit location from
/// `m:intLim` rather than from `m:naryLim`.
pub(crate) const INTEGRALS: &str =
    "\u{222B}\u{222C}\u{222D}\u{222E}\u{222F}\u{2230}\u{2231}\u{2232}\u{2233}";

/// The bar `m:bar` draws above its base: the overline.
const OVERBAR: &str = "\u{203E}";

/// The bar `m:bar` draws below its base: the combining low line.
const UNDERBAR: &str = "\u{0332}";

/// The character MathML applies a function with, which `m:func` implies.
const FUNCTION_APPLICATION: &str = "\u{2061}";

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Convert an OMML `<m:oMathPara>`, `<m:oMath>`, or bare OMML fragment to a
/// MathML `<math>` element.
///
/// The output is deterministic: the same OMML produces the same bytes on
/// every call.
///
/// # Errors
///
/// [`MathError::Xml`] when the input is not well-formed or a measure is not
/// a number, [`MathError::MathMl`] when an element stands where the schema
/// does not allow it or a structure is missing a required argument, and
/// [`MathError::Unsupported`] for an element of the Office Math namespace
/// the converter does not know.
pub(crate) fn convert(omml: &str) -> Result<String, MathError> {
    let document = wrap_fragment(omml);
    let parsed = Document::parse(&document).map_err(|err| MathError::Xml(malformed(&err)))?;
    let root = parsed.root_element();
    let defaults = Defaults::read(root)?;
    let math = build_math(root, &defaults)?;
    Ok(serialise(&math))
}

/// How an `m:oMathPara` justifies its equations, from its
/// `m:oMathParaPr`'s `m:jc`, or `None` for markup that states none, holds
/// no paragraph, or does not parse.
pub(crate) fn paragraph_justification(omml: &str) -> Option<Justification> {
    let document = wrap_fragment(omml);
    let parsed = Document::parse(&document).ok()?;
    let para = find_first(parsed.root_element(), "m:oMathPara")?;
    match val(child(para, "m:oMathParaPr"), "m:jc")? {
        "left" => Some(Justification::Left),
        "right" => Some(Justification::Right),
        "center" => Some(Justification::Center),
        "centerGroup" => Some(Justification::CenterGroup),
        _ => None,
    }
}

/// Whether the markup carries an `m:mathPr` of its own: the document
/// defaults a Word settings part holds, written into the equation.
pub(crate) fn holds_document_defaults(omml: &str) -> bool {
    let document = wrap_fragment(omml);
    Document::parse(&document)
        .is_ok_and(|parsed| find_first(parsed.root_element(), "m:mathPr").is_some())
}

/// An `m:oMathPara`'s `m:jc`: where its equations stand across the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Justification {
    /// Every equation against the left edge.
    Left,
    /// Every equation against the right edge.
    Right,
    /// Each equation centred on its own.
    Center,
    /// The equations aligned at their left edges as one group, and the
    /// group centred: the value an `m:oMathPara` takes when it states none.
    CenterGroup,
}

/// The DrawingML namespace a math run's `a:rPr` is in.
const DRAWING_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// The opening tag of the synthetic root every input is parsed inside.
///
/// A fragment PowerPoint wrote carries prefixes it never declares: the
/// `<a:rPr>` inside a math run is the usual one, and an undeclared prefix
/// is a parse error rather than a tag with an unknown namespace. Declaring
/// the OOXML prefixes here lets such a fragment parse; a declaration the
/// input makes for itself shadows the one here.
const FRAGMENT_ROOT_OPEN: &str = concat!(
    "<omml-fragment",
    " xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"",
    " xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"",
    " xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\"",
    " xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"",
    " xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"",
    " xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"",
    " xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"",
    ">",
);

/// The closing tag of the synthetic root.
const FRAGMENT_ROOT_CLOSE: &str = "</omml-fragment>";

/// Put the input inside the synthetic root, dropping an XML declaration
/// that would otherwise no longer stand first.
fn wrap_fragment(omml: &str) -> String {
    let body = omml.trim_start();
    let body = match body.strip_prefix("<?xml") {
        Some(rest) => rest.split_once("?>").map_or(body, |(_, after)| after),
        None => body,
    };
    format!("{FRAGMENT_ROOT_OPEN}{body}{FRAGMENT_ROOT_CLOSE}")
}

/// The parse error, with the synthetic root named as what it stands for.
fn malformed(err: &XmlError) -> String {
    let reason = err.to_string().replace("omml-fragment", "the fragment");
    format!("malformed OMML: {reason}")
}

// ---------------------------------------------------------------------------
// The <math> element
// ---------------------------------------------------------------------------

/// Build the `<math>` element from the first `m:oMathPara` or `m:oMath`
/// under `root`, or from the fragment's own children when it carries
/// neither.
fn build_math(root: Node<'_, '_>, defaults: &Defaults) -> Result<MathNode, MathError> {
    let (body, display, align) = if let Some(para) = find_first(root, "m:oMathPara") {
        let align = val(child(para, "m:oMathParaPr"), "m:jc").and_then(justification);
        (paragraph_body(para, defaults)?, true, align)
    } else if let Some(omath) = find_first(root, "m:oMath") {
        (convert_nodes(omath, defaults)?, defaults.display, None)
    } else {
        (convert_nodes(root, defaults)?, defaults.display, None)
    };

    let mut style: Vec<String> = defaults
        .style
        .iter()
        .map(|(property, value)| format!("{property}:{value}"))
        .collect();
    if let Some(align) = align.or(defaults.text_align) {
        style.push(format!("text-align:{align}"));
    }

    Ok(MathElement::new("math")
        .attr("xmlns", MATHML_NS)
        .attr("display", if display { "block" } else { "inline" })
        .opt_attr("style", (!style.is_empty()).then(|| style.join(";")))
        .children(body)
        .node())
}

/// The body of an `m:oMathPara`: one equation's content, or a table whose
/// rows are the equations, which is where `m:interSp` has something to
/// space.
fn paragraph_body(para: Node<'_, '_>, defaults: &Defaults) -> Result<Vec<MathNode>, MathError> {
    let equations = named(para, "m:oMath");
    let Some((first, rest)) = equations.split_first() else {
        return Err(MathError::MathMl("m:oMathPara holds no m:oMath".into()));
    };
    if rest.is_empty() {
        return convert_nodes(*first, defaults);
    }
    // PowerPoint 16.113 sets the equations of one paragraph as a group
    // left-aligned among themselves unless `m:jc` says otherwise; the
    // group then stands where the paragraph's justification puts it
    // (math.pptx slide 14, math-settings.pptx slide 4).
    let column = match val(child(para, "m:oMathParaPr"), "m:jc") {
        Some("center") => "center",
        Some("right") => "right",
        _ => "left",
    };
    // The equations are lines of the paragraph: the first stands on the
    // paragraph's line and the rest follow at its line height.
    let mut table = MathElement::new("mtable")
        .attr("data-stack", "paragraph")
        .attr("align", "top")
        .attr("columnalign", column)
        .opt_attr("rowspacing", defaults.inter_sp.clone());
    for equation in &equations {
        let cell = MathElement::new("mtd")
            .children(convert_nodes(*equation, defaults)?)
            .node();
        table = table.child(MathElement::new("mtr").child(cell).node());
    }
    Ok(vec![table.node()])
}

// ---------------------------------------------------------------------------
// Element dispatch
// ---------------------------------------------------------------------------

/// Convert every OMML child of `parent` in order.
fn convert_nodes(parent: Node<'_, '_>, defaults: &Defaults) -> Result<Vec<MathNode>, MathError> {
    let mut out = Vec::new();
    for node in parent.children() {
        // Outside `m:t` an OMML element has no mixed content, so text
        // between elements is how the file is laid out and not equation
        // content.
        if !node.is_element() {
            continue;
        }
        // A foreign element inside an equation belongs to the host format:
        // the `<a:rPr>` PowerPoint writes into every math run names the
        // Cambria Math font, which MathML takes from the document.
        if !is_math(node) {
            continue;
        }
        out.extend(convert_element(node, defaults)?);
    }
    Ok(out)
}

/// Convert one OMML element to the MathML nodes it stands for.
fn convert_element(node: Node<'_, '_>, defaults: &Defaults) -> Result<Vec<MathNode>, MathError> {
    let local = node.tag_name().name();
    let Some(structure) = structure_of(local) else {
        // `m:ctrlPr` carries the formatting of the characters a structure
        // draws itself with, the fraction bar and the fence glyphs among
        // them; MathML takes those from the surrounding font.
        if local == local_part("m:ctrlPr") {
            return Ok(Vec::new());
        }
        // `m:argPr` is read by `argument_nodes`, which owns the argument it
        // qualifies.
        if local == local_part("m:argPr") {
            return Ok(Vec::new());
        }
        if is_qualifier(local) {
            return Err(MathError::MathMl(format!(
                "m:{local} stands outside the element it belongs to"
            )));
        }
        return Err(MathError::Unsupported(format!(
            "OMML element m:{local} has no MathML form"
        )));
    };

    let node = match structure {
        Structure::Accent => convert_accent(node, defaults)?,
        Structure::Bar => convert_bar(node, defaults)?,
        Structure::BorderBox => convert_border_box(node, defaults)?,
        Structure::Box => return convert_box(node, defaults),
        Structure::Delimiter => convert_delimiter(node, defaults)?,
        Structure::EqArray => convert_eq_array(node, defaults)?,
        Structure::Fraction => convert_fraction(node, defaults)?,
        Structure::Function => convert_function(node, defaults)?,
        Structure::GroupChar => convert_group_char(node, defaults)?,
        Structure::LimitLower => convert_limit(node, "munder", defaults)?,
        Structure::LimitUpper => convert_limit(node, "mover", defaults)?,
        Structure::Matrix => convert_matrix(node, defaults)?,
        Structure::Nary => convert_nary(node, defaults)?,
        Structure::Phantom => convert_phantom(node, defaults)?,
        Structure::Radical => convert_radical(node, defaults)?,
        Structure::Run => return convert_run(node, defaults),
        Structure::ScriptPre => convert_script_pre(node, defaults)?,
        Structure::Subscript => convert_subscript(node, defaults)?,
        Structure::SubSuperscript => convert_sub_superscript(node, defaults)?,
        Structure::Superscript => convert_superscript(node, defaults)?,
    };
    Ok(vec![node])
}

// ---------------------------------------------------------------------------
// Arguments: m:e, m:num, m:den, m:sub, m:sup, m:lim, m:deg, m:fName
// ---------------------------------------------------------------------------

/// The MathML nodes of one OMML argument, spliced rather than wrapped, so
/// that an argument with several children lands in whichever inferred row
/// its caller provides.
fn argument_nodes(arg: Node<'_, '_>, defaults: &Defaults) -> Result<Vec<MathNode>, MathError> {
    let nodes = convert_nodes(arg, defaults)?;
    let Some(raw) = val(child(arg, "m:argPr"), "m:argSz") else {
        return Ok(nodes);
    };
    // `m:argSz` shifts the argument's size by a number of script levels,
    // negative for smaller. MathML counts the same levels the other way
    // round: a higher `scriptlevel` is a smaller size.
    let size: i32 = raw.trim().parse().map_err(|_| {
        MathError::Xml(format!(
            "m:argSz m:val=\"{raw}\" is not a script-level shift"
        ))
    })?;
    if size == 0 {
        return Ok(nodes);
    }
    Ok(vec![
        MathElement::new("mstyle")
            .attr("scriptlevel", format!("{:+}", -size))
            .children(nodes)
            .node(),
    ])
}

/// The named argument of `node`, which the schema requires it to have.
fn required_argument(
    node: Node<'_, '_>,
    qualified: &str,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let arg = child(node, qualified).ok_or_else(|| {
        MathError::MathMl(format!("m:{} has no {qualified}", node.tag_name().name()))
    })?;
    Ok(row(argument_nodes(arg, defaults)?))
}

/// A single node for a list: the one node it holds, or an `<mrow>` over it.
fn row(mut nodes: Vec<MathNode>) -> MathNode {
    if nodes.len() == 1 {
        return nodes.remove(0);
    }
    MathElement::new("mrow").children(nodes).node()
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
