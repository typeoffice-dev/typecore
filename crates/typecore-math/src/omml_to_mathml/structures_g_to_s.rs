//! The OMML structures from `m:groupChr` to `m:sSup`, in the schema's order: group
//! characters, limits, matrices, n-ary operators, phantoms, radicals and scripts.

use super::*;

/// `m:groupChr`: a character grouping the base from above or below.
///
/// `m:pos` says which side the character is on and `m:vertJc` which of the
/// two rows carries the object's baseline. The row with the baseline is the
/// base of the MathML script, so the two settings together decide whether
/// the content or the character is the base. A document that leaves
/// `m:vertJc` out means the ordinary brace, whose baseline is the content's.
pub(super) fn convert_group_char(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let pr = child(node, "m:groupChrPr");
    let chr = val(pr, "m:chr").unwrap_or(DEFAULT_GROUP_CHAR);
    let position = val(pr, "m:pos").unwrap_or("bot");
    let baseline = val(pr, "m:vertJc").unwrap_or(if position == "top" { "bot" } else { "top" });
    let content = required_argument(node, "m:e", defaults)?;
    let mark = MathElement::new("mo")
        .attr("stretchy", "true")
        .attr("accent", "true")
        .text(chr)
        .node();
    let (element, base, script) = if baseline == position {
        // The character carries the baseline, so the content is the script.
        let element = if position == "top" { "munder" } else { "mover" };
        (element, mark, content)
    } else {
        let element = if position == "top" { "mover" } else { "munder" };
        (element, content, mark)
    };
    Ok(MathElement::new(element).child(base).child(script).node())
}

/// `m:limLow` and `m:limUpp`: a limit below or above the base.
///
/// PowerPoint 16.113 places the limit by the face's limit constants
/// whatever the base: a lower limit's baseline 14.64 pt below `lim`'s at
/// 24 pt, `LowerLimitBaselineDropMin`, and an upper limit's 5.86 pt,
/// `UpperLimitBaselineRiseMin`, above the top of `x+y` (math.pptx slide
/// 15).
pub(super) fn convert_limit(
    node: Node<'_, '_>,
    element: &'static str,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    Ok(MathElement::new(element)
        .attr("data-limits", "true")
        .child(required_argument(node, "m:e", defaults)?)
        .child(required_argument(node, "m:lim", defaults)?)
        .node())
}

/// The room an empty argument's placeholder takes: U+2B1A DOTTED SQUARE,
/// drawn as nothing.
pub(super) fn placeholder() -> MathNode {
    MathElement::new("mphantom")
        .child(MathElement::new("mi").text("\u{2B1A}").node())
        .node()
}

/// The most cells a matrix holds, those its shorter rows lack included: 256 columns by 256 rows,
/// the most columns one `m:count` states.
const MAX_CELLS: usize = 256 * 256;

/// `cells`, when a matrix may hold as many.
fn within_cells(cells: usize) -> Result<usize, MathError> {
    if cells > MAX_CELLS {
        return Err(MathError::Unsupported(format!(
            "a matrix of more than {MAX_CELLS} cells"
        )));
    }
    Ok(cells)
}

/// `m:m`: a matrix, whose `m:mPr` carries the column specification.
pub(super) fn convert_matrix(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let pr = child(node, "m:mPr");
    let spec = column_spec(pr)?;
    let rows = named(node, "m:mr");
    if rows.is_empty() {
        return Err(MathError::MathMl("m:m has no m:mr".into()));
    }
    let widest = rows
        .iter()
        .map(|mr| named(*mr, "m:e").len())
        .max()
        .unwrap_or(0);
    let columns = spec.len().max(widest);
    within_cells(rows.len().saturating_mul(columns))?;

    let mut alignment = spec.clone();
    // A row wider than the specification keeps its cells; the columns the
    // specification never reached take the matrix default.
    alignment.resize(columns, "center");

    let mut table = MathElement::new("mtable")
        .opt_attr("align", val(pr, "m:baseJc").and_then(vertical_alignment))
        .opt_attr(
            "columnalign",
            (!spec.is_empty()).then(|| alignment.join(" ")),
        )
        .opt_attr("rowspacing", row_spacing(pr)?)
        .opt_attr("columnspacing", column_spacing(pr)?);
    // The class marks the table as an OMML matrix, which the typesetter
    // lays out by the spacing PowerPoint gives `m:m` rather than by the
    // generic table rule (see `crate::typeset::matrix`).
    //
    // An empty cell holds the dotted square PowerPoint shows while
    // editing; its export draws none, but the cell keeps the square's room
    // unless `m:plcHide` hides it (math.pptx slide 6), so the square is
    // set as a phantom. The class token records the setting too.
    let hide_placeholders = flag(pr, "m:plcHide").unwrap_or(false);
    let class = if hide_placeholders {
        format!("{} omml-hide-placeholders", crate::typeset::MATRIX_CLASS)
    } else {
        crate::typeset::MATRIX_CLASS.to_string()
    };
    table = table.attr("class", class);

    for mr in rows {
        let cells = named(mr, "m:e");
        let mut row_element = MathElement::new("mtr");
        for cell in &cells {
            let mut content = argument_nodes(*cell, defaults)?;
            if content.is_empty() && !hide_placeholders {
                content.push(placeholder());
            }
            row_element = row_element.child(MathElement::new("mtd").children(content).node());
        }
        for _ in cells.len()..columns {
            row_element = row_element.child(MathElement::new("mtd").node());
        }
        table = table.child(row_element.node());
    }
    Ok(table.node())
}

/// The column alignments of `m:mcs`: each `m:mc` covers the `m:count`
/// columns its `m:mcPr` names and gives every one of them the justification
/// of its `m:mcJc`.
pub(super) fn column_spec(pr: Option<Node<'_, '_>>) -> Result<Vec<&'static str>, MathError> {
    let Some(mcs) = setting(pr, "m:mcs") else {
        return Ok(Vec::new());
    };
    let mut alignment = Vec::new();
    for mc in named(mcs, "m:mc") {
        let mc_pr = child(mc, "m:mcPr");
        let count = match val(mc_pr, "m:count") {
            Some(raw) => raw
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|count| (1..=255).contains(count))
                .ok_or_else(|| {
                    MathError::Xml(format!(
                        "m:count m:val=\"{raw}\" is not a column count in 1..=255"
                    ))
                })?,
            // A column group with no count covers one column.
            None => 1,
        };
        let align = horizontal_alignment(val(mc_pr, "m:mcJc"));
        within_cells(alignment.len() + count)?;
        alignment.extend(std::iter::repeat_n(align, count));
    }
    Ok(alignment)
}

/// `m:nary`: an n-ary operator with its limits and its operand.
pub(super) fn convert_nary(node: Node<'_, '_>, defaults: &Defaults) -> Result<MathNode, MathError> {
    let pr = child(node, "m:naryPr");
    // An empty `m:chr` names no operator: PowerPoint 16.114 drew the default integral
    // for one (`testing/powerpoint-probes/text-gaps`, `math-limits`, slide 13).
    let chr = val(pr, "m:chr")
        .filter(|c| !c.is_empty())
        .unwrap_or(DEFAULT_NARY_CHAR);
    // With no `m:limLoc` and no document default, an integral sets its
    // limits beside it and any other n-ary operator above and below:
    // `CT_MathPr` defaults `m:intLim` to `subSup` and `m:naryLim` to
    // `undOvr`, and PowerPoint 16.113 for Mac drew a displayed sum stating
    // neither with `i=1` under it and `m` over it (usecases lecture-en,
    // slide 4, and its four sibling decks in other scripts).
    let integral = chr.chars().any(|c| INTEGRALS.contains(c));
    let limits = val(pr, "m:limLoc")
        .map(str::to_string)
        .or_else(|| {
            if integral {
                defaults.int_lim.clone()
            } else {
                defaults.nary_lim.clone()
            }
        })
        .unwrap_or_else(|| if integral { "subSup" } else { "undOvr" }.to_string());
    // In text style PowerPoint sets the limits of every n-ary operator
    // beside it, and a sum whose limits it would put above and below in
    // display style stood where a `subSup` sum stands, its operand at the
    // same place (16.113 for Mac, 20 pt).
    let under_over = limits == "undOvr" && defaults.display;
    // An n-ary operator keeps its size unless `m:grow` lets it match the
    // operand.
    let grow = flag(pr, "m:grow").unwrap_or(false);
    let hide_sub = flag(pr, "m:subHide").unwrap_or(false);
    let hide_sup = flag(pr, "m:supHide").unwrap_or(false);

    // The attributes say outright what the operator is, so a reader does
    // not have to find the character in its own operator dictionary.
    //
    // The spacing is PowerPoint's, measured with Cambria Math at 20 pt in
    // left- and right-justified display paragraphs: nothing sits before the
    // operator, which starts its box; with its limits above and below, the
    // operand starts a thin space (1/6 em, 3.33 pt) after the operator or
    // its limits; with its limits beside it, the operand starts where the
    // limits end (0.2 pt later, against 3.9 pt for the dictionary's thin
    // space and the script space together). In text style an operator with
    // both limits hidden stands 0.15 em (2.75 pt measured at 20 pt) off its
    // operand; `typeset::boxes` spaces one whose limits stand beside it.
    let rspace = if under_over {
        NARY_GAP
    } else if hide_sub && hide_sup && !defaults.display {
        INLINE_NARY_GAP
    } else {
        "0"
    };
    let operator = MathElement::new("mo")
        .attr("form", "prefix")
        .attr("largeop", "true")
        .attr("stretchy", boolean(grow))
        .attr("movablelimits", boolean(under_over))
        .attr("lspace", "0")
        .attr("rspace", rspace)
        .attr("class", crate::typeset::NARY_CLASS)
        .text(chr)
        .node();

    // A limit is set with no space around its operators: PowerPoint 16.113
    // for Mac set the lower limit `i=1` of a sum 22.1 pt wide at 13 pt,
    // the width of its three glyphs alone.
    let sub = required_argument(node, "m:sub", defaults)?.without_operator_spacing();
    let sup = required_argument(node, "m:sup", defaults)?.without_operator_spacing();
    // The classes name what `typeset` sets itself: every n-ary operator
    // (`typeset::nary` lays out one in display style), and in text style
    // one whose limits stand beside it (`typeset::boxes` corrects its box).
    let beside = |element: MathElement| {
        if under_over {
            element
        } else {
            element.attr("class", crate::typeset::NARY_LIMITS_BESIDE_CLASS)
        }
    };
    let scripted = match (hide_sub, hide_sup) {
        (true, true) => operator,
        (true, false) => beside(MathElement::new(if under_over { "mover" } else { "msup" }))
            .child(operator)
            .child(sup)
            .node(),
        (false, true) => beside(MathElement::new(if under_over { "munder" } else { "msub" }))
            .child(operator)
            .child(sub)
            .node(),
        (false, false) => beside(MathElement::new(if under_over {
            "munderover"
        } else {
            "msubsup"
        }))
        .child(operator)
        .child(sub)
        .child(sup)
        .node(),
    };

    let operand =
        child(node, "m:e").ok_or_else(|| MathError::MathMl("m:nary has no m:e".into()))?;
    let mut row = MathElement::new("mrow")
        .child(scripted)
        .children(argument_nodes(operand, defaults)?);
    // Ordinary content after the operand stands a thin space off it, as
    // after any large operator: PowerPoint set a second `x` after the sum
    // of `x` 14.57 pt after the first, the letter's advance and italic
    // correction and 3.33 pt. An operator after it brings its own space.
    if followed_by_ordinary(node) {
        row = row.child(MathElement::new("mspace").attr("width", NARY_GAP).node());
    }
    Ok(row.node())
}

/// The space between an n-ary operator and its operand, and between the
/// operand and ordinary content after it: a thin space.
pub(super) const NARY_GAP: &str = "0.1667em";

/// The space after a text-style n-ary operator with both limits hidden,
/// the same room `typeset::boxes` leaves after one with limits beside it.
pub(super) const INLINE_NARY_GAP: &str = "0.15em";

/// Whether an OMML element is followed, in its own argument, by content
/// that is not an operator: anything but a run whose first character the
/// operator dictionary knows.
pub(super) fn followed_by_ordinary(node: Node<'_, '_>) -> bool {
    let Some(next) = node
        .next_siblings()
        .skip(1)
        .find(|n| is_math(*n) && !n.tag_name().name().ends_with("Pr"))
    else {
        return false;
    };
    if next.tag_name().name() != "r" {
        return true;
    }
    let text: String = named(next, "m:t").iter().filter_map(Node::text).collect();
    let Some(first) = text.chars().next() else {
        return false;
    };
    let first = first.to_string();
    [OpForm::Infix, OpForm::Prefix, OpForm::Postfix]
        .into_iter()
        .all(|form| op_lookup(&first, form).is_none())
}

/// `m:phant`: a phantom, which takes its content's space without drawing
/// it, and can zero any of the three measurements of that space.
pub(super) fn convert_phantom(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let pr = child(node, "m:phantPr");
    // A phantom is invisible unless `m:show` turns its content back on, and
    // `m:transp` makes it invisible again whatever `m:show` says.
    let visible = flag(pr, "m:show").unwrap_or(false) && !flag(pr, "m:transp").unwrap_or(false);
    let content = required_argument(node, "m:e", defaults)?;
    let inner = if visible {
        content
    } else {
        MathElement::new("mphantom").child(content).node()
    };

    // `m:zeroWid`, `m:zeroAsc` and `m:zeroDesc` each take one of the three
    // measurements of the space the phantom occupies down to nothing.
    let mut padded = MathElement::new("mpadded");
    let mut zeroed = false;
    for (setting, measurement) in [
        ("m:zeroWid", "width"),
        ("m:zeroAsc", "height"),
        ("m:zeroDesc", "depth"),
    ] {
        if flag(pr, setting).unwrap_or(false) {
            padded = padded.attr(measurement, "0");
            zeroed = true;
        }
    }
    if !zeroed {
        return Ok(inner);
    }
    Ok(padded.child(inner).node())
}

/// `m:rad`: a radical, with a degree unless `m:degHide` hides it or there
/// is none to show.
pub(super) fn convert_radical(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let hide_degree = flag(child(node, "m:radPr"), "m:degHide").unwrap_or(false);
    let degree = match child(node, "m:deg") {
        Some(deg) => argument_nodes(deg, defaults)?,
        None => Vec::new(),
    };
    let radicand =
        child(node, "m:e").ok_or_else(|| MathError::MathMl("m:rad has no m:e".into()))?;
    let content = argument_nodes(radicand, defaults)?;
    // The sign and its overbar take the `m:ctrlPr` colour, the radicand
    // its own (math.pptx slide 16).
    let sign_color = control_color(child(node, "m:radPr"));
    if hide_degree || degree.is_empty() {
        return Ok(MathElement::new("msqrt")
            .opt_attr("data-rule-color", sign_color)
            .children(content)
            .node());
    }
    Ok(MathElement::new("mroot")
        .opt_attr("data-rule-color", sign_color)
        .child(row(content))
        .child(row(degree))
        .node())
}

/// `m:sPre`: a base with a subscript and a superscript before it.
pub(super) fn convert_script_pre(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    Ok(MathElement::new("mmultiscripts")
        .child(required_argument(node, "m:e", defaults)?)
        .child(MathElement::new("mprescripts").node())
        .child(required_argument(node, "m:sub", defaults)?)
        .child(required_argument(node, "m:sup", defaults)?)
        .node())
}

/// `m:sSub`: a subscript.
pub(super) fn convert_subscript(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    Ok(MathElement::new("msub")
        .child(required_argument(node, "m:e", defaults)?)
        .child(required_argument(node, "m:sub", defaults)?)
        .node())
}

/// `m:sSup`: a superscript.
pub(super) fn convert_superscript(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    Ok(MathElement::new("msup")
        .child(required_argument(node, "m:e", defaults)?)
        .child(required_argument(node, "m:sup", defaults)?)
        .node())
}

/// `m:sSubSup`: a subscript and a superscript.
///
/// `m:alnScr` aligns the two above one another, which is what `<msubsup>`
/// does. Turning it off staggers them, and the MathML for that is a
/// superscript on a subscripted base.
pub(super) fn convert_sub_superscript(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let aligned = flag(child(node, "m:sSubSupPr"), "m:alnScr").unwrap_or(true);
    let base = required_argument(node, "m:e", defaults)?;
    let sub = required_argument(node, "m:sub", defaults)?;
    let sup = required_argument(node, "m:sup", defaults)?;
    if aligned {
        return Ok(MathElement::new("msubsup")
            .child(base)
            .child(sub)
            .child(sup)
            .node());
    }
    Ok(MathElement::new("msup")
        .child(MathElement::new("msub").child(base).child(sub).node())
        .child(sup)
        .node())
}
