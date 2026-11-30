// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.

//! The children of an `<mrow>` merged the way OMML holds them: operator attributes
//! resolved from the dictionary, combining accents joined to their base, fences paired
//! into delimiters and n-ary operators given their operand.

use super::*;

/// Resolved operator attributes, combining dictionary defaults with any
/// explicit attribute overrides on the MathML element.
// Five flags because the operator dictionary carries five boolean columns
// the converter consults.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy)]
pub(super) struct ResolvedOpAttrs {
    pub(super) fence: bool,
    pub(super) stretchy: bool,
    pub(super) accent: bool,
    pub(super) largeop: bool,
    pub(super) movablelimits: bool,
    pub(super) form: &'static str,
}

impl ResolvedOpAttrs {
    const NONE: Self = Self {
        fence: false,
        stretchy: false,
        accent: false,
        largeop: false,
        movablelimits: false,
        form: "infix",
    };

    fn from_dict(entry: &DictOpAttrs, form: OpForm) -> Self {
        Self {
            fence: entry.fence,
            stretchy: entry.stretchy,
            accent: entry.accent,
            largeop: entry.largeop,
            movablelimits: entry.movablelimits,
            form: form_name(form),
        }
    }
}

pub(super) fn form_name(form: OpForm) -> &'static str {
    match form {
        OpForm::Prefix => "prefix",
        OpForm::Infix => "infix",
        OpForm::Postfix => "postfix",
    }
}

pub(super) fn bool_attr(attrs: &Attrs, key: &str) -> Option<bool> {
    match attrs.get(key).map(String::as_str) {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    }
}

/// Look up operator attributes, trying forms in priority order and applying
/// explicit overrides from the element's attributes.
///
/// Mirrors the Python `op_attrs` function.
pub(super) fn resolve_op_attrs(
    content: &str,
    recommended_form: &str,
    node_attrs: &Attrs,
) -> ResolvedOpAttrs {
    let forms_to_try = [recommended_form, "infix", "prefix", "postfix"];

    let mut attrs = ResolvedOpAttrs::NONE;
    for form_str in forms_to_try {
        if let Some(of) = OpForm::parse(form_str)
            && let Some(entry) = op_lookup(content, of)
        {
            attrs = ResolvedOpAttrs::from_dict(entry, of);
            break;
        }
    }

    // An explicit `form` keeps that form and re-derives the defaults from
    // the dictionary entry of that form, when there is one.
    if let Some(of) = node_attrs.get("form").and_then(|v| OpForm::parse(v)) {
        match op_lookup(content, of) {
            Some(entry) => attrs = ResolvedOpAttrs::from_dict(entry, of),
            None => attrs.form = form_name(of),
        }
    }

    // Explicit boolean attributes win over every dictionary default.
    if let Some(v) = bool_attr(node_attrs, "fence") {
        attrs.fence = v;
    }
    if let Some(v) = bool_attr(node_attrs, "stretchy") {
        attrs.stretchy = v;
    }
    if let Some(v) = bool_attr(node_attrs, "accent") {
        attrs.accent = v;
    }
    if let Some(v) = bool_attr(node_attrs, "largeop") {
        attrs.largeop = v;
    }
    if let Some(v) = bool_attr(node_attrs, "movablelimits") {
        attrs.movablelimits = v;
    }

    attrs
}

/// Check whether an operator node is a stretchy accent.
pub(super) fn is_stretch_accent(node: &OmmlNode) -> bool {
    if let OmmlNode::Run {
        kind: RunKind::Mo,
        text,
        attrs,
        ..
    } = node
    {
        let oa = resolve_op_attrs(text.trim(), "infix", attrs);
        oa.stretchy && oa.accent
    } else {
        false
    }
}

/// Spacing accent characters and the combining mark `<m:acc>` carries for
/// them. A LaTeX front end writes the spacing form (`^`, `~`, `˙`); OMML's
/// `m:chr` is a combining character, which is what PowerPoint itself writes.
pub(super) const COMBINING_ACCENTS: &[(char, char)] = &[
    ('^', '\u{0302}'),        // circumflex (\hat)
    ('\u{02C6}', '\u{0302}'), // modifier letter circumflex
    ('~', '\u{0303}'),        // tilde (\tilde)
    ('\u{02DC}', '\u{0303}'), // small tilde
    ('\u{00AF}', '\u{0304}'), // macron
    ('\u{203E}', '\u{0305}'), // overline (\bar, \overline)
    ('\u{02D8}', '\u{0306}'), // breve (\breve)
    ('\u{02D9}', '\u{0307}'), // dot above (\dot)
    ('\u{00A8}', '\u{0308}'), // diaeresis (\ddot)
    ('\u{02DA}', '\u{030A}'), // ring above (\mathring)
    ('\u{00B4}', '\u{0301}'), // acute (\acute)
    ('`', '\u{0300}'),        // grave (\grave)
    ('\u{02C7}', '\u{030C}'), // caron (\check)
    ('\u{2192}', '\u{20D7}'), // right arrow (\vec)
    ('\u{2190}', '\u{20D6}'), // left arrow
    ('\u{2194}', '\u{20E1}'), // left right arrow
    ('\u{20DB}', '\u{20DB}'), // triple dot (\dddot)
];

pub(super) fn is_combining_mark(ch: char) -> bool {
    ('\u{0300}'..='\u{036F}').contains(&ch) || ('\u{20D0}'..='\u{20FF}').contains(&ch)
}

/// A one-character `<mi>` or `<mo>` script: its character and attributes.
pub(super) fn single_char(node: &OmmlNode) -> Option<(char, &Attrs)> {
    let OmmlNode::Run {
        kind: RunKind::Mi | RunKind::Mo,
        text,
        attrs,
        ..
    } = node
    else {
        return None;
    };
    let mut chars = text.trim().chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => Some((ch, attrs)),
        _ => None,
    }
}

/// The combining mark for an accent character: listed in
/// [`COMBINING_ACCENTS`], or already a combining mark. `None` otherwise.
pub(super) fn combining_accent(ch: char) -> Option<char> {
    if let Some((_, combining)) = COMBINING_ACCENTS.iter().find(|(spacing, _)| *spacing == ch) {
        return Some(*combining);
    }
    is_combining_mark(ch).then_some(ch)
}

// ---------------------------------------------------------------------------
// Fence-merging (merge_mrow_elems)
// ---------------------------------------------------------------------------

/// Pending state used during fence merging (mirrors Python `Pending`).
pub(super) enum PendingItem {
    /// A list of nodes being accumulated (the bottom of the stack).
    Nodes(Vec<OmmlNode>),
    /// An N-ary operator waiting for its content element.
    Nary(OmmlNode, Vec<OmmlNode>),
    /// An opening fence (its character) waiting for a closing fence.
    Fence(String, Vec<OmmlNode>),
}

pub(super) fn stack_bottom_lost() -> MathError {
    MathError::MathMl("fence stack lost its bottom".into())
}

pub(super) fn delimited(open: String, close: &str, children: Vec<OmmlNode>) -> OmmlNode {
    OmmlNode::Delimited {
        open,
        close: close.to_string(),
        separators: String::new(),
        children,
    }
}

pub(super) fn pop_opening_fence(
    stack: &mut Vec<PendingItem>,
    close_fence: &str,
) -> Result<(), MathError> {
    while stack.len() > 1 {
        match stack.pop() {
            Some(PendingItem::Fence(open, children)) => {
                push_to_top(stack, delimited(open, close_fence, children));
                return Ok(());
            }
            Some(PendingItem::Nary(base, elems)) => {
                push_to_top(stack, fix_pending_nary(base, elems));
            }
            Some(PendingItem::Nodes(_)) | None => return Err(stack_bottom_lost()),
        }
    }
    // No matching open fence found: synthesise one wrapping everything so far
    let Some(PendingItem::Nodes(all)) = stack.first_mut() else {
        return Err(stack_bottom_lost());
    };
    let children = std::mem::take(all);
    *all = vec![delimited(String::new(), close_fence, children)];
    Ok(())
}

pub(super) fn push_to_top(stack: &mut [PendingItem], node: OmmlNode) {
    match stack.last_mut() {
        Some(PendingItem::Nodes(v) | PendingItem::Nary(_, v) | PendingItem::Fence(_, v)) => {
            v.push(node);
        }
        None => {}
    }
}

/// The base child of a script node, if it is one.
pub(super) fn script_base(node: &OmmlNode) -> Option<&OmmlNode> {
    match node {
        OmmlNode::Sub { base, .. }
        | OmmlNode::Sup { base, .. }
        | OmmlNode::SubSup { base, .. }
        | OmmlNode::Under { base, .. }
        | OmmlNode::Over { base, .. }
        | OmmlNode::UnderOver { base, .. } => Some(base.as_ref()),
        _ => None,
    }
}

/// The large prefix operator at the base of a script node: its text and
/// whether its limits move. `None` when the node is not an N-ary-able
/// element.
pub(super) fn nary_operator(node: &OmmlNode) -> Option<(String, bool)> {
    if let OmmlNode::Run {
        kind: RunKind::Mo,
        text,
        attrs,
        ..
    } = script_base(node)?
    {
        let oa = resolve_op_attrs(text.trim(), "prefix", attrs);
        (oa.largeop && oa.form == "prefix").then(|| (text.clone(), oa.movablelimits))
    } else {
        None
    }
}

/// Check whether a node is an "N-ary-able" element whose base child is a
/// large operator in prefix form.
pub(super) fn is_nary(node: &OmmlNode) -> bool {
    nary_operator(node).is_some()
}

/// Promote a script whose base is a large operator to an N-ary node that
/// takes the elements after it as its operand.
pub(super) fn fix_pending_nary(base: OmmlNode, elems: Vec<OmmlNode>) -> OmmlNode {
    let Some((chr, movablelimits)) = nary_operator(&base) else {
        let mut result = vec![base];
        result.extend(elems);
        return row_or_single(result);
    };
    let empty = || Box::new(OmmlNode::Empty);
    let (sub, sup, default_loc) = match base {
        OmmlNode::Sub { sub, .. } => (sub, empty(), "subSup"),
        OmmlNode::Sup { sup, .. } => (empty(), sup, "subSup"),
        OmmlNode::SubSup { sub, sup, .. } => (sub, sup, "subSup"),
        OmmlNode::Under { under, .. } => (under, empty(), "undOvr"),
        OmmlNode::Over { over, .. } => (empty(), over, "undOvr"),
        OmmlNode::UnderOver { under, over, .. } => (under, over, "undOvr"),
        other => {
            let mut result = vec![other];
            result.extend(elems);
            return row_or_single(result);
        }
    };
    let lim_loc = if movablelimits { "undOvr" } else { default_loc };
    OmmlNode::Nary {
        chr,
        sub,
        sup,
        content: Box::new(row_or_single(elems)),
        lim_loc: lim_loc.to_string(),
    }
}

pub(super) fn row_or_single(mut nodes: Vec<OmmlNode>) -> OmmlNode {
    if nodes.len() == 1 {
        return nodes.pop().unwrap_or(OmmlNode::Empty);
    }
    OmmlNode::Row { children: nodes }
}

pub(super) fn append_elem(
    stack: &mut Vec<PendingItem>,
    elem: OmmlNode,
    recommended_form: &str,
) -> Result<(), MathError> {
    // N-ary promotion
    if is_nary(&elem) {
        stack.push(PendingItem::Nary(elem, Vec::new()));
        return Ok(());
    }

    // Fence detection
    if let Some(OmmlNode::Run {
        kind: RunKind::Mo,
        text,
        attrs,
        ..
    }) = elem.embellished_op()
    {
        let oa = resolve_op_attrs(text.trim(), recommended_form, attrs);
        if oa.fence && oa.stretchy {
            let opens = match oa.form {
                "prefix" => true,
                "postfix" => false,
                // An infix fence closes an open one and opens otherwise.
                _ => !stack
                    .iter()
                    .any(|item| matches!(item, PendingItem::Fence(..))),
            };
            if opens {
                stack.push(PendingItem::Fence(text.clone(), Vec::new()));
            } else {
                pop_opening_fence(stack, text)?;
            }
            return Ok(());
        }
    }

    push_to_top(stack, elem);
    Ok(())
}

/// Collapse every pending fence and N-ary operator into the bottom list and
/// return it.
pub(super) fn collapse_stack(mut stack: Vec<PendingItem>) -> Result<Vec<OmmlNode>, MathError> {
    while stack.len() > 1 {
        match stack.pop() {
            Some(PendingItem::Nary(base, elems)) => {
                push_to_top(&mut stack, fix_pending_nary(base, elems));
            }
            Some(PendingItem::Fence(open, children)) => {
                push_to_top(&mut stack, delimited(open, "", children));
            }
            Some(PendingItem::Nodes(_)) | None => return Err(stack_bottom_lost()),
        }
    }
    match stack.pop() {
        Some(PendingItem::Nodes(nodes)) => Ok(nodes),
        _ => Err(stack_bottom_lost()),
    }
}

/// Merge mrow children by detecting fence pairs and N-ary operators.
///
/// This mirrors the Python `merge_mrow_elems` function.
pub fn merge_mrow_elems(elements: Vec<OmmlNode>) -> Result<Vec<OmmlNode>, MathError> {
    let Some(first_idx) = elements.iter().position(|e| !e.is_space_like()) else {
        return Ok(elements);
    };
    let Some(last_idx) = elements.iter().rposition(|e| !e.is_space_like()) else {
        return Ok(elements);
    };

    // Split into prefix-space, active-range, suffix-space
    let mut prefix = elements;
    let suffix: Vec<OmmlNode> = prefix.drain(last_idx + 1..).collect();
    let active: Vec<OmmlNode> = prefix.drain(first_idx..).collect();

    // First element: try as prefix; middle ones as infix; the last as postfix.
    let mut stack: Vec<PendingItem> = vec![PendingItem::Nodes(Vec::new())];
    let count = active.len();
    for (i, elem) in active.into_iter().enumerate() {
        let form = if i == 0 {
            "prefix"
        } else if i + 1 == count {
            "postfix"
        } else {
            "infix"
        };
        append_elem(&mut stack, elem, form)?;
    }

    let mut result = prefix;
    result.extend(collapse_stack(stack)?);
    result.extend(suffix);
    Ok(result)
}
