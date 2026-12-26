//! What the drawers read of the document beyond the element ([`DrawingResources`],
//! [`DrawingFiles`], [`LinkTargets`]): where a link goes, the files
//! its pictures, media and ink name, and the chart and diagram parts, each by the relationship
//! target the element names.

use std::sync::Arc;

use typecore_draw::Link;
use typecore_model::parts::{Chart, Diagram, ExtendedChart};
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;

/// The document's files, which a fill, a line, a picture or ink reads its bytes from.
pub trait DrawingFiles {
    /// The bytes of the document's file at `path` (a relationship's asset target), read again
    /// where the store released them; `None` when the document holds no such file or it
    /// cannot be read again.
    fn file(&self, path: &str) -> Option<Arc<[u8]>>;
}

/// The document's files and DrawingML parts as the drawers read them, the parts living as long
/// as the document (`'d`). A drawer reads nothing else of the document while it draws.
pub trait DrawingResources<'d>: DrawingFiles {
    /// The chart part a `RelTarget::Chart` names.
    fn chart(&self, index: usize) -> Option<&'d Chart>;
    /// The extended chart part a `RelTarget::ExtendedChart` names.
    fn extended_chart(&self, index: usize) -> Option<&'d ExtendedChart>;
    /// The diagram a `RelTarget::Diagram` names.
    fn diagram(&self, index: usize) -> Option<&'d Diagram>;
}

/// The product's reading of where a link goes: a move to one of its units by number, a named
/// place, an address, a file or another document, or nothing the drawing can carry.
pub trait LinkTargets {
    /// Where `link` goes, its relationship found in `rels`.
    fn link(&self, link: &a::Hyperlink, rels: &[Relationship]) -> Option<Link>;
}

/// Where the link an element or a run states goes, as `targets` reads it. A link whose scheme runs
/// code is left out: no viewer follows one, a backend refuses a page that holds one, and what is
/// copied from a web page brings them (`javascript:void(0)`).
pub(crate) fn carried_link(
    targets: &dyn LinkTargets,
    stated: Option<&a::Hyperlink>,
    rels: &[Relationship],
) -> Option<Link> {
    targets.link(stated?, rels).filter(|link| !link.runs_code())
}
