//! Alternate content branches, opaque fragments and unknown content.

use super::*;

/// One branch of an `mc:AlternateContent`, as looked at before any is read.
struct Branch {
    /// Whether the reader understands every namespace the `mc:Choice` requires, or the
    /// branch is the `mc:Fallback`, which requires none.
    understood: bool,
    fallback: bool,
    /// Whether the type reading the alternate content declares every child of an understood
    /// branch, and there is one.
    declared: bool,
}

/// The branch of the `mc:AlternateContent` started by `start` markup compatibility selects
/// (ECMA-376 Part 3): the first `mc:Choice` whose required namespaces are understood, else the
/// `mc:Fallback`; `None` when that branch holds nothing or an element `binding` does not
/// declare. The reader stays at the element's start.
pub(super) fn choose(
    r: &mut Reader<'_>,
    start: &Start,
    binding: &TypeBinding,
) -> Result<Option<usize>, ReadError> {
    if start.empty {
        return Ok(None);
    }
    let branches = r.ahead(start, |r| {
        let mut branches = Vec::new();
        while let Some(s) = r.next_child()? {
            let fallback = is_fallback(&s);
            let understood = fallback || is_choice(&s) && r.understands(&s);
            let mut declared = false;
            if understood && !s.empty {
                let mut others = false;
                while let Some(child) = r.next_child()? {
                    declared = true;
                    others |= !binding.declares_child(&child.uri, &child.local);
                    r.skip(&child)?;
                }
                declared &= !others;
            } else {
                r.skip(&s)?;
            }
            branches.push(Branch {
                understood,
                fallback,
                declared,
            });
        }
        Ok(branches)
    })?;
    let selected = branches
        .iter()
        .position(|b| b.understood && !b.fallback)
        .or_else(|| branches.iter().position(|b| b.fallback));
    Ok(selected.filter(|&at| branches[at].declared))
}

fn is_choice(s: &Start) -> bool {
    *s.uri == *MC && s.local == "Choice"
}

pub(super) fn is_fallback(s: &Start) -> bool {
    *s.uri == *MC && s.local == "Fallback"
}

/// An `mc:AlternateContent` whose chosen branch was read into its parent's fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alternate {
    /// Where in the parent's declared children the chosen branch's children start.
    pub at: usize,
    /// How many declared children the chosen branch holds.
    pub count: usize,
    /// The `mc:AlternateContent` element's attributes.
    pub attrs: Vec<Attr>,
    /// Every branch in order: `None` stands for the chosen one, written from the
    /// parent's fields; the others are kept as read.
    pub branches: Vec<Option<Opaque>>,
    /// The chosen branch element's attributes.
    pub chosen_attrs: Vec<Attr>,
    /// The namespaces the chosen `mc:Choice` requires that [`NAMESPACES`] does not name,
    /// as `(prefix, uri)`: the branch declares them itself when written, since the part's
    /// root declares only the table's.
    pub chosen_namespaces: Vec<(String, String)>,
    /// Whether the chosen branch is the `mc:Fallback`.
    pub chosen_fallback: bool,
}

/// XML the model does not type, kept byte for byte with the namespace declarations
/// in scope where it was read, so it means the same wherever it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opaque {
    pub xml: String,
}

impl Opaque {
    /// The element `raw` with the declarations `declared` added to its start tag.
    pub(super) fn declaring(raw: &str, declared: &str) -> Self {
        let name_end = raw[1..]
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .map_or(raw.len(), |i| i + 1);
        Opaque {
            xml: format!("{}{declared}{}", &raw[..name_end], &raw[name_end..]),
        }
    }
}

/// The declarations the element `raw` stands on besides those of its own start tag, which
/// declares `own`: the default namespace's and those of the prefixes it uses, as `bound` has
/// them. In prefix order, so a fragment reads the same whatever order the declarations in
/// scope were made in, and only of what it uses, so it declares the same namespaces however
/// often it is written and read again.
pub(super) fn declarations<'s>(
    raw: &str,
    own: &[Arc<str>],
    bound: impl Fn(&str) -> Option<&'s Arc<str>>,
) -> String {
    let mut out = String::new();
    for prefix in std::iter::once("").chain(used_prefixes(raw)) {
        if own.iter().any(|p| **p == *prefix) {
            continue;
        }
        if let Some(uri) = bound(prefix) {
            match prefix {
                "" => push_attr(&mut out, "xmlns", uri),
                _ => push_attr(&mut out, &format!("xmlns:{prefix}"), uri),
            }
        }
    }
    out
}

/// The prefixes `xml` uses: before a colon in a name or a qualified value, and in the
/// prefix lists of the markup compatibility attributes.
fn used_prefixes(xml: &str) -> BTreeSet<&str> {
    let name_char = |c: char| c.is_alphanumeric() || c == '_' || c == '-' || c == '.';
    let mut out = BTreeSet::new();
    for (i, _) in xml.match_indices(':') {
        let start = xml[..i]
            .char_indices()
            .rev()
            .take_while(|(_, c)| name_char(*c))
            .last()
            .map_or(i, |(j, _)| j);
        if start < i {
            out.insert(&xml[start..i]);
        }
    }
    for attr in [
        "Ignorable=\"",
        "Requires=\"",
        "ProcessContent=\"",
        "MustUnderstand=\"",
        "PreserveElements=\"",
        "PreserveAttributes=\"",
    ] {
        for part in xml.split(attr).skip(1) {
            let value = part.split('"').next().unwrap_or_default();
            out.extend(
                value
                    .split_whitespace()
                    .map(|t| t.split(':').next().unwrap_or(t)),
            );
        }
    }
    out
}

/// What a type did not declare, and how its children were ordered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unknown {
    /// Attributes no field declares.
    pub attrs: Vec<Attr>,
    /// Child elements no field declares, each with the number of declared children
    /// read before it.
    pub children: Vec<(usize, Opaque)>,
    /// The declared field index of every declared child in the order read, kept only
    /// when that order differs from the schema's or alternate content needs it;
    /// empty means schema order.
    pub order: Vec<u16>,
    /// The `mc:AlternateContent` elements whose chosen branch was read into fields.
    pub alternates: Vec<Alternate>,
    /// Whitespace an element with no child elements held, kept so it is written back.
    pub whitespace: Option<String>,
    /// Why a declared attribute's value was not read; the attribute itself is kept in
    /// `attrs` as read.
    pub rejected: Vec<String>,
}
