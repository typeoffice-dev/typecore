// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.
//
//! MathML operator dictionary.
//!
//! Based on <https://www.w3.org/TR/MathML3/appendixc.html>. Only lookups
//! reach the converter; the map is never iterated, so its order cannot
//! leak into the output.

use std::collections::HashMap;
use std::sync::LazyLock;

mod priority_265;
mod priority_from_270;
mod priority_to_260;

/// The form of an operator (prefix, infix, or postfix).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpForm {
    /// A prefix operator (e.g. unary minus, integral sign).
    Prefix,
    /// An infix operator (e.g. plus, equals).
    Infix,
    /// A postfix operator (e.g. factorial, prime).
    Postfix,
}

impl OpForm {
    /// Parse an operator form from its MathML `form` attribute value.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "prefix" => Some(Self::Prefix),
            "infix" => Some(Self::Infix),
            "postfix" => Some(Self::Postfix),
            _ => None,
        }
    }
}

/// Attributes for a MathML operator entry.
///
/// The table transcribes every column of the MathML operator dictionary;
/// the converter consults `fence`, `stretchy`, `accent`, `largeop` and
/// `movablelimits`, and the spacing and priority columns stay for the
/// reading direction.
// Seven flags because the W3C table has seven boolean columns; packing them
// into an enum would hide which column a row sets.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpAttrs {
    /// Operator priority (higher binds tighter).
    pub priority: u16,
    /// Left space in eighteenths of an em (0..=5).
    pub lspace: u8,
    /// Right space in eighteenths of an em (0..=5).
    pub rspace: u8,
    /// Whether the operator is a fence (e.g. parenthesis, bracket).
    pub fence: bool,
    /// Whether the operator is stretchy.
    pub stretchy: bool,
    /// Whether the operator is a separator (e.g. comma).
    pub separator: bool,
    /// Whether the operator is a large operator (e.g. integral, sum).
    pub largeop: bool,
    /// Whether the operator has movable limits.
    pub movablelimits: bool,
    /// Whether the operator is an accent.
    pub accent: bool,
    /// Whether the operator is symmetric.
    pub symmetric: bool,
}

impl OpAttrs {
    // One argument per column of the operator table, in the table's order,
    // so a row transcribes the specification line for line.
    #[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
    const fn new(
        priority: u16,
        lspace: u8,
        rspace: u8,
        fence: bool,
        stretchy: bool,
        separator: bool,
        largeop: bool,
        movablelimits: bool,
        accent: bool,
        symmetric: bool,
    ) -> Self {
        Self {
            priority,
            lspace,
            rspace,
            fence,
            stretchy,
            separator,
            largeop,
            movablelimits,
            accent,
            symmetric,
        }
    }
}

/// Look up operator attributes by character string and form.
///
/// Returns `None` if the (character, form) pair is not in the dictionary.
pub fn op_lookup(ch: &str, form: OpForm) -> Option<&'static OpAttrs> {
    OP_DICT.get(&(ch.to_string(), form))
}

static OP_DICT: LazyLock<HashMap<(String, OpForm), OpAttrs>> = LazyLock::new(|| {
    let rows = priority_to_260::ROWS
        .iter()
        .chain(priority_265::ROWS)
        .chain(priority_from_270::ROWS);
    let mut m = HashMap::with_capacity(1105);
    for (ch, form, attrs) in rows {
        m.insert(((*ch).to_string(), *form), *attrs);
    }
    m
});

#[cfg(test)]
mod tests;
