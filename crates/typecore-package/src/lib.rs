//! A package's parts read into a product's typed roots or kept as bytes, and written back.
//!
//! A part whose root element the product types ([`PartRoots`]) is read into its schema
//! struct; every other XML part (content types, relationships, parts of a namespace the
//! product does not type) and every binary part is kept as its bytes. Writing puts the parts
//! back in the order read, each typed part behind the XML declaration it was read with, into
//! a ZIP whose entries carry a fixed timestamp, so the same package always gives the same
//! bytes.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Cursor, Write};

use typecore_model::ink::unread_units;
use typecore_ooxml::{Opaque, ReadError, Reader, Unknown};

use limits::is_xml;
pub mod compound;
pub mod crypto;
pub mod deferred;
mod drawing_root;
pub mod limits;
#[cfg(test)]
mod limits_tests;
pub mod recover;
pub mod strict;
mod strict_percentages;
mod unlocking;

pub use crypto::{CryptoError, Integrity};
pub use drawing_root::{DRAWING_ROOT_ELEMENTS, DrawingRoot};
pub use limits::{
    ATTRIBUTE_BYTES, DIRECTORY_BYTES, ELEMENT_BYTES, END_RECORDS, ENTRIES, INPUT_BYTES, Limit,
    LimitExceeded, NAME_BYTES, PART_BYTES, RELATIONSHIPS, ReadLimits, TOTAL_BYTES, TOTAL_XML_BYTES,
    XML_PART_BYTES, xml_weight,
};
pub use strict::{to_strict, to_transitional};
pub use unlocking::{Question, RepairDate, Unlocking};

/// The roots a product types: what a part's root element is read as.
pub trait PartRoots: Sized + fmt::Debug + Clone + PartialEq {
    /// The root of a part whose root element is `qname`, read from `xml`; `None` keeps the
    /// part as XML.
    fn read(qname: &str, xml: &[u8]) -> Option<Result<Self, ReadError>>;
    /// The root element's qualified name.
    fn qname(&self) -> &'static str;
    /// The root element's complex type.
    fn ct(&self) -> &'static str;
    /// Writes the part, declaring the namespaces it uses on its root.
    fn write(&self) -> String;
    /// The schema-required values this part lacks, its descendants' included.
    fn missing_required(&self, out: &mut Vec<String>);
    /// Visits what every type in the part did not declare: the qualified name of the type and
    /// its unknown content.
    fn walk(&self, f: &mut dyn FnMut(&'static str, &Unknown));
}

/// Every opaque fragment `root` keeps: the qualified name of the type that keeps it and the
/// fragment.
pub fn opaque_fragments(root: &impl PartRoots) -> Vec<(&'static str, Opaque)> {
    let mut out = Vec::new();
    root.walk(&mut |ct, u| out.extend(u.children.iter().map(|(_, o)| (ct, o.clone()))));
    out
}

/// Every attribute `root` keeps that its type does not declare: the type that keeps it and the
/// attribute's qualified name.
pub fn undeclared_attributes(root: &impl PartRoots) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    root.walk(&mut |ct, u| {
        // A declared attribute whose value was rejected is kept too; `rejected_values`
        // reports it.
        let rejected = |q: &str| u.rejected.iter().any(|r| r.starts_with(&format!("@{q}=")));
        out.extend(
            u.attrs
                .iter()
                .filter(|a| !rejected(&a.qname))
                .map(|a| (ct, a.qname.clone())),
        );
    });
    out
}

/// Every attribute value `root` kept as read because it could not be parsed: the type that
/// kept it and why.
pub fn rejected_values(root: &impl PartRoots) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    root.walk(&mut |ct, u| out.extend(u.rejected.iter().map(|m| (ct, m.clone()))));
    out
}

/// `first` followed by `second`, as an array of their summed length.
pub const fn concat<const N: usize>(
    first: &[&'static str],
    second: &[&'static str],
) -> [&'static str; N] {
    let mut out = [""; N];
    let mut i = 0;
    while i < first.len() {
        out[i] = first[i];
        i += 1;
    }
    let mut j = 0;
    while j < second.len() {
        out[i + j] = second[j];
        j += 1;
    }
    out
}

/// A package's parts by name, unzipped.
pub type Parts = BTreeMap<String, Vec<u8>>;

/// A failure to write a package's ZIP.
#[derive(Debug)]
pub enum WriteError {
    Zip(String),
    Io(io::Error),
}

impl From<io::Error> for WriteError {
    fn from(e: io::Error) -> Self {
        WriteError::Io(e)
    }
}

/// The XML declaration PowerPoint writes before a part's root, used for a part that
/// carries none.
pub const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n";

/// A package as read: its parts in ZIP order and what reading them found.
#[derive(Debug, Clone, PartialEq)]
pub struct Package<R> {
    pub parts: Vec<Part<R>>,
    /// Whether the package was read from Strict namespaces.
    pub strict: bool,
    /// For a package read, what reading found and kept without typing: invalid XML,
    /// required values the input lacks. For a package assembled from a deck, what the deck
    /// states that its parts do not hold: an imported chart's reference outside the
    /// workbook kept with it.
    pub findings: Vec<Finding>,
}

/// One part of a package.
#[derive(Debug, Clone, PartialEq)]
pub struct Part<R> {
    /// The part name as the ZIP entry spells it, without a leading slash.
    pub name: String,
    pub content: Content<R>,
}

/// A part's content.
#[derive(Debug, Clone, PartialEq)]
pub enum Content<R> {
    /// A part the product types, with the text before its root element.
    Typed { prolog: String, root: R },
    /// XML the product does not type, kept as read (after the Strict mapping).
    Xml(Vec<u8>),
    /// A binary part, kept as read.
    Binary(Vec<u8>),
}

/// Something reading found in a part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub part: String,
    pub message: String,
}

/// The InkML namespace.
const INKML: &str = "http://www.w3.org/2003/InkML";

/// The qualified name of an XML document's root element, as the document spells its
/// prefix resolved to the prefix the model writes, and where the element begins; `None` for a
/// root of a namespace the model does not name.
fn root_qname(xml: &[u8]) -> Result<Option<(String, usize)>, ReadError> {
    let start = Reader::new(xml).root()?;
    let prefix = typecore_ooxml::NAMESPACES
        .iter()
        .find(|(_, u)| **u == *start.uri)
        .map(|(p, _)| *p);
    let at = xml
        .iter()
        .enumerate()
        .position(|(i, c)| *c == b'<' && xml.get(i + 1).is_some_and(|n| *n != b'?' && *n != b'!'));
    Ok(prefix
        .zip(at)
        .map(|(prefix, at)| (format!("{prefix}:{}", start.local), at)))
}

/// What keeps the XML part `data`, which [`parse`] kept as its bytes, from being read into its
/// schema struct; `None` for a part whose root the product does not type.
pub fn unread<R: PartRoots>(data: &[u8]) -> Option<ReadError> {
    match root_qname(data) {
        Ok(root) => R::read(&root?.0, data)?.err(),
        Err(e) => Some(e),
    }
}

/// The package of the parts `raw` names in ZIP order: each XML part read into its schema
/// struct where the product types it, every other part kept as its bytes.
pub fn parse<R: PartRoots>(raw: Vec<(String, Vec<u8>)>) -> Package<R> {
    let strict = raw.iter().any(|(n, d)| is_xml(n) && strict::is_strict(d));
    let mut parts = Vec::new();
    let mut findings = Vec::new();
    for (name, data) in raw {
        if !is_xml(&name) {
            parts.push(Part {
                name,
                content: Content::Binary(data),
            });
            continue;
        }
        let data = if strict { to_transitional(&data) } else { data };
        let typed = root_qname(&data).ok().flatten().and_then(|(qname, at)| {
            let prolog = String::from_utf8_lossy(&data[..at]).into_owned();
            R::read(&qname, &data).map(|r| (prolog, r))
        });
        match typed {
            Some((prolog, Ok(root))) => {
                let mut missing = Vec::new();
                root.missing_required(&mut missing);
                findings.extend(missing.into_iter().map(|m| Finding {
                    part: name.clone(),
                    message: format!("required {m} missing"),
                }));
                findings.extend(rejected_values(&root).into_iter().map(|(ct, m)| Finding {
                    part: name.clone(),
                    message: format!("{ct} kept {m} as read"),
                }));
                parts.push(Part {
                    name,
                    content: Content::Typed { prolog, root },
                });
            }
            Some((_, Err(e))) => {
                findings.push(Finding {
                    part: name.clone(),
                    message: format!("kept as bytes: {e}"),
                });
                parts.push(Part {
                    name,
                    content: Content::Xml(data),
                });
            }
            None => {
                // Ink in a length unit PowerPoint does not read makes it ask to repair the deck.
                if let Some(units) = data
                    .windows(INKML.len())
                    .any(|w| w == INKML.as_bytes())
                    .then(|| unread_units(&data))
                    .flatten()
                {
                    findings.push(Finding {
                        part: name.clone(),
                        message: format!(
                            "the ink's channels are in {units}, a unit PowerPoint does not read: \
                             it asks to repair the deck and the repair removes this ink, so the \
                             ink is not drawn"
                        ),
                    });
                }
                parts.push(Part {
                    name,
                    content: Content::Xml(data),
                });
            }
        }
    }
    Package {
        parts,
        strict,
        findings,
    }
}

/// The bytes of each part of `package` as [`write`] writes them, by name, unzipped.
pub fn package_parts<R: PartRoots>(package: &Package<R>) -> Parts {
    package
        .parts
        .iter()
        .map(|part| (part.name.clone(), part_bytes(part, package.strict)))
        .collect()
}

/// The bytes [`write`] writes for `part`: a typed part behind its prolog, every other part as
/// held, and an XML part of a Strict package in its Strict form.
fn part_bytes<R: PartRoots>(part: &Part<R>, strict: bool) -> Vec<u8> {
    let bytes = match &part.content {
        Content::Typed { prolog, root } => {
            let prolog = if prolog.is_empty() {
                DECLARATION
            } else {
                prolog.as_str()
            };
            let mut bytes = prolog.as_bytes().to_vec();
            bytes.extend_from_slice(root.write().as_bytes());
            bytes
        }
        Content::Xml(b) | Content::Binary(b) => b.clone(),
    };
    if strict && is_xml(&part.name) {
        to_strict(&bytes)
    } else {
        bytes
    }
}

/// A ZIP of `parts`, each deflated, in order.
pub fn zip_parts(parts: &[(String, Vec<u8>)]) -> Result<Vec<u8>, WriteError> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    for (name, bytes) in parts {
        zip.start_file(name.as_str(), options)
            .map_err(|e| WriteError::Zip(e.to_string()))?;
        zip.write_all(bytes)?;
    }
    Ok(zip
        .finish()
        .map_err(|e| WriteError::Zip(e.to_string()))?
        .into_inner())
}

/// Writes a package; a Strict package's XML parts are written in their Strict form.
pub fn write<R: PartRoots>(package: &Package<R>) -> Result<Vec<u8>, WriteError> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    for part in &package.parts {
        zip.start_file(part.name.as_str(), options)
            .map_err(|e| WriteError::Zip(e.to_string()))?;
        zip.write_all(&part_bytes(part, package.strict))?;
    }
    let out = zip.finish().map_err(|e| WriteError::Zip(e.to_string()))?;
    Ok(out.into_inner())
}
