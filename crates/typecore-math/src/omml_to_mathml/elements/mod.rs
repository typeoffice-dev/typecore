// The MathML tree the OMML reader builds, and the OMML vocabulary it
// reads OMML by.
//
// `mathml_to_omml::elements` holds the mirror image of this file: there a
// `OmmlNode` tree serialises itself to OMML, here a `MathNode` tree
// serialises itself to MathML. The OMML element names live here with the
// `m:` prefix of the Office Math namespace spelled out, because a name is
// the only thing that says which element a reader is looking at.

use std::fmt::Write;

use crate::mathml_to_omml::elements::xml_escape;

mod tokens;
pub(super) use tokens::{TokenKind, math_variant, split_tokens};

// ---------------------------------------------------------------------------
// The MathML tree
// ---------------------------------------------------------------------------

/// A node of the MathML tree the converter builds.
pub(super) enum MathNode {
    /// An element, with its attributes in the order they were set.
    Element(MathElement),
    /// Character data, escaped when the tree is serialised.
    Text(String),
}

impl MathNode {
    /// This node with every operator under it that states no spacing of
    /// its own set with none on either side.
    pub(super) fn without_operator_spacing(self) -> MathNode {
        match self {
            MathNode::Text(_) => self,
            MathNode::Element(mut element) => {
                if element.name == "mo"
                    && !element
                        .attrs
                        .iter()
                        .any(|(name, _)| *name == "lspace" || *name == "rspace")
                {
                    element.attrs.push(("lspace", "0".to_string()));
                    element.attrs.push(("rspace", "0".to_string()));
                }
                element.children = element
                    .children
                    .into_iter()
                    .map(MathNode::without_operator_spacing)
                    .collect();
                MathNode::Element(element)
            }
        }
    }

    /// Serialise this node and everything under it into `out`.
    fn write_to(&self, out: &mut String) {
        match self {
            MathNode::Text(text) => out.push_str(&xml_escape(text)),
            MathNode::Element(element) => element.write_to(out),
        }
    }
}

/// A MathML element under construction: a name, ordered attributes and
/// ordered children, so the serialised bytes depend on nothing but the
/// order the converter built them in.
pub(super) struct MathElement {
    pub(super) name: &'static str,
    attrs: Vec<(&'static str, String)>,
    children: Vec<MathNode>,
}

impl MathElement {
    /// An element with no attributes and no children.
    pub(super) fn new(name: &'static str) -> Self {
        MathElement {
            name,
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Append an attribute.
    pub(super) fn attr(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.attrs.push((name, value.into()));
        self
    }

    /// Append an attribute when there is a value for it.
    pub(super) fn opt_attr(self, name: &'static str, value: Option<impl Into<String>>) -> Self {
        match value {
            Some(value) => self.attr(name, value),
            None => self,
        }
    }

    /// Append a text child.
    pub(super) fn text(self, text: impl Into<String>) -> Self {
        self.child(MathNode::Text(text.into()))
    }

    /// Append one child.
    pub(super) fn child(mut self, node: MathNode) -> Self {
        self.children.push(node);
        self
    }

    /// Append several children, in order.
    pub(super) fn children(mut self, nodes: Vec<MathNode>) -> Self {
        self.children.extend(nodes);
        self
    }

    /// Whether the element carries the attribute `name`.
    pub(super) fn has_attr(&self, name: &str) -> bool {
        self.attrs.iter().any(|(n, _)| *n == name)
    }

    /// The element's text, when text is all it holds.
    pub(super) fn only_text(&self) -> Option<&str> {
        match self.children.as_slice() {
            [MathNode::Text(text)] => Some(text),
            _ => None,
        }
    }

    /// An element of the same name and attributes holding `text` alone.
    pub(super) fn with_text(&self, text: impl Into<String>) -> Self {
        MathElement {
            name: self.name,
            attrs: self.attrs.clone(),
            children: vec![MathNode::Text(text.into())],
        }
    }

    /// Finish the element.
    pub(super) fn node(self) -> MathNode {
        MathNode::Element(self)
    }

    fn write_to(&self, out: &mut String) {
        out.push('<');
        out.push_str(self.name);
        for (name, value) in &self.attrs {
            // Writing into a String cannot fail; the result is discarded.
            let _ = write!(out, " {name}=\"{}\"", xml_escape(value));
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for child in &self.children {
            child.write_to(out);
        }
        let _ = write!(out, "</{}>", self.name);
    }
}

/// Serialise a finished MathML tree.
pub(super) fn serialise(root: &MathNode) -> String {
    let mut out = String::new();
    root.write_to(&mut out);
    out
}

// ---------------------------------------------------------------------------
// The OMML vocabulary
// ---------------------------------------------------------------------------

/// An OMML element that carries mathematical content, as opposed to a
/// property element that only qualifies its parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Structure {
    /// `m:acc`: an accented base.
    Accent,
    /// `m:bar`: a bar above or below the base.
    Bar,
    /// `m:borderBox`: a box with borders and strike-throughs.
    BorderBox,
    /// `m:box`: a logical grouping.
    Box,
    /// `m:d`: a delimited expression.
    Delimiter,
    /// `m:eqArr`: an equation array.
    EqArray,
    /// `m:f`: a fraction.
    Fraction,
    /// `m:func`: a function applied to an argument.
    Function,
    /// `m:groupChr`: a character grouping the base from above or below.
    GroupChar,
    /// `m:limLow`: a lower limit.
    LimitLower,
    /// `m:limUpp`: an upper limit.
    LimitUpper,
    /// `m:m`: a matrix.
    Matrix,
    /// `m:nary`: an n-ary operator with its limits and operand.
    Nary,
    /// `m:phant`: a phantom.
    Phantom,
    /// `m:r`: a run of text.
    Run,
    /// `m:rad`: a radical.
    Radical,
    /// `m:sPre`: a base with scripts before it.
    ScriptPre,
    /// `m:sSub`: a subscript.
    Subscript,
    /// `m:sSubSup`: a subscript and a superscript.
    SubSuperscript,
    /// `m:sSup`: a superscript.
    Superscript,
}

/// Every content-bearing OMML element, spelled with the `m:` prefix of the
/// Office Math namespace. Lookup compares local names, so a document that
/// uses another prefix, or none at all, reads the same way.
const STRUCTURES: &[(&str, Structure)] = &[
    ("m:acc", Structure::Accent),
    ("m:bar", Structure::Bar),
    ("m:borderBox", Structure::BorderBox),
    ("m:box", Structure::Box),
    ("m:d", Structure::Delimiter),
    ("m:eqArr", Structure::EqArray),
    ("m:f", Structure::Fraction),
    ("m:func", Structure::Function),
    ("m:groupChr", Structure::GroupChar),
    ("m:limLow", Structure::LimitLower),
    ("m:limUpp", Structure::LimitUpper),
    ("m:m", Structure::Matrix),
    ("m:nary", Structure::Nary),
    ("m:phant", Structure::Phantom),
    ("m:r", Structure::Run),
    ("m:rad", Structure::Radical),
    ("m:sPre", Structure::ScriptPre),
    ("m:sSub", Structure::Subscript),
    ("m:sSubSup", Structure::SubSuperscript),
    ("m:sSup", Structure::Superscript),
];

/// Every OMML element that is not a content structure: the two roots, the
/// properties blocks, the settings inside them and the named arguments of
/// a structure. Meeting one where a math argument belongs is a structure
/// error rather than an unsupported construct, which is what this list
/// decides.
const QUALIFIERS: &[&str] = &[
    "m:accPr",
    "m:aln",
    "m:alnScr",
    "m:argPr",
    "m:argSz",
    "m:barPr",
    "m:baseJc",
    "m:begChr",
    "m:borderBoxPr",
    "m:boxPr",
    "m:brk",
    "m:brkBin",
    "m:brkBinSub",
    "m:cGp",
    "m:cGpRule",
    "m:cSp",
    "m:chr",
    "m:count",
    "m:ctrlPr",
    "m:dPr",
    "m:defJc",
    "m:deg",
    "m:degHide",
    "m:den",
    "m:diff",
    "m:dispDef",
    "m:e",
    "m:endChr",
    "m:eqArrPr",
    "m:fName",
    "m:fPr",
    "m:funcPr",
    "m:groupChrPr",
    "m:grow",
    "m:hideBot",
    "m:hideLeft",
    "m:hideRight",
    "m:hideTop",
    "m:intLim",
    "m:interSp",
    "m:intraSp",
    "m:jc",
    "m:lMargin",
    "m:lim",
    "m:limLoc",
    "m:limLowPr",
    "m:limUppPr",
    "m:lit",
    "m:mPr",
    "m:mathFont",
    "m:mathPr",
    "m:maxDist",
    "m:mc",
    "m:mcJc",
    "m:mcPr",
    "m:mcs",
    "m:mr",
    "m:naryLim",
    "m:naryPr",
    "m:noBreak",
    "m:nor",
    "m:num",
    "m:oMath",
    "m:oMathPara",
    "m:oMathParaPr",
    "m:objDist",
    "m:opEmu",
    "m:phantPr",
    "m:plcHide",
    "m:pos",
    "m:postSp",
    "m:preSp",
    "m:rMargin",
    "m:rPr",
    "m:rSp",
    "m:rSpRule",
    "m:radPr",
    "m:sPrePr",
    "m:sSubPr",
    "m:sSubSupPr",
    "m:sSupPr",
    "m:scr",
    "m:sepChr",
    "m:show",
    "m:shp",
    "m:smallFrac",
    "m:strikeBLTR",
    "m:strikeH",
    "m:strikeTLBR",
    "m:strikeV",
    "m:sty",
    "m:sub",
    "m:subHide",
    "m:sup",
    "m:supHide",
    "m:t",
    "m:transp",
    "m:type",
    "m:vertJc",
    "m:wrapIndent",
    "m:wrapRight",
    "m:zeroAsc",
    "m:zeroDesc",
    "m:zeroWid",
];

/// The part of a `prefix:name` after the colon, which is what a document
/// spells when it binds the namespace to another prefix or to none.
pub(super) fn local_part(qualified: &str) -> &str {
    qualified
        .split_once(':')
        .map_or(qualified, |(_, local)| local)
}

/// The structure a local element name opens, or `None` when the name is
/// not a content-bearing OMML element.
pub(super) fn structure_of(local: &str) -> Option<Structure> {
    STRUCTURES
        .iter()
        .find(|(qualified, _)| local_part(qualified) == local)
        .map(|(_, structure)| *structure)
}

/// Whether a local element name is an OMML element that is not a content
/// structure: a root, a properties block, one of its settings, or a named
/// argument of a structure.
pub(super) fn is_qualifier(local: &str) -> bool {
    QUALIFIERS
        .iter()
        .any(|qualified| local_part(qualified) == local)
}

#[cfg(test)]
mod tests;
