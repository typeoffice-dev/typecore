//! Alternate content branches, opaque fragments and unknown content.

use super::*;

/// One `mc:Choice` or `mc:Fallback` as read.
#[derive(Debug, Clone)]
pub struct Branch {
    pub attrs: Vec<Attr>,
    pub raw: Opaque,
    /// An `mc:Choice` whose required namespaces the reader understands.
    pub understood: bool,
    /// The namespace URI and local name of each child of an understood branch.
    pub children: Vec<(String, String)>,
    /// An `mc:Fallback` rather than an `mc:Choice`.
    pub fallback: bool,
    /// For an understood `mc:Choice`, each required prefix [`NAMESPACES`] does not name,
    /// with the URI the input declares for it.
    pub namespaces: Vec<(String, String)>,
}

/// An `mc:AlternateContent` as read: its branches and the whole element.
#[derive(Debug, Clone)]
pub struct AlternateRead {
    pub attrs: Vec<Attr>,
    pub branches: Vec<Branch>,
    pub whole: Opaque,
}

impl AlternateRead {
    /// The branch markup compatibility selects (ECMA-376 Part 3): the first
    /// `mc:Choice` whose required namespaces are understood, else the `mc:Fallback`;
    /// `None` when that branch holds an element `declares` does not accept.
    pub fn choose(&self, declares: impl Fn(&str, &str) -> bool) -> Option<usize> {
        let selected = self
            .branches
            .iter()
            .position(|b| b.understood && !b.fallback)
            .or_else(|| self.branches.iter().position(|b| b.fallback))?;
        let b = &self.branches[selected];
        (!b.children.is_empty() && b.children.iter().all(|(u, l)| declares(u, l)))
            .then_some(selected)
    }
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

impl Alternate {
    pub fn new(read: &AlternateRead, chosen: usize, at: usize, count: usize) -> Self {
        Alternate {
            at,
            count,
            attrs: read.attrs.clone(),
            branches: read
                .branches
                .iter()
                .enumerate()
                .map(|(i, b)| (i != chosen).then(|| b.raw.clone()))
                .collect(),
            chosen_attrs: read.branches[chosen].attrs.clone(),
            chosen_namespaces: read.branches[chosen].namespaces.clone(),
            chosen_fallback: read.branches[chosen].fallback,
        }
    }
}

pub(super) fn top_level_children(xml: &str) -> Result<Vec<(String, String)>, ReadError> {
    let mut r = Reader::new(xml.as_bytes());
    let root = r.root()?;
    let mut out = Vec::new();
    if root.empty {
        return Ok(out);
    }
    loop {
        match r.next_item()? {
            Item::End => return Ok(out),
            Item::Text(_) => {}
            Item::Start(s) => {
                out.push((s.uri.clone(), s.local.clone()));
                r.capture(&s)?;
            }
        }
    }
}

/// XML the model does not type, kept byte for byte with the namespace declarations
/// in scope where it was read, so it means the same wherever it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opaque {
    pub xml: String,
}

impl Opaque {
    pub(super) fn with_scope(raw: &str, scope: &[(String, String)]) -> Self {
        let name_end = raw[1..]
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .map_or(raw.len(), |i| i + 1);
        let tag_end = raw.find('>').unwrap_or(raw.len());
        let used = used_prefixes(raw);
        let mut decls = String::new();
        // In prefix order, so a fragment reads the same whatever order the declarations
        // in scope were made in (the written root makes them in prefix order).
        let mut scope: Vec<&(String, String)> = scope.iter().collect();
        scope.sort();
        for (p, u) in scope {
            // Only the prefixes the fragment uses, so a fragment declares the same
            // namespaces however often it is written and read again.
            if !p.is_empty() && !used.contains(p.as_str()) {
                continue;
            }
            let attr = if p.is_empty() {
                "xmlns".to_string()
            } else {
                format!("xmlns:{p}")
            };
            if !raw[..tag_end].contains(&format!("{attr}=")) {
                decls.push_str(&format!(" {attr}=\"{}\"", escape_attr(u)));
            }
        }
        Opaque {
            xml: format!("{}{}{}", &raw[..name_end], decls, &raw[name_end..]),
        }
    }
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
