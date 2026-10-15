//! Runs: an `m:r`'s text as MathML tokens, its colour, and its breaks and alignment
//! points.

use super::*;

/// `m:r`: a run of text, which MathML splits into token elements.
pub(super) fn convert_run(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<Vec<MathNode>, MathError> {
    let out = convert_run_tokens(node, defaults)?;
    // A run's `a:rPr` fill colours its own characters (math.pptx slide 16
    // sets the structures' control characters apart the same way).
    let Some(color) = drawing_color(node) else {
        return Ok(out);
    };
    Ok(out
        .into_iter()
        .map(|token| match token {
            MathNode::Element(element) if element.name != "mspace" => {
                MathNode::Element(element.attr("mathcolor", color.clone()))
            }
            other => other,
        })
        .collect())
}

/// The `#rrggbb` of the `a:solidFill` an `a:rPr` directly under `parent`
/// names with an `a:srgbClr`. A scheme colour needs the deck's theme,
/// which an equation's markup does not carry, and reads as no colour.
pub(super) fn drawing_color(parent: Node<'_, '_>) -> Option<String> {
    let fill = drawing_child(drawing_child(parent, "rPr")?, "solidFill")?;
    let value = drawing_child(fill, "srgbClr")?.attribute("val")?;
    (value.len() == 6 && value.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!("#{}", value.to_ascii_uppercase()))
}

/// The DrawingML child of `node` named `name`.
pub(super) fn drawing_child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| {
        c.is_element()
            && c.tag_name().name() == name
            && c.tag_name().namespace() == Some(DRAWING_NS)
    })
}

/// The colour a structure's `m:ctrlPr` gives the rules and signs the
/// structure draws itself: a fraction's bar, a radical's sign.
pub(super) fn control_color(pr: Option<Node<'_, '_>>) -> Option<String> {
    drawing_color(child(pr?, "m:ctrlPr")?)
}

pub(super) fn convert_run_tokens(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<Vec<MathNode>, MathError> {
    let pr = child(node, "m:rPr");
    let mut out = break_and_align(pr)?;

    // `m:lit` keeps the run's text literal and `m:nor` sets it as ordinary
    // text; either way the run is one piece of text rather than a sequence
    // of maths tokens.
    let literal = flag(pr, "m:lit").unwrap_or(false);
    let normal = flag(pr, "m:nor").unwrap_or(false);
    let variant = if normal {
        Some("normal".to_string())
    } else {
        math_variant(val(pr, "m:scr"), val(pr, "m:sty"))
    };

    let mut text = String::new();
    let mut preserve = false;
    for run_text in named(node, "m:t") {
        if attr(run_text, "xml:space") == Some("preserve") {
            preserve = true;
        }
        text.push_str(run_text.text().unwrap_or(""));
    }
    if !preserve {
        // Without `xml:space` the whitespace around a run is how the file
        // is laid out, not part of the equation.
        text = text.trim().to_string();
    }

    if text.is_empty() {
        // A run with no text is the space a LaTeX front end writes for
        // `\,` and PowerPoint keeps as an empty run; MathML has an element
        // for exactly that and no empty identifier.
        out.push(MathElement::new("mspace").node());
        return Ok(out);
    }
    // A run that keeps a space inside it is prose rather than maths: OMML
    // gives every maths token a run of its own, so the space is what tells
    // the two apart once `m:nor` has been dropped from the file.
    if literal || normal || text.contains(char::is_whitespace) {
        out.push(token(TokenKind::Space, &text, variant.as_deref(), defaults));
        return Ok(out);
    }
    for (kind, piece) in split_tokens(&text) {
        // PowerPoint sets every letter of a plain run in math italic, one
        // letter at a time: `xa`, `sin` and `max` in one `m:r` all came out
        // as italic letters (16.113 for Mac), while `m:sty` and `m:nor`
        // runs stayed upright as written. A MathML identifier of several
        // letters is upright, so each letter is its own identifier unless
        // the run states a style or names a function.
        if kind == TokenKind::Identifier && variant.is_none() && !defaults.function_name {
            for letter in piece.chars() {
                out.push(token(kind, &letter.to_string(), None, defaults));
            }
            continue;
        }
        out.push(token(kind, &piece, variant.as_deref(), defaults));
    }
    Ok(out)
}

/// One MathML token element.
pub(super) fn token(
    kind: TokenKind,
    text: &str,
    variant: Option<&str>,
    defaults: &Defaults,
) -> MathNode {
    let mut element =
        MathElement::new(kind.element()).opt_attr("mathvariant", variant.map(str::to_string));
    if kind == TokenKind::Operator {
        // A character OMML keeps in a plain run is neither a delimiter nor
        // an n-ary operator: OMML spells those `m:d` and `m:nary`. Saying
        // so keeps a reader from stretching the character or letting it
        // swallow what follows.
        element = element
            .attr("largeop", "false")
            .attr("stretchy", "false")
            .opt_attr("linebreakstyle", defaults.line_break_style);
    }
    if text.is_empty() {
        return element.node();
    }
    element.text(text).node()
}

/// The `m:brk` and `m:aln` of a properties block, which stand before the
/// content they apply to.
///
/// `m:brk` breaks the line; its `@alnAt` names the alignment point on the
/// line above that the new line starts under. MathML marks an alignment
/// point positionally with `<malignmark/>` and has no index for it, so the
/// point is checked against the 1 to 255 the schema allows and the mark
/// alone carries the break's alignment. `m:aln` marks an alignment point
/// on its own.
pub(super) fn break_and_align(pr: Option<Node<'_, '_>>) -> Result<Vec<MathNode>, MathError> {
    let mut out = Vec::new();
    if let Some(brk) = setting(pr, "m:brk") {
        let align_at = match attr(brk, "m:alnAt") {
            Some(raw) => Some(
                raw.trim()
                    .parse::<u16>()
                    .ok()
                    .filter(|point| (1..=255).contains(point))
                    .ok_or_else(|| {
                        MathError::Xml(format!(
                            "m:brk m:alnAt=\"{raw}\" is not an alignment point in 1..=255"
                        ))
                    })?,
            ),
            None => None,
        };
        // PowerPoint 16.113 does not break a line at a run inside an
        // `m:box`; the run stays on its line (math.pptx slide 12).
        if !inside_box(pr) {
            out.push(
                MathElement::new("mspace")
                    .attr("linebreak", "newline")
                    .opt_attr("data-alnat", align_at.map(|n| n.to_string()))
                    .node(),
            );
        }
    }
    if flag(pr, "m:aln").unwrap_or(false) {
        out.push(MathElement::new("malignmark").node());
    }
    Ok(out)
}

/// Whether `pr` is a run's properties inside an `m:box`.
pub(super) fn inside_box(pr: Option<Node<'_, '_>>) -> bool {
    pr.is_some_and(|pr| {
        pr.tag_name().name() == "rPr"
            && pr
                .ancestors()
                .any(|a| a.tag_name().name() == "box" && is_math(a))
    })
}
