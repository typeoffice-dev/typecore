//! Where two builds of a document differ: key-based model paths ([`FieldPath`]), what two
//! builds are compared by ([`Tier`]), one place they differ ([`Difference`]) and where a value
//! of a build came from ([`ValueOrigin`]). The product compares its builds; these are the
//! values the comparison answers in.

use std::fmt;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_registry::Source;

/// A key-based model path: a part and an element by their keys, then the XML names under them
/// (`<part>:<key>/shape:<key>/spPr/prstGeom/avLst`), an attribute after `@` (`.../rPr@sz`),
/// an element's text after `#text`. A sibling that repeats takes its index among the siblings
/// of its name (`txBody/p[1]/r[0]`).
///
/// As a pattern ([`FieldPath::covers`]) a segment without an index stands for every index,
/// and a `**` segment for any number of segments.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
pub struct FieldPath(pub String);

impl FieldPath {
    pub fn new(path: impl Into<String>) -> Self {
        FieldPath(path.into())
    }

    /// Whether `path` is this path or lies under it, this path read as a pattern.
    pub fn covers(&self, path: &FieldPath) -> bool {
        let pattern: Vec<&str> = self.0.split('/').collect();
        let path: Vec<&str> = path.0.split('/').collect();
        covers(&pattern, &path)
    }
}

impl fmt::Display for FieldPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether the segments of `pattern` match a prefix of `path`, the last one possibly
/// reaching into an attribute or the text of the element it names.
fn covers(pattern: &[&str], path: &[&str]) -> bool {
    let Some((first, rest)) = pattern.split_first() else {
        return true;
    };
    if *first == "**" {
        return (0..=path.len()).any(|skip| covers(rest, &path[skip..]));
    }
    let Some((segment, path_rest)) = path.split_first() else {
        return false;
    };
    if rest.is_empty() {
        // The pattern's last segment covers the element, its attributes and its text.
        let element = segment
            .split_once('@')
            .or_else(|| segment.split_once("#text"))
            .map_or(*segment, |(e, _)| e);
        return segment_matches(first, segment) || segment_matches(first, element);
    }
    segment_matches(first, segment) && covers(rest, path_rest)
}

/// Whether a path segment matches a pattern segment: equal, or equal once the segment's
/// sibling index is dropped and the pattern names none.
fn segment_matches(pattern: &str, segment: &str) -> bool {
    if pattern == segment {
        return true;
    }
    !pattern.ends_with(']')
        && segment
            .rsplit_once('[')
            .is_some_and(|(name, index)| name == pattern && index.ends_with(']'))
}

/// What two builds are compared by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tier {
    /// Tier A: the written packages are byte-identical.
    Package,
    /// Tier B: the models are equal after canonical id renumbering and reference remapping.
    Identity,
    /// `Identity`, accepted only when every difference lies at or under one of the paths.
    Field(Vec<FieldPath>),
    /// Tier C: `Identity`, a difference in a shape's paragraph or run properties accepted
    /// when the shape's text applies the same values.
    Applied,
    /// The parts' order, their paragraph text, table cell text and chart data, and the text
    /// the product keeps beside a part are equal; layout, formatting and shape structure are
    /// not compared.
    Content,
}

/// One place two builds differ.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Difference {
    pub path: FieldPath,
    pub left: String,
    pub right: String,
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {:?} -> {:?}", self.path, self.left, self.right)
    }
}

/// Where a value of a build came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ValueOrigin {
    /// A literal of the sources: where it is written, its provenance key and how many
    /// places of the document use it.
    Literal {
        written: Source,
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        uses: usize,
    },
    /// A read of a data file, at the call written.
    Data { written: Source },
    /// A document variant's value: the variant file and its entry's provenance key.
    Variant { file: String, key: String },
    /// A value computed in the sources, with no literal of its own: an expression, the document
    /// structure, several literals that write the same value.
    Computed,
    /// A position or size the layout gives an element a `Box` or item props place.
    LayoutPlaced,
    /// A value inside a preserved element, which the sources hold as XML.
    Preserved,
    /// A value no prop of the element writes: a default, or a field no authoring component
    /// takes.
    Unsupported,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_covers_its_subtree_any_index_and_its_attributes() {
        let p = |s: &str| FieldPath::new(s);
        let pattern = p("page:a/shape:t/txBody/p/r/rPr@sz");
        assert!(pattern.covers(&p("page:a/shape:t/txBody/p[1]/r[0]/rPr@sz")));
        assert!(!pattern.covers(&p("page:a/shape:t/txBody/p[1]/r[0]/rPr@b")));
        assert!(p("page:a/shape:t/spPr").covers(&p("page:a/shape:t/spPr/xfrm/off@x")));
        assert!(p("page:a/shape:t/spPr").covers(&p("page:a/shape:t/spPr@bwMode")));
        assert!(!p("page:a/shape:t/spPr").covers(&p("page:a/shape:u/spPr")));
        assert!(!p("page:a/shape:t/spPr").covers(&p("page:a/shape:t/spPrX")));
        assert!(
            p("page:a/shape:t/**/srgbClr").covers(&p("page:a/shape:t/spPr/solidFill/srgbClr@val"))
        );
        assert!(
            p("page:a/shape:t/**/srgbClr")
                .covers(&p("page:a/shape:t/txBody/p[2]/r/rPr/solidFill/srgbClr"))
        );
        assert!(
            !p("page:a/shape:t/**/srgbClr").covers(&p("page:a/shape:t/spPr/solidFill/schemeClr"))
        );
        // An index the pattern names matches that index only.
        assert!(!p("page:a/shape:t/txBody/p[0]").covers(&p("page:a/shape:t/txBody/p[1]/r")));
    }
}
