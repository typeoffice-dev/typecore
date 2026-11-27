//! What the source transform and the provenance read of the product's component library
//! ([`ProductLibrary`]): the modules its library designs are written in, the module a call of
//! a library or a document component draws through, and the names the product's JSX runtime
//! registers. The product builds what it hands over once; nothing here asks it per call.

use std::collections::BTreeSet;
use std::fmt;

use typecore_registry::ProductComponents;

/// The product's component library, as the source transform and the provenance read it.
pub trait ProductLibrary: Sync {
    /// The source of the library design module at `path`, which no document file holds;
    /// `None` for a path that is no library design module.
    fn design_module(&self, path: &str) -> Option<&str>;

    /// The module of the library tree design a call of the library tag `tag` naming `design`
    /// (none: the contract's default) draws through; `None` for a tag that is no library tag
    /// and for a design the registry expands.
    fn library_design_module(&self, tag: &str, design: Option<&str>) -> Option<&str>;

    /// The module of the tree design a call of `tag` naming `design` (none: the default)
    /// draws through, from the document's own component records, each file read by `read`
    /// by its document path; `None` where the document records no such design.
    fn document_design_module(
        &self,
        read: &dyn Fn(&str) -> Option<String>,
        tag: &str,
        design: Option<&str>,
    ) -> Option<String>;

    /// The prop a JSX element names its design by.
    fn design_prop(&self) -> &str;

    /// The names the JSX runtime takes as components when an element names them as a string.
    fn registered_names(&self) -> &BTreeSet<String>;

    /// The components a paragraph takes as children: its runs.
    fn paragraph_runs(&self) -> &BTreeSet<String>;

    /// The components that take a run as a child, whose words a translation wraps in one.
    fn run_parents(&self) -> &BTreeSet<String>;
}

/// A product as the authoring reads it: its registration, whose packages a document imports
/// components from, and its component library.
#[derive(Clone, Copy)]
pub struct Product {
    pub components: &'static ProductComponents,
    pub library: &'static dyn ProductLibrary,
}

impl fmt::Debug for Product {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Product")
            .field("package", &self.components.package)
            .finish_non_exhaustive()
    }
}

/// Two products are the same when they register the same components package.
impl PartialEq for Product {
    fn eq(&self, other: &Self) -> bool {
        self.components.package == other.components.package
    }
}
