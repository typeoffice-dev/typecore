//! The OMML structures from `m:acc` to `m:func`, in the schema's order: accents, bars,
//! border boxes, boxes, delimiters, equation arrays, fractions and functions.

use super::*;

/// `m:acc`: an accent above the base, which MathML writes as an accented
/// overscript.
pub(super) fn convert_accent(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let chr = val(child(node, "m:accPr"), "m:chr").unwrap_or(DEFAULT_ACCENT);
    Ok(MathElement::new("mover")
        .attr("accent", "true")
        .child(required_argument(node, "m:e", defaults)?)
        .child(MathElement::new("mo").text(chr).node())
        .node())
}

/// `m:bar`: a bar above or below the base, which MathML writes as the
/// overline or the combining low line in an accented script.
pub(super) fn convert_bar(node: Node<'_, '_>, defaults: &Defaults) -> Result<MathNode, MathError> {
    let top = val(child(node, "m:barPr"), "m:pos") == Some("top");
    let (element, bar) = if top {
        ("mover", OVERBAR)
    } else {
        ("munder", UNDERBAR)
    };
    Ok(MathElement::new(element)
        .attr("accent", "true")
        .child(required_argument(node, "m:e", defaults)?)
        .child(MathElement::new("mo").text(bar).node())
        .node())
}

/// `m:borderBox`: a box whose edges and strike-throughs `m:borderBoxPr`
/// names, which MathML writes as an enclosure notation.
pub(super) fn convert_border_box(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let pr = child(node, "m:borderBoxPr");
    let mut notation: Vec<&'static str> = Vec::new();
    // Every edge is drawn unless its `m:hide...` takes it away.
    for (setting, edge) in [
        ("m:hideTop", "top"),
        ("m:hideBot", "bottom"),
        ("m:hideLeft", "left"),
        ("m:hideRight", "right"),
    ] {
        if !flag(pr, setting).unwrap_or(false) {
            notation.push(edge);
        }
    }
    if notation.len() == 4 {
        notation = vec!["box"];
    }
    for (setting, strike) in [
        ("m:strikeH", "horizontalstrike"),
        ("m:strikeV", "verticalstrike"),
        ("m:strikeBLTR", "updiagonalstrike"),
        ("m:strikeTLBR", "downdiagonalstrike"),
    ] {
        if flag(pr, setting).unwrap_or(false) {
            notation.push(strike);
        }
    }
    Ok(MathElement::new("menclose")
        .attr("notation", notation.join(" "))
        .child(required_argument(node, "m:e", defaults)?)
        .node())
}

/// `m:box`: a logical grouping.
///
/// The three settings of `m:boxPr` qualify how the box breaks and spaces
/// rather than what it holds: `m:opEmu` gives it an operator's spacing,
/// `m:noBreak` keeps it on one line and `m:diff` marks it as a
/// differential. A box that emulates an operator is a row, carrying the
/// settings as class tokens, which MathML Core inherits from HTML and a
/// reader that styles nothing ignores; any other box is its content.
pub(super) fn convert_box(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<Vec<MathNode>, MathError> {
    let pr = child(node, "m:boxPr");
    let mut classes: Vec<&'static str> = Vec::new();
    for (setting, token) in [
        ("m:opEmu", "omml-operator-emulator"),
        ("m:noBreak", "omml-no-break"),
        ("m:diff", "omml-differential"),
    ] {
        if flag(pr, setting).unwrap_or(false) {
            classes.push(token);
        }
    }
    let mut nodes = break_and_align(pr)?;
    nodes.extend(argument_nodes(
        child(node, "m:e").ok_or_else(|| MathError::MathMl("m:box has no m:e".into()))?,
        defaults,
    )?);
    // A box that emulates an operator is one piece of the row. Any other
    // box spaces its content as the row around it would: PowerPoint 16.113
    // sets the `+` opening a `m:noBreak` box `+b` after `a` with a binary
    // operator's space before it (math.pptx slide 13), so its content is
    // spliced into the row rather than grouped.
    if !flag(pr, "m:opEmu").unwrap_or(false) {
        return Ok(nodes);
    }
    Ok(vec![
        MathElement::new("mrow")
            .opt_attr("class", (!classes.is_empty()).then(|| classes.join(" ")))
            .children(nodes)
            .node(),
    ])
}

/// `m:d`: a delimited expression, which MathML writes as a row between two
/// fence operators.
pub(super) fn convert_delimiter(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let pr = child(node, "m:dPr");
    let open = val(pr, "m:begChr").unwrap_or("(");
    let close = val(pr, "m:endChr").unwrap_or(")");
    let separator = val(pr, "m:sepChr").unwrap_or("|");
    // A delimiter grows to its content unless `m:grow` is turned off.
    let grow = flag(pr, "m:grow").unwrap_or(true);
    // `m:shp` says whether the delimiter is centred on the maths axis or
    // matched to the content, which MathML calls symmetry.
    let symmetric = val(pr, "m:shp").map(|shape| shape == "centered");

    let arguments = named(node, "m:e");
    if arguments.is_empty() {
        return Err(MathError::MathMl("m:d has no m:e".into()));
    }
    let mut nodes = vec![fence(open, "prefix", grow, symmetric)];
    for (index, argument) in arguments.iter().enumerate() {
        if index > 0 {
            nodes.push(fence(separator, "infix", false, None));
        }
        if arguments.len() == 1 {
            nodes.extend(argument_nodes(*argument, defaults)?);
        } else {
            nodes.push(row(argument_nodes(*argument, defaults)?));
        }
    }
    nodes.push(fence(close, "postfix", grow, symmetric));
    // The class marks the row as an OMML delimiter, whose fences the
    // typesetter sizes by the rule PowerPoint gives `m:d` rather than by
    // the generic stretch rule (see `crate::typeset::delimiter`).
    Ok(MathElement::new("mrow")
        .attr("class", crate::typeset::DELIMITER_CLASS)
        .children(nodes)
        .node())
}

/// One fence or separator operator of `m:d`.
pub(super) fn fence(
    chr: &str,
    form: &'static str,
    grow: bool,
    symmetric: Option<bool>,
) -> MathNode {
    MathElement::new("mo")
        .attr("form", form)
        .attr("fence", "true")
        .attr("stretchy", boolean(grow))
        .opt_attr("symmetric", symmetric.map(boolean))
        .text(chr)
        .node()
}

/// `m:eqArr`: an equation array, which MathML writes as a one-column table.
pub(super) fn convert_eq_array(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let pr = child(node, "m:eqArrPr");
    // PowerPoint 16.113 sets an equation array's rows as lines, one line
    // pitch apart with no padding, and draws `m:rSpRule`, `m:rSp`,
    // `m:maxDist` and `m:objDist` no differently from their absence
    // (math.pptx slides 8 and 9), so none of them reaches the table.
    let mut table = MathElement::new("mtable")
        .attr("data-stack", "lines")
        .opt_attr("align", val(pr, "m:baseJc").and_then(array_alignment));
    let arguments = named(node, "m:e");
    if arguments.is_empty() {
        return Err(MathError::MathMl("m:eqArr has no m:e".into()));
    }
    // `&` in a row marks where the rows align: PowerPoint 16.113 draws no
    // glyph for it and stands every row's `&` at one x (math.pptx slide
    // 9). Each `&` therefore starts a new cell, the cells before an
    // alignment point aligned right and after it left.
    let mut rows = Vec::with_capacity(arguments.len());
    for argument in arguments {
        rows.push(split_at_alignment_points(argument_nodes(
            argument, defaults,
        )?));
    }
    let columns = rows.iter().map(Vec::len).max().unwrap_or(1);
    if columns > 1 {
        let align: Vec<&str> = (0..columns)
            .map(|c| if c % 2 == 0 { "right" } else { "left" })
            .collect();
        table = table.attr("columnalign", align.join(" "));
    }
    for cells in rows {
        let mut row_element = MathElement::new("mtr");
        for cell in cells {
            row_element = row_element.child(MathElement::new("mtd").children(cell).node());
        }
        table = table.child(row_element.node());
    }
    Ok(table.node())
}

/// `nodes` split into the stretches between its `&` alignment points. A
/// token holding `&` among other characters is split around it; an
/// operator that opens a stretch after one keeps the infix form it had in
/// the row, so `x&=1` spaces its `=` as `x=1` does.
pub(super) fn split_at_alignment_points(nodes: Vec<MathNode>) -> Vec<Vec<MathNode>> {
    let mut cells: Vec<Vec<MathNode>> = vec![Vec::new()];
    for node in nodes {
        let MathNode::Element(element) = node else {
            if let Some(cell) = cells.last_mut() {
                cell.push(node);
            }
            continue;
        };
        let Some(text) = element.only_text().filter(|t| t.contains('&')) else {
            if let Some(cell) = cells.last_mut() {
                cell.push(MathNode::Element(element));
            }
            continue;
        };
        let pieces: Vec<String> = text.split('&').map(str::to_string).collect();
        for (i, piece) in pieces.iter().enumerate() {
            if i > 0 {
                cells.push(Vec::new());
            }
            if piece.is_empty() {
                continue;
            }
            let mut part = element.with_text(piece.clone());
            if i > 0 && element.name == "mo" {
                part = part.attr("form", "infix");
            }
            if let Some(cell) = cells.last_mut() {
                cell.push(part.node());
            }
        }
    }
    // An operator opening a stretch after an alignment point spaces as the
    // infix it is in the row.
    for cell in cells.iter_mut().skip(1) {
        if let Some(MathNode::Element(first)) = cell.first_mut()
            && first.name == "mo"
            && !first.has_attr("form")
        {
            let replaced = mem::replace(first, MathElement::new("mo"));
            *first = replaced.attr("form", "infix");
        }
    }
    cells
}

/// `m:f`: a fraction, whose `m:type` says whether it has a bar, a skewed
/// bar, no bar, or is written on one line.
pub(super) fn convert_fraction(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let kind = val(child(node, "m:fPr"), "m:type").unwrap_or("bar");
    let numerator = required_argument(node, "m:num", defaults)?;
    let denominator = required_argument(node, "m:den", defaults)?;
    if kind == "lin" {
        // PowerPoint 16.113 writes a linear fraction with U+2044 FRACTION
        // SLASH, set with no space on either side (math.pptx slide 1).
        return Ok(MathElement::new("mrow")
            .child(numerator)
            .child(
                MathElement::new("mo")
                    .attr("lspace", "0")
                    .attr("rspace", "0")
                    .text("\u{2044}")
                    .node(),
            )
            .child(denominator)
            .node());
    }
    // PowerPoint 16.113 draws a fraction's bar in its `m:ctrlPr` colour
    // and the numerator and denominator in their own (math.pptx slide 16).
    let mut fraction =
        MathElement::new("mfrac").opt_attr("data-rule-color", control_color(child(node, "m:fPr")));
    match kind {
        "noBar" => fraction = fraction.attr("linethickness", "0"),
        "skw" => fraction = fraction.attr("bevelled", "true"),
        // `bar` is the fraction MathML draws by default; an unknown value
        // takes the same default rather than failing the equation.
        _ => {}
    }
    // `m:smallFrac` sets every fraction at script size, which MathML gets
    // by leaving display style off.
    if defaults.small_frac {
        fraction = fraction.attr("displaystyle", "false");
    }
    Ok(fraction.child(numerator).child(denominator).node())
}

/// `m:func`: a function name applied to an argument.
pub(super) fn convert_function(
    node: Node<'_, '_>,
    defaults: &Defaults,
) -> Result<MathNode, MathError> {
    let naming = Defaults {
        function_name: true,
        ..defaults.clone()
    };
    let name = required_argument(node, "m:fName", &naming)?;
    let argument =
        child(node, "m:e").ok_or_else(|| MathError::MathMl("m:func has no m:e".into()))?;
    // PowerPoint 16.113 sets a sixth of an em, a thin space, between a
    // function's name and its argument: 3.98 pt at 24 pt between `sin`
    // and `x` (math.pptx slide 16).
    Ok(MathElement::new("mrow")
        .child(name)
        .child(
            MathElement::new("mo")
                .attr("lspace", "0")
                .attr("rspace", "0.1667em")
                .text(FUNCTION_APPLICATION)
                .node(),
        )
        .children(argument_nodes(argument, defaults)?)
        .node())
}
