//! A document built from its sources ([`Built`]): the product's model of it and what every
//! product's build records the same way.

use std::sync::Arc;

use typecore_registry::diagnostic::Diagnostic;
use typecore_registry::layout::LayoutPlan;
use typecore_registry::part::PartIndex;
use typecore_registry::sites::Sites;

use crate::data::{DataFile, DataUse};
use crate::model::SharedModel;
use crate::modules::ModuleIndexes;

/// A document built from its sources: the product's model, read through
/// [`DocumentModel`](crate::DocumentModel), beside what the build found, where it wrote each element, the layout
/// trees it laid out by, the data it read, its units and the modules' structure indexes.
#[derive(Debug, Clone)]
pub struct Built {
    /// The document as its product built it.
    pub model: SharedModel,
    /// The build's units in document order, with the hash of what the build made of each.
    pub parts: PartIndex,
    /// What the build found that does not keep the document from being built. A build that follows
    /// an edit shares each finding it did not make anew with the build before it.
    pub diagnostics: Vec<Arc<Diagnostic>>,
    /// Where the document's elements were written, shared by the copies of the build.
    pub sites: Arc<Sites>,
    /// The layout trees the document was laid out by.
    pub plan: LayoutPlan,
    /// The data files the document's modules name, as the build read them: an owner watches
    /// these.
    pub data_files: Vec<DataFile>,
    /// Every read the document's modules make of a data file, with the value it gave.
    pub data_uses: Vec<DataUse>,
    /// The structure indexes of the modules, made on first ask and shared by every build of
    /// one memo, each kept until an edit writes its module.
    pub modules: Arc<ModuleIndexes>,
}

impl Built {
    /// What the build found, each finding by itself: copied where another build shares it.
    #[must_use]
    pub fn into_diagnostics(self) -> Vec<Diagnostic> {
        let found = self.diagnostics.into_iter();
        found.map(Arc::unwrap_or_clone).collect()
    }
}

/// Two builds are equal when their models are the same document and every other part is
/// equal.
impl PartialEq for Built {
    fn eq(&self, other: &Self) -> bool {
        let Built {
            model,
            parts,
            diagnostics,
            sites,
            plan,
            data_files,
            data_uses,
            modules,
        } = self;
        model.same(&*other.model)
            && *parts == other.parts
            && same_findings(diagnostics, &other.diagnostics)
            && *sites == other.sites
            && *plan == other.plan
            && *data_files == other.data_files
            && *data_uses == other.data_uses
            && *modules == other.modules
    }
}

/// Whether two builds found the same: a finding both share is told by its pointer.
fn same_findings(a: &[Arc<Diagnostic>], b: &[Arc<Diagnostic>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b) || a == b)
}
