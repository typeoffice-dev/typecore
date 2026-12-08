//! Where a diagnostic stands as a person reading the document finds it: the part by its number
//! and the element by its component and its words, with no file name or source position. The
//! product places a build's diagnostics ([`Product::place`](crate::Product::place)).

use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_registry::Diagnostic;

/// An element as a person reading a list of problems knows it: the component it is written
/// with and its own words, never its file or its source position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ElementDescription {
    /// The component, by its registry name: an app shows the component's name in its own
    /// language, keyed by this.
    pub component: String,
    /// The JSX key the document gives it.
    pub key: Option<String>,
    /// Its words as the document writes them, whitespace runs joined into one space and cut
    /// at the product's length: document content, shown as written. `None` for an element
    /// with no words.
    pub words: Option<String>,
}

/// Where a diagnostic stands as a person reading the document finds it: the part by its
/// number and the element by what it is ([`ElementDescription`]), with no file name or source
/// position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DiagnosticPlace {
    /// The part's number, from 1, in document order; `None` for a diagnostic that stands on
    /// no part the product numbers.
    pub page: Option<usize>,
    /// The part's key.
    pub page_key: Option<String>,
    /// The element inside the part the diagnostic is about; `None` where it is about the
    /// part itself or names no element.
    pub element: Option<ElementDescription>,
}

/// A diagnostic and where it stands. The diagnostic is the one the check found, shared: placing
/// a check's diagnostics copies none of them.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PlacedDiagnostic {
    pub diagnostic: Arc<Diagnostic>,
    pub place: DiagnosticPlace,
}
