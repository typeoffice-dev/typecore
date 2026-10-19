//! Compares OOXML parts and packages as normalized XML infosets.
//!
//! Two documents are equal when their trees match after these normalizations:
//! names compare by namespace URI and local name, never by prefix; attribute order
//! is ignored and `xmlns` declarations are not attributes; whitespace-only text is
//! dropped inside an element that has element children; and attribute values
//! compare in their value space, so `true`/`1`, `50%`/`50000`, `1in`/`914400` and
//! `05`/`5` are equal. In a package, an `r:` attribute that names a relationship
//! compares by the relationship's type and target, not by its id, and so does the
//! `dsp:dataModelExt/@relId` of a diagram's data part, which names a relationship of the
//! part that relates the data part.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;

mod diff;
mod packages;
mod parse;

pub use diff::*;
pub use packages::*;
pub use parse::*;

const RELATIONSHIPS_NS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// The namespace of `dsp:dataModelExt`, whose `relId` names a relationship of the part that
/// relates the diagram's data part.
const DIAGRAM_2008_NS: &str = "http://schemas.microsoft.com/office/drawing/2008/diagram";
/// The relationship type that relates a diagram's data part.
const DIAGRAM_DATA_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData";

/// A qualified name: namespace URI (empty for none) and local name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name {
    pub ns: String,
    pub local: String,
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ns.is_empty() {
            write!(f, "{}", self.local)
        } else {
            write!(f, "{{{}}}{}", self.ns, self.local)
        }
    }
}

/// One node of a normalized tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

/// An element with normalized attributes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub name: Name,
    pub attributes: BTreeMap<Name, String>,
    pub children: Vec<Node>,
}

/// Why two documents differ, with the element path where they first part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub path: String,
    pub detail: String,
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.detail)
    }
}

/// A failure to read the input, as opposed to a difference between inputs.
#[derive(Debug)]
pub enum Error {
    Xml(String),
    Zip(String),
    Io(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Xml(m) => write!(f, "xml: {m}"),
            Error::Zip(m) => write!(f, "zip: {m}"),
            Error::Io(e) => write!(f, "io: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Maps a relationship id to the relationship's `type` and resolved target.
pub type Relationships = BTreeMap<String, (String, String)>;

#[cfg(test)]
mod tests;
