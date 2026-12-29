//! What a product does inside the memoized build ([`Product`]) and what it reads of a
//! document's files before the modules are evaluated ([`ProductInputs`]). The memo holds both
//! as trait objects, so no shared type takes the product as a parameter.

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use typecore_author::Product as AuthorProduct;
use typecore_font::AppFonts;
use typecore_model::assets::{AssetSource, DocumentFiles};
use typecore_registry::diagnostic::Diagnostic;
use typecore_registry::part::PartChanges;
use typecore_registry::variants::VariantSelection;
use typecore_registry::{BuildProgress, Node, Profiles, Replaced};
use typecore_script::{Evaluated, ModuleSources, ProductModules};

use crate::data::DataReport;
use crate::{
    Built, Changed, DocError, DocumentFaces, PartMemo, PartWork, PlacedDiagnostic, VariantCache,
};

/// A future the memo runs on the thread that builds: it may hold the memo's own state.
pub type LocalBoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// What the memo hands the product's step of one build: the evaluated tree and every input
/// the step reads beside it.
pub struct BuildRequest<'a> {
    pub evaluated: &'a Evaluated,
    pub files: &'a dyn DocumentFiles,
    /// The files changed since the last build.
    pub changed: &'a Changed,
    /// The app font set text is measured in; `None` measures by estimate.
    pub fonts: Option<&'a Arc<AppFonts>>,
    /// The faces of the document's own fonts, kept by content.
    pub faces: &'a mut DocumentFaces,
    /// What the variants and the data references found, put beside the build's findings.
    pub findings: &'a [Diagnostic],
    /// The modules the build was told are unchanged, when it was told which changed.
    pub unchanged: Option<&'a BTreeSet<String>>,
    /// The units a preview builds with their content, by position; `None` builds every unit.
    pub preview: Option<&'a BTreeSet<usize>>,
    /// The build the units' hashes are taken from where a unit is the one it held.
    pub before: Option<&'a Built>,
    /// The children of the root, by index and in order, that differ from the tree `before` was
    /// built from, when they are all that differs: every other child is the very node that tree
    /// holds, the root's own props, key and position are that tree's, and nothing else this
    /// step reads has changed since. `None` where anything else may have.
    pub renewed: Option<&'a [usize]>,
    /// Where the build's asset store reads a released asset again, and the bytes it may hold.
    pub assets: Option<&'a (Arc<dyn AssetSource>, usize)>,
    /// Where the build reports its phase and the units it built.
    pub progress: Option<&'a Arc<BuildProgress>>,
}

/// What a product does inside the memoized build, after evaluation and before drawing.
pub trait Product: Send + Sync + 'static {
    /// An empty memo of the product's units.
    fn new_memo(&self) -> Box<dyn PartMemo + Send>;

    /// Builds the units of `request.evaluated`, taking from `memo` every unit whose nodes and
    /// inherited inputs did not change, and writes the work it did into `work`. It yields
    /// between units, so an owner with no thread to spare runs it between its frames.
    fn build<'a>(
        &'a self,
        request: BuildRequest<'a>,
        memo: &'a mut dyn PartMemo,
        work: &'a mut PartWork,
    ) -> LocalBoxFuture<'a, Result<Built, DocError>>;

    /// Holds in `replaced` a share of each part of `was` that `is`, the build of `memo` after
    /// it, does not hold: its units and what was found of them, with what `memo` kept of `was`
    /// and `is` took nothing from, which `memo` lets go of.
    fn hold_replaced(
        &self,
        memo: &mut dyn PartMemo,
        was: &Built,
        is: &Built,
        replaced: &mut Replaced,
    );

    /// The units whose drawing may differ between two builds: units of a different hash, and
    /// the units that inherit from a changed unit.
    fn changes(&self, old: &Built, new: &Built) -> PartChanges;

    /// Lets the asset store of `built`'s model release what `source` reads again, down to
    /// `budget` bytes held.
    fn release_assets(&self, built: &mut Built, source: &Arc<dyn AssetSource>, budget: usize);

    /// Each of `diagnostics` with where it stands in the evaluated tree `root` (a build that
    /// failed keeps it), in the order given.
    fn place(&self, root: &Node, diagnostics: &[Arc<Diagnostic>]) -> Vec<PlacedDiagnostic>;
}

/// What a changed file is to the product's inputs, beside modules, fonts and variant files,
/// which the memo tells apart itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    /// A file the queries read and no build does.
    Query,
    /// The document's configuration.
    Config,
    /// A component's record, which reaches the evaluation through its host module.
    Record,
    /// Any other file: the product's step reads it.
    Other,
}

/// The module copies a variant selection writes, with what applying it found.
pub trait Overlaid {
    /// What the variant settings and files found.
    fn findings(&self) -> &[Diagnostic];
    /// Whether no module copy is written.
    fn is_empty(&self) -> bool;
    /// `base` with the module copies in place of the modules.
    fn files<'a>(&'a self, base: &'a dyn DocumentFiles) -> Box<dyn DocumentFiles + 'a>;
    /// `error` with its positions moved to the sources as written.
    fn script_error(&self, error: DocError) -> DocError;
    /// `report` with its positions moved to the sources as written.
    fn data_report(&self, report: DataReport) -> DataReport;
    /// What the copies evaluated to, its positions moved to the sources as written and the
    /// selection applied, with the findings of the files and of the tree's `Variant`s;
    /// `holds` is whether a `Variant` stands in the tree.
    fn finish(
        self: Box<Self>,
        evaluated: Evaluated,
        selection: &VariantSelection,
        holds: bool,
    ) -> (Evaluated, Vec<Diagnostic>);
}

/// What a product reads of a document's files before its modules are evaluated: its
/// configuration and the modules' lint profiles, the variant copies, the component records and
/// the links, the stand-ins a preview evaluates. These steps run before evaluation, so the
/// memo asks them of the product beside the build of its units.
pub trait ProductInputs: Send + Sync + 'static {
    /// The components and library the document's modules are transformed and indexed
    /// against.
    fn author(&self) -> AuthorProduct;
    /// The modules the evaluator compiles in.
    fn modules(&self) -> &'static dyn ProductModules;
    /// Reads the configuration and the modules' lint profiles into `memo`, again only for the
    /// modules `modules_changed` names when it names them, and answers the profiles.
    fn check(
        &self,
        files: &dyn DocumentFiles,
        memo: &mut dyn PartMemo,
        modules_changed: Option<&BTreeSet<String>>,
    ) -> Profiles;
    /// The module copies `selection` writes, read through the configuration `memo` holds.
    fn overlays(
        &self,
        files: &dyn DocumentFiles,
        memo: &dyn PartMemo,
        selection: &VariantSelection,
        cache: &mut VariantCache,
    ) -> Box<dyn Overlaid>;
    /// Links the transformed `modules` of `files`, whose entry is `entry`, to the components
    /// they name (`tags`, by module path).
    fn link<'t>(
        &self,
        files: &dyn DocumentFiles,
        entry: &str,
        modules: &mut ModuleSources,
        tags: &dyn Fn(&str) -> Option<&'t BTreeSet<String>>,
    );
    /// The identity of the component records the build reads.
    fn records(&self, files: &dyn DocumentFiles) -> [u8; 32];
    /// Whether the configuration differs from the one `memo` last read only in what the
    /// records already carry; `memo` keeps the one read now.
    fn config_kept(&self, files: &dyn DocumentFiles, memo: &mut dyn PartMemo) -> bool;
    /// What a changed file at `path` is to the product's inputs.
    fn kind(&self, path: &str) -> InputKind;
    /// Whether `built`'s model holds the file at `path` among its own (an embedded data file).
    fn holds_file(&self, built: &Built, path: &str) -> bool;
    /// The stand-in a preview evaluates in place of the unit module `source`, if it has one.
    fn stand_in(&self, source: &str) -> Option<String>;
    /// The units of the evaluated tree `root`, in order.
    fn units<'n>(&self, root: &'n Node, out: &mut Vec<&'n Node>);
}
