// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.

//! The frame an open MathML element collects its children in, and the OMML node each
//! frame becomes when its element closes.

use super::*;

/// Frame on the builder stack, representing an open MathML element.
pub(super) enum Frame {
    /// `<math>`: top-level
    Math(Vec<OmmlNode>),
    /// `<mrow>`
    Row(Vec<OmmlNode>),
    /// Token element: mi, mn, mo, mtext, mspace, ms
    Token(RunKind, String, Attrs),
    /// `<mfrac>`
    Frac(Vec<OmmlNode>, Attrs),
    /// `<msqrt>`
    Sqrt(Vec<OmmlNode>),
    /// `<mroot>`
    Root(Vec<OmmlNode>),
    /// `<msub>`
    Sub(Vec<OmmlNode>),
    /// `<msup>`
    Sup(Vec<OmmlNode>),
    /// `<msubsup>`
    SubSup(Vec<OmmlNode>),
    /// `<munder>`
    Under(Vec<OmmlNode>),
    /// `<mover>`
    Over(Vec<OmmlNode>, Attrs),
    /// `<munderover>`
    UnderOver(Vec<OmmlNode>),
    /// `<mfenced>`
    Fenced(Vec<OmmlNode>, Attrs),
    /// `<mstyle>`
    Style(Vec<OmmlNode>),
    /// `<mpadded>`
    Padded(Vec<OmmlNode>),
    /// `<mphantom>`
    Phantom(Vec<OmmlNode>),
    /// `<menclose>`
    Enclose(Vec<OmmlNode>),
    /// `<mtable>`
    Table(Vec<Vec<OmmlNode>>),
    /// `<mtr>` or `<mlabeledtr>`
    TableRow(Vec<OmmlNode>),
    /// `<mtd>`
    TableData(Vec<OmmlNode>),
    /// `<maction>`
    Action(Vec<OmmlNode>, Attrs),
    /// `<mmultiscripts>`
    MultiScripts(Vec<OmmlNode>, Option<Vec<OmmlNode>>),
    /// Ignored element (annotation, annotation-xml, unknown elements)
    Ignored(usize),
    /// `<none/>`
    None_,
    /// `<mprescripts/>`
    PreScripts,
}

pub(super) fn structure(msg: String) -> MathError {
    MathError::MathMl(msg)
}

pub(super) fn take_two(
    children: Vec<OmmlNode>,
    element: &str,
) -> Result<(OmmlNode, OmmlNode), MathError> {
    let count = children.len();
    let mut it = children.into_iter();
    match (it.next(), it.next()) {
        (Some(a), Some(b)) => Ok((a, b)),
        _ => Err(structure(format!(
            "{element} expects 2+ children, got {count}"
        ))),
    }
}

pub(super) fn take_three(
    children: Vec<OmmlNode>,
    element: &str,
) -> Result<(OmmlNode, OmmlNode, OmmlNode), MathError> {
    let count = children.len();
    let mut it = children.into_iter();
    match (it.next(), it.next(), it.next()) {
        (Some(a), Some(b), Some(c)) => Ok((a, b, c)),
        _ => Err(structure(format!(
            "{element} expects 3+ children, got {count}"
        ))),
    }
}

pub(super) fn exactly_two(
    children: Vec<OmmlNode>,
    element: &str,
) -> Result<(OmmlNode, OmmlNode), MathError> {
    if children.len() != 2 {
        return Err(structure(format!(
            "{element} expects 2 children, got {}",
            children.len()
        )));
    }
    take_two(children, element)
}

pub(super) fn finish_token(kind: RunKind, text: String, attrs: Attrs) -> OmmlNode {
    let style = match kind {
        RunKind::Mi => {
            let default = if text.trim().chars().count() == 1 {
                "italic"
            } else {
                "normal"
            };
            make_run_style(&attrs, default)
        }
        RunKind::Mn | RunKind::Mo => make_run_style(&attrs, "normal"),
        RunKind::MText | RunKind::Ms => {
            let variant = attrs.get("mathvariant").map(String::as_str);
            if variant.is_none() || variant == Some("normal") {
                RunStyle {
                    script: None,
                    style: None,
                    nor: true,
                }
            } else {
                make_run_style(&attrs, "normal")
            }
        }
        RunKind::MSpace => RunStyle::default(),
    };
    OmmlNode::Run {
        kind,
        text,
        style,
        attrs,
    }
}

pub(super) fn finish_under(base: OmmlNode, underscript: OmmlNode) -> OmmlNode {
    // A stretchy accent below becomes a group character.
    if is_stretch_accent(&underscript) {
        return OmmlNode::GroupChr {
            chr: underscript.text().to_string(),
            pos: "bot".to_string(),
            content: Box::new(base),
        };
    }
    OmmlNode::Under {
        base: Box::new(base),
        under: Box::new(underscript),
    }
}

/// An overscript is, in order: an accent character (`\hat`, `\bar`,
/// `\vec`, and their wide forms) that becomes `<m:acc>` with its combining
/// mark; a stretchy dictionary accent (`\overbrace`) that becomes a group
/// character; any other character the dictionary or the element's `accent`
/// attribute marks as an accent, again `<m:acc>`; anything else, an upper
/// limit.
pub(super) fn finish_over(base: OmmlNode, overscript: OmmlNode, attrs: &Attrs) -> OmmlNode {
    let accent = |chr: char| OmmlNode::Accent {
        chr: chr.to_string(),
        content: Box::new(base.clone()),
    };
    let single = single_char(&overscript);
    if let Some(chr) = single.and_then(|(ch, _)| combining_accent(ch)) {
        return accent(chr);
    }
    if is_stretch_accent(&overscript) {
        return OmmlNode::GroupChr {
            chr: overscript.text().to_string(),
            pos: "top".to_string(),
            content: Box::new(base),
        };
    }
    if let Some((ch, run_attrs)) = single {
        let flagged = bool_attr(attrs, "accent") == Some(true);
        if flagged || resolve_op_attrs(&ch.to_string(), "postfix", run_attrs).accent {
            return accent(ch);
        }
    }
    OmmlNode::Over {
        base: Box::new(base),
        over: Box::new(overscript),
    }
}

pub(super) fn finish_fenced(children: Vec<OmmlNode>, attrs: &Attrs) -> OmmlNode {
    let attr_or = |key: &str, default: &str| {
        attrs
            .get(key)
            .cloned()
            .unwrap_or_else(|| default.to_string())
    };
    OmmlNode::Delimited {
        open: attr_or("open", "("),
        close: attr_or("close", ")"),
        separators: attr_or("separators", ","),
        children,
    }
}

pub(super) fn finish_action(children: Vec<OmmlNode>, attrs: &Attrs) -> Result<OmmlNode, MathError> {
    if children.is_empty() {
        return Err(structure("maction with no children".into()));
    }
    let action_type = attrs.get("actiontype").map_or("toggle", String::as_str);
    let idx = if action_type == "toggle" {
        let sel: usize = attrs
            .get("selection")
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        sel.saturating_sub(1).min(children.len() - 1)
    } else {
        0
    };
    let selected = children
        .into_iter()
        .nth(idx)
        .ok_or_else(|| structure("maction selection out of range".into()))?;
    Ok(OmmlNode::Action {
        selected: Box::new(selected),
    })
}

pub(super) fn script_pairs(scripts: Vec<OmmlNode>) -> Vec<(OmmlNode, OmmlNode)> {
    let mut pairs = Vec::with_capacity(scripts.len().div_ceil(2));
    let mut it = scripts.into_iter();
    while let Some(sub) = it.next() {
        let sup = it.next().unwrap_or(OmmlNode::Empty);
        pairs.push((sub, sup));
    }
    pairs
}

pub(super) fn finish_multiscripts(
    children: Vec<OmmlNode>,
    prescripts: Option<Vec<OmmlNode>>,
) -> Result<OmmlNode, MathError> {
    let mut it = children.into_iter();
    let Some(base) = it.next() else {
        return Err(structure("mmultiscripts with no children".into()));
    };
    Ok(OmmlNode::MultiScripts {
        base: Box::new(base),
        post_pairs: script_pairs(it.collect()),
        pre_pairs: prescripts.map(script_pairs).unwrap_or_default(),
    })
}

/// Merge a wrapper element's children and reduce them to a single node.
pub(super) fn merged_single(children: Vec<OmmlNode>) -> Result<OmmlNode, MathError> {
    Ok(row_or_single(merge_mrow_elems(children)?))
}

/// Turn a closed frame into its node. Frames that report to their parent
/// instead of producing a node (`Ignored`, `PreScripts`, `TableRow`,
/// `TableData`) are handled by the caller and never reach here.
pub(super) fn finish_frame(frame: Frame) -> Result<OmmlNode, MathError> {
    Ok(match frame {
        Frame::Ignored(_) | Frame::PreScripts | Frame::TableRow(_) | Frame::TableData(_) => {
            return Err(structure("frame closed out of order".into()));
        }
        Frame::None_ => OmmlNode::Empty,
        Frame::Token(kind, text, attrs) => finish_token(kind, text, attrs),
        Frame::Math(children) => OmmlNode::Math {
            children: merge_mrow_elems(children)?,
        },
        Frame::Row(children) => merged_single(children)?,
        Frame::Frac(children, attrs) => {
            let (num, den) = exactly_two(children, "mfrac")?;
            OmmlNode::Frac {
                num: Box::new(num),
                den: Box::new(den),
                attrs,
            }
        }
        Frame::Sqrt(children) => OmmlNode::Sqrt {
            content: Box::new(merged_single(children)?),
        },
        Frame::Root(children) => {
            let (base, degree) = exactly_two(children, "mroot")?;
            OmmlNode::Root {
                degree: Box::new(degree),
                content: Box::new(base),
            }
        }
        Frame::Sub(children) => {
            let (base, sub) = take_two(children, "msub")?;
            OmmlNode::Sub {
                base: Box::new(base),
                sub: Box::new(sub),
            }
        }
        Frame::Sup(children) => {
            let (base, sup) = take_two(children, "msup")?;
            OmmlNode::Sup {
                base: Box::new(base),
                sup: Box::new(sup),
            }
        }
        Frame::SubSup(children) => {
            let (base, sub, sup) = take_three(children, "msubsup")?;
            OmmlNode::SubSup {
                base: Box::new(base),
                sub: Box::new(sub),
                sup: Box::new(sup),
            }
        }
        Frame::Under(children) => {
            let (base, underscript) = take_two(children, "munder")?;
            finish_under(base, underscript)
        }
        Frame::Over(children, attrs) => {
            let (base, overscript) = take_two(children, "mover")?;
            finish_over(base, overscript, &attrs)
        }
        Frame::UnderOver(children) => {
            let (base, under, over) = take_three(children, "munderover")?;
            OmmlNode::UnderOver {
                base: Box::new(base),
                under: Box::new(under),
                over: Box::new(over),
            }
        }
        Frame::Fenced(children, attrs) => finish_fenced(children, &attrs),
        Frame::Style(children) => OmmlNode::Style {
            content: Box::new(merged_single(children)?),
        },
        Frame::Padded(children) => OmmlNode::Padded {
            content: Box::new(merged_single(children)?),
        },
        Frame::Phantom(children) => OmmlNode::Phantom {
            content: Box::new(merged_single(children)?),
        },
        Frame::Enclose(children) => OmmlNode::Enclose {
            content: Box::new(merged_single(children)?),
        },
        Frame::Table(rows) => OmmlNode::Matrix { rows },
        Frame::Action(children, attrs) => finish_action(children, &attrs)?,
        Frame::MultiScripts(children, prescripts) => finish_multiscripts(children, prescripts)?,
    })
}
