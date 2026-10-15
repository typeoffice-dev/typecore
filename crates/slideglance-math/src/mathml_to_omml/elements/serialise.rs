// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.

//! An OMML node tree written out as OMML markup.

use super::*;

impl OmmlNode {
    // -- text access --------------------------------------------------------

    /// Return the raw text of a `Run` node, or empty string otherwise.
    pub fn text(&self) -> &str {
        match self {
            OmmlNode::Run { text, .. } => text.as_str(),
            _ => "",
        }
    }

    // -- predicates ---------------------------------------------------------

    /// Whether this node is "space-like" per MathML spec.
    pub fn is_space_like(&self) -> bool {
        match self {
            OmmlNode::Run { kind, .. } => matches!(kind, RunKind::MText | RunKind::MSpace),
            OmmlNode::Row { children } => children.iter().all(OmmlNode::is_space_like),
            OmmlNode::Style { content } | OmmlNode::Padded { content } => content.is_space_like(),
            OmmlNode::Phantom { content } => content.is_space_like(),
            OmmlNode::Empty => true,
            _ => false,
        }
    }

    /// Return a reference to the core embellished operator, if any.
    pub fn embellished_op(&self) -> Option<&OmmlNode> {
        match self {
            OmmlNode::Run {
                kind: RunKind::Mo, ..
            } => Some(self),
            OmmlNode::Row { children } => {
                let mut first_emb: Option<&OmmlNode> = None;
                for child in children {
                    if child.is_space_like() {
                        continue;
                    }
                    let emb = child.embellished_op();
                    if emb.is_none() || first_emb.is_some() {
                        return None;
                    }
                    first_emb = emb;
                }
                first_emb
            }
            OmmlNode::Sub { .. }
            | OmmlNode::Sup { .. }
            | OmmlNode::SubSup { .. }
            | OmmlNode::Under { .. }
            | OmmlNode::Over { .. }
            | OmmlNode::UnderOver { .. }
            | OmmlNode::Accent { .. }
            | OmmlNode::Frac { .. }
            | OmmlNode::MultiScripts { .. }
            | OmmlNode::Phantom { .. } => Some(self),
            OmmlNode::Style { content } | OmmlNode::Padded { content } => content.embellished_op(),
            _ => None,
        }
    }

    // -- OMML serialisation -------------------------------------------------

    /// Serialise this node to an OMML XML string.
    #[allow(clippy::too_many_lines)] // One arm per node kind.
    pub fn to_omml(&self) -> String {
        match self {
            OmmlNode::Run {
                kind,
                text,
                style,
                attrs,
            } => {
                // A break reaches OMML as the properties of the run that
                // opens the next line, written by the equation's own row
                // ([`top_level_sequence`]); one nested in a structure
                // breaks nothing, as PowerPoint 16.113 does not break a
                // line inside a box.
                if line_break_of(self).is_some() {
                    return String::new();
                }
                run_to_omml(*kind, text, style, attrs, None)
            }

            OmmlNode::Row { children } => {
                if children.is_empty() {
                    return String::new();
                }
                let inner: String = children.iter().map(to_box).collect();
                format!("<m:box><m:e>{inner}</m:e></m:box>")
            }

            OmmlNode::Frac { num, den, attrs } => {
                let props = frac_props(attrs);
                let num_s = to_math_arg(num);
                let den_s = to_math_arg(den);
                format!("<m:f>{props}<m:num>{num_s}</m:num><m:den>{den_s}</m:den></m:f>")
            }

            OmmlNode::Sqrt { content } => {
                let elem = to_element(content);
                format!("<m:rad>{elem}</m:rad>")
            }

            OmmlNode::Root { degree, content } => {
                let deg = to_math_arg(degree);
                let elem = to_element(content);
                format!("<m:rad><m:deg>{deg}</m:deg>{elem}</m:rad>")
            }

            OmmlNode::Sub { base, sub } => scripted("sSub", base, &[("sub", sub)]),
            OmmlNode::Sup { base, sup } => scripted("sSup", base, &[("sup", sup)]),
            OmmlNode::SubSup { base, sub, sup } => {
                scripted("sSubSup", base, &[("sub", sub), ("sup", sup)])
            }
            OmmlNode::Under { base, under } => scripted("limLow", base, &[("lim", under)]),
            OmmlNode::Over { base, over } => scripted("limUpp", base, &[("lim", over)]),
            OmmlNode::UnderOver { base, under, over } => {
                let upper = scripted("limUpp", base, &[("lim", over)]);
                let under_s = to_math_arg(under);
                format!("<m:limLow><m:e>{upper}</m:e><m:lim>{under_s}</m:lim></m:limLow>")
            }

            OmmlNode::Delimited {
                open,
                close,
                separators,
                children,
            } => delimited_to_omml(open, close, separators, children),

            OmmlNode::Enclose { content } => {
                let elem = to_element(content);
                format!("<m:borderBox>{elem}</m:borderBox>")
            }

            OmmlNode::Phantom { content } => {
                let elem = to_element(content);
                format!("<m:phant><m:phantPr><m:show m:val=\"0\"/></m:phantPr>{elem}</m:phant>")
            }

            OmmlNode::Style { content } | OmmlNode::Padded { content } => {
                // Pass-through: just render the inner content
                content.to_omml()
            }

            OmmlNode::Matrix { rows } => matrix_to_omml(rows),

            OmmlNode::Action { selected } => selected.to_omml(),

            OmmlNode::MultiScripts {
                base,
                post_pairs,
                pre_pairs,
            } => multiscripts_to_omml(base, post_pairs, pre_pairs),

            OmmlNode::Nary {
                chr,
                sub,
                sup,
                content,
                lim_loc,
            } => {
                let sub_s = to_math_arg(sub);
                let sup_s = to_math_arg(sup);
                let elem = to_element(content);
                let chr_s = escape_text(chr);
                format!(
                    "<m:nary><m:naryPr><m:chr m:val=\"{chr_s}\"/><m:limLoc m:val=\"{lim_loc}\"/></m:naryPr><m:sub>{sub_s}</m:sub><m:sup>{sup_s}</m:sup>{elem}</m:nary>"
                )
            }

            OmmlNode::GroupChr { chr, pos, content } => {
                let elem = to_element(content);
                let chr_s = escape_text(chr);
                format!(
                    "<m:groupChr><m:groupChrPr><m:chr m:val=\"{chr_s}\"/><m:pos m:val=\"{pos}\"/></m:groupChrPr>{elem}</m:groupChr>"
                )
            }

            OmmlNode::Accent { chr, content } => {
                let elem = to_element(content);
                let chr_s = escape_text(chr);
                format!("<m:acc><m:accPr><m:chr m:val=\"{chr_s}\"/></m:accPr>{elem}</m:acc>")
            }

            OmmlNode::Math { children } => {
                format!("<m:oMath>{}</m:oMath>", top_level_sequence(children))
            }

            OmmlNode::Empty => String::new(),
        }
    }
}

/// `<m:TAG><m:e>base</m:e><m:NAME>arg</m:NAME>...</m:TAG>`: the shape every
/// script and limit element shares.
fn scripted(tag: &str, base: &OmmlNode, args: &[(&str, &OmmlNode)]) -> String {
    let mut out = format!("<m:{tag}>{}", to_element(base));
    for (name, node) in args {
        // Writing into a String cannot fail; the result is discarded.
        let _ = write!(out, "<m:{name}>{}</m:{name}>", to_math_arg(node));
    }
    out.push_str("</m:");
    out.push_str(tag);
    out.push('>');
    out
}

/// A manual line break: the operator of the first line the new line starts
/// under (`m:alnAt`), or `None` for a plain break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineBreak {
    /// The number of the operator on the first line the new line is aligned
    /// under, from 1 to 255.
    pub align_at: Option<u16>,
}

/// The manual line break `node` stands for, when it is one.
///
/// MathML spells a manual break `<mspace linebreak="newline"/>`, and
/// `data-alnat` carries the `m:alnAt` of the OMML break, the number of the
/// operator on the first line that the new line starts under. A value
/// outside the 1 to 255 the schema allows names no point.
pub fn line_break_of(node: &OmmlNode) -> Option<LineBreak> {
    let OmmlNode::Run {
        kind: RunKind::MSpace,
        attrs,
        ..
    } = node
    else {
        return None;
    };
    if attrs.get("linebreak").map(String::as_str) != Some("newline") {
        return None;
    }
    let align_at = attrs
        .get("data-alnat")
        .and_then(|raw| raw.trim().parse::<u16>().ok())
        .filter(|point| (1..=255).contains(point));
    Some(LineBreak { align_at })
}

/// The children of an equation's top-level row, with each manual break
/// written as `m:brk` in the properties of the run it opens a line with.
///
/// OMML holds a break only in a run's properties, and the line starts
/// with that run. A break that stands before something that is not a run
/// (a fraction, a radical) is written on an empty run of its own, and a
/// break with nothing after it breaks nothing and is dropped.
fn top_level_sequence(children: &[OmmlNode]) -> String {
    let mut out = String::new();
    let mut pending: Option<LineBreak> = None;
    for child in children {
        if let Some(line_break) = line_break_of(child) {
            if let Some(earlier) = pending.replace(line_break) {
                out.push_str(&break_run(earlier));
            }
            continue;
        }
        match (pending.take(), child) {
            (
                Some(line_break),
                OmmlNode::Run {
                    kind,
                    text,
                    style,
                    attrs,
                },
            ) => out.push_str(&run_to_omml(*kind, text, style, attrs, Some(line_break))),
            (Some(line_break), other) => {
                out.push_str(&break_run(line_break));
                out.push_str(&to_box(other));
            }
            (None, other) => out.push_str(&to_box(other)),
        }
    }
    out
}

/// An empty run that carries only a break.
fn break_run(line_break: LineBreak) -> String {
    run_to_omml(
        RunKind::MSpace,
        "",
        &RunStyle::default(),
        &Attrs::new(),
        Some(line_break),
    )
}

/// One `m:r`. `line_break` writes the run's `m:brk`, aligned under the first
/// line's `n`th operator (`m:alnAt`) when it names one.
fn run_to_omml(
    kind: RunKind,
    text: &str,
    style: &RunStyle,
    attrs: &Attrs,
    line_break: Option<LineBreak>,
) -> String {
    let display_text = if kind == RunKind::Ms {
        let lquote = attrs.get("lquote").map_or("\"", String::as_str);
        let rquote = attrs.get("rquote").map_or("\"", String::as_str);
        escape_text(&format!("{lquote}{text}{rquote}"))
    } else {
        escape_text(text)
    };
    // A run's properties pick the alphabet, the weight and the slope of its
    // glyphs, so a run left with no text after `escape_text` dropped its
    // invisible operators (U+2061 to U+2064) has nothing for them to act on.
    // Writing them anyway puts a style in the file that no reader can honour:
    // MathML spells such a run `<mspace/>`, which carries no `mathvariant`.
    let mut props_inner = if display_text.is_empty() {
        String::new()
    } else {
        style.to_omml_inner()
    };
    // `CT_RPR` puts the break after the style, so the style is written
    // first.
    match line_break {
        Some(LineBreak {
            align_at: Some(align_at),
        }) => {
            // Writing into a String cannot fail; the result is discarded.
            let _ = write!(props_inner, "<m:brk m:alnAt=\"{align_at}\"/>");
        }
        Some(LineBreak { align_at: None }) => props_inner.push_str("<m:brk/>"),
        None => {}
    }
    let run_prop = if props_inner.is_empty() {
        String::new()
    } else {
        format!("<m:rPr>{props_inner}</m:rPr>")
    };
    format!("<m:r>{run_prop}<m:t>{display_text}</m:t></m:r>")
}

fn delimited_to_omml(open: &str, close: &str, separators: &str, children: &[OmmlNode]) -> String {
    let beg = xml_escape(open);
    let end = xml_escape(close);
    let seps: Vec<char> = separators.chars().filter(|c| !c.is_whitespace()).collect();

    let elem_str = if children.len() > 1 && !seps.is_empty() {
        // Interleave children with separator runs; a row with more gaps than
        // separators repeats the last separator, as MathML prescribes.
        let mut parts = Vec::with_capacity(children.len() * 2);
        for (idx, child) in children.iter().enumerate() {
            if idx > 0
                && let Some(sep_ch) = seps.get(idx - 1).or_else(|| seps.last())
            {
                parts.push(OmmlNode::Run {
                    kind: RunKind::Mo,
                    text: sep_ch.to_string(),
                    style: RunStyle::default(),
                    attrs: Attrs::new(),
                });
            }
            parts.push(child.clone());
        }
        let combined = OmmlNode::Row { children: parts };
        to_element_from_children(&[combined])
    } else {
        to_element_from_children(children)
    };

    format!(
        "<m:d><m:dPr><m:begChr m:val=\"{beg}\"/><m:endChr m:val=\"{end}\"/></m:dPr>{elem_str}</m:d>"
    )
}

fn matrix_to_omml(rows: &[Vec<OmmlNode>]) -> String {
    let max_cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = String::from("<m:m>");
    for row in rows {
        out.push_str("<m:mr>");
        for cell in row {
            out.push_str(&to_element(cell));
        }
        // Pad short rows
        for _ in row.len()..max_cols {
            out.push_str("<m:e></m:e>");
        }
        out.push_str("</m:mr>");
    }
    out.push_str("</m:m>");
    out
}

fn multiscripts_to_omml(
    base: &OmmlNode,
    post_pairs: &[(OmmlNode, OmmlNode)],
    pre_pairs: &[(OmmlNode, OmmlNode)],
) -> String {
    // Build from inside out: base -> post-scripts -> pre-scripts
    let mut result = base.to_omml();
    for (postsub, postsup) in post_pairs {
        let sub_s = to_math_arg(postsub);
        let sup_s = to_math_arg(postsup);
        let inner = wrap_element(&result);
        result =
            format!("<m:sSubSup>{inner}<m:sub>{sub_s}</m:sub><m:sup>{sup_s}</m:sup></m:sSubSup>");
    }
    if pre_pairs.is_empty() {
        let inner = wrap_element(&result);
        return format!("<m:sPre>{inner}</m:sPre>");
    }
    for (presub, presup) in pre_pairs.iter().rev() {
        let sub_s = to_math_arg(presub);
        let sup_s = to_math_arg(presup);
        let inner = wrap_element(&result);
        result = format!("<m:sPre><m:sub>{sub_s}</m:sub><m:sup>{sup_s}</m:sup>{inner}</m:sPre>");
    }
    result
}

// ---------------------------------------------------------------------------
// Helper functions mirroring Python's to_box / to_element / to_math_arg
// ---------------------------------------------------------------------------

/// Wrap a node in `<m:box>` if it is an `Element`-like (Row), otherwise
/// just serialise it. Mirrors Python `to_box`.
pub fn to_box(node: &OmmlNode) -> String {
    match node {
        OmmlNode::Row { children } => {
            let inner: String = children.iter().map(to_box).collect();
            format!("<m:box><m:e>{inner}</m:e></m:box>")
        }
        _ => node.to_omml(),
    }
}

/// Wrap a node inside `<m:e>...</m:e>`. Mirrors Python `to_element`.
pub fn to_element(node: &OmmlNode) -> String {
    match node {
        OmmlNode::Row { children } => {
            let inner: String = children.iter().map(to_box).collect();
            format!("<m:e>{inner}</m:e>")
        }
        _ => format!("<m:e>{}</m:e>", to_box(node)),
    }
}

/// Produce `<m:e>` from a slice of children.
fn to_element_from_children(children: &[OmmlNode]) -> String {
    let inner: String = children.iter().map(to_box).collect();
    format!("<m:e>{inner}</m:e>")
}

/// Wrap raw OMML string in `<m:e>`.
fn wrap_element(omml: &str) -> String {
    format!("<m:e>{omml}</m:e>")
}

/// Extract the "math arg" content of a node: if it is a Row, emit each
/// child boxed; otherwise emit the node directly. Mirrors Python
/// `to_math_arg`.
pub fn to_math_arg(node: &OmmlNode) -> String {
    match node {
        OmmlNode::Row { children } => children.iter().map(to_box).collect(),
        _ => node.to_omml(),
    }
}

// ---------------------------------------------------------------------------
// Fraction properties helper
// ---------------------------------------------------------------------------

fn frac_props(attrs: &Attrs) -> String {
    if let Some(thickness) = attrs.get("linethickness") {
        let t = thickness.trim();
        // "0", "0px", "0em", etc. -> noBar
        let zero = t.starts_with('0')
            && t.chars()
                .nth(1)
                .is_none_or(|c| !(c.is_ascii_digit() || c == '.'));
        if zero {
            return "<m:fPr><m:type m:val=\"noBar\"/></m:fPr>".to_string();
        }
    }
    if attrs.get("bevelled").map(String::as_str) == Some("true") {
        return "<m:fPr><m:type m:val=\"skw\"/></m:fPr>".to_string();
    }
    String::new()
}
