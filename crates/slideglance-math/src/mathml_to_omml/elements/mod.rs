// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.
//
// OMML element types ported from the Python `mathml2omml` package.
//
// Each variant of `OmmlNode` corresponds to a MathML element class in the
// original Python code. The `to_omml` method on `OmmlNode` emits the
// Office MathML (OMML) XML fragment for that element.

use std::collections::BTreeMap;
use std::fmt::Write;

mod serialise;

/// Attributes of a MathML element, keyed by local name.
///
/// An ordered map rather than a hash map so that nothing downstream can
/// observe hash order: the converter only looks keys up, and an ordered
/// map keeps the output byte-stable for any future caller that iterates.
pub type Attrs = BTreeMap<String, String>;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Escape XML special characters (`&`, `<`, `>`, `"`, `'`).
pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Strip Unicode invisible characters (U+2061 .. U+2064).
pub fn strip_invisible(s: &str) -> String {
    s.chars()
        .filter(|&c| !('\u{2061}'..='\u{2064}').contains(&c))
        .collect()
}

/// Escape text for OMML output: strip invisible chars then XML-escape.
pub fn escape_text(s: &str) -> String {
    xml_escape(&strip_invisible(s))
}

// ---------------------------------------------------------------------------
// Run style
// ---------------------------------------------------------------------------

/// Style properties attached to a math run (`<m:rPr>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunStyle {
    /// e.g. `"script"`, `"fraktur"`, `"double-struck"`, etc.
    pub script: Option<String>,
    /// One of `"bi"`, `"b"`, `"i"`, `"p"` (plain/normal).
    pub style: Option<String>,
    /// If true, emit `<m:nor/>` instead of scr/sty.
    pub nor: bool,
}

impl RunStyle {
    /// Build the inner XML for `<m:rPr>`.
    pub fn to_omml_inner(&self) -> String {
        if self.nor {
            return "<m:nor/>".to_string();
        }
        let mut out = String::new();
        if let Some(ref scr) = self.script {
            // Writing into a String cannot fail; the result is discarded.
            let _ = write!(out, "<m:scr m:val=\"{scr}\"/>");
        }
        if let Some(ref sty) = self.style {
            let _ = write!(out, "<m:sty m:val=\"{sty}\"/>");
        }
        out
    }
}

// ---------------------------------------------------------------------------
// mathvariant helpers
// ---------------------------------------------------------------------------

static SCRIPT_LIST: &[&str] = &[
    "script",
    "fraktur",
    "sans-serif",
    "monospace",
    "double-struck",
    "roman",
];

const STYLE_MAP: &[(&str, &str)] = &[
    ("bold-italic", "bi"),
    ("bold", "b"),
    ("italic", "i"),
    ("normal", "p"),
];

fn style_code(default_style: &str) -> String {
    STYLE_MAP
        .iter()
        .find(|(k, _)| *k == default_style)
        .map_or_else(|| "p".to_string(), |(_, v)| (*v).to_string())
}

/// Map a `mathvariant` attribute value to a `RunStyle`.
pub fn make_run_style(attrs: &Attrs, default_style: &str) -> RunStyle {
    let Some(variant) = attrs.get("mathvariant") else {
        return RunStyle {
            script: None,
            style: Some(style_code(default_style)),
            nor: false,
        };
    };

    let mut rs = RunStyle::default();
    for scr in SCRIPT_LIST {
        if variant.contains(scr) {
            rs.script = Some((*scr).to_string());
            break;
        }
    }
    let mut found_style = false;
    for &(style, val) in STYLE_MAP {
        if variant.contains(style) {
            rs.style = Some(val.to_string());
            found_style = true;
            break;
        }
    }
    if !found_style {
        rs.style = Some(style_code(default_style));
    }
    rs
}

// ---------------------------------------------------------------------------
// RunKind: distinguishes MI / MN / MO / MText / MSpace / MS
// ---------------------------------------------------------------------------

/// The kind of math run, corresponding to MathML token elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    /// `<mi>`: identifier
    Mi,
    /// `<mn>`: number
    Mn,
    /// `<mo>`: operator / fence / separator
    Mo,
    /// `<mtext>`: text
    MText,
    /// `<mspace>`: space
    MSpace,
    /// `<ms>`: string literal
    Ms,
}

impl RunKind {
    /// The run kind a MathML token element opens, or `None` for any other
    /// element name.
    pub fn for_element(name: &str) -> Option<Self> {
        match name {
            "mi" => Some(Self::Mi),
            "mn" => Some(Self::Mn),
            "mo" => Some(Self::Mo),
            "mtext" => Some(Self::MText),
            "mspace" => Some(Self::MSpace),
            "ms" => Some(Self::Ms),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// OmmlNode
// ---------------------------------------------------------------------------

/// A node in the OMML element tree.
///
/// Each variant maps to a MathML element and knows how to serialise itself
/// to Office MathML XML via [`OmmlNode::to_omml`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmmlNode {
    /// A math run (token element): MI, MN, MO, MText, MSpace, MS.
    Run {
        /// Which token element produced the run.
        kind: RunKind,
        /// The run's text as it stood in the source.
        text: String,
        /// The `<m:rPr>` content.
        style: RunStyle,
        /// The token element's attributes.
        attrs: Attrs,
    },

    /// `<mrow>`: horizontal group of sub-expressions.
    Row {
        /// The row's children in source order.
        children: Vec<OmmlNode>,
    },

    /// `<mfrac>`: fraction.
    Frac {
        /// Numerator.
        num: Box<OmmlNode>,
        /// Denominator.
        den: Box<OmmlNode>,
        /// The `<mfrac>` attributes (`linethickness`, `bevelled`).
        attrs: Attrs,
    },

    /// `<msqrt>`: square root (inferred mrow content).
    Sqrt {
        /// The radicand.
        content: Box<OmmlNode>,
    },

    /// `<mroot>`: n-th root.
    Root {
        /// The index of the root.
        degree: Box<OmmlNode>,
        /// The radicand.
        content: Box<OmmlNode>,
    },

    /// `<msub>`: subscript.
    Sub {
        /// The base.
        base: Box<OmmlNode>,
        /// The subscript.
        sub: Box<OmmlNode>,
    },

    /// `<msup>`: superscript.
    Sup {
        /// The base.
        base: Box<OmmlNode>,
        /// The superscript.
        sup: Box<OmmlNode>,
    },

    /// `<msubsup>`: subscript-superscript pair.
    SubSup {
        /// The base.
        base: Box<OmmlNode>,
        /// The subscript.
        sub: Box<OmmlNode>,
        /// The superscript.
        sup: Box<OmmlNode>,
    },

    /// `<munder>`: underscript.
    Under {
        /// The base.
        base: Box<OmmlNode>,
        /// The underscript.
        under: Box<OmmlNode>,
    },

    /// `<mover>`: overscript.
    Over {
        /// The base.
        base: Box<OmmlNode>,
        /// The overscript.
        over: Box<OmmlNode>,
    },

    /// `<munderover>`: underscript-overscript pair.
    UnderOver {
        /// The base.
        base: Box<OmmlNode>,
        /// The underscript.
        under: Box<OmmlNode>,
        /// The overscript.
        over: Box<OmmlNode>,
    },

    /// `<mfenced>` or synthesised delimited expression.
    Delimited {
        /// The opening fence character(s).
        open: String,
        /// The closing fence character(s).
        close: String,
        /// The separator characters between children.
        separators: String,
        /// The fenced children.
        children: Vec<OmmlNode>,
    },

    /// `<menclose>`: border box.
    Enclose {
        /// The enclosed content.
        content: Box<OmmlNode>,
    },

    /// `<mphantom>`: invisible content.
    Phantom {
        /// The hidden content.
        content: Box<OmmlNode>,
    },

    /// `<mstyle>`: style wrapper (pass-through).
    Style {
        /// The wrapped content.
        content: Box<OmmlNode>,
    },

    /// `<mpadded>`: padded wrapper (pass-through).
    Padded {
        /// The wrapped content.
        content: Box<OmmlNode>,
    },

    /// `<mtable>`: matrix / table.
    Matrix {
        /// The rows, each a list of cells.
        rows: Vec<Vec<OmmlNode>>,
    },

    /// `<maction>`: action binding (renders selected child).
    Action {
        /// The child the action selects.
        selected: Box<OmmlNode>,
    },

    /// `<mmultiscripts>`: prescripts and tensor indices.
    MultiScripts {
        /// The base.
        base: Box<OmmlNode>,
        /// `(sub, sup)` pairs after the base.
        post_pairs: Vec<(OmmlNode, OmmlNode)>,
        /// `(sub, sup)` pairs before the base.
        pre_pairs: Vec<(OmmlNode, OmmlNode)>,
    },

    /// N-ary operator (promoted from Sub/Sup/SubSup/Under/Over/UnderOver
    /// when the base is a large operator).
    Nary {
        /// The operator character.
        chr: String,
        /// The lower limit.
        sub: Box<OmmlNode>,
        /// The upper limit.
        sup: Box<OmmlNode>,
        /// The operand.
        content: Box<OmmlNode>,
        /// `"subSup"` or `"undOvr"`.
        lim_loc: String,
    },

    /// `<m:groupChr>`: stretchy accent above or below.
    GroupChr {
        /// The grouping character.
        chr: String,
        /// `"top"` or `"bot"`.
        pos: String,
        /// The grouped content.
        content: Box<OmmlNode>,
    },

    /// `<m:acc>`: a non-stretchy accent above its base (`\hat`, `\bar`,
    /// `\vec`, `\dot`, ...).
    Accent {
        /// The accent character.
        chr: String,
        /// The accented content.
        content: Box<OmmlNode>,
    },

    /// Top-level `<math>` element producing `<m:oMath>`.
    Math {
        /// The children in source order.
        children: Vec<OmmlNode>,
    },

    /// An empty element (used as a placeholder, e.g. empty sub/sup in N-ary).
    Empty,
}
