//! The memoized build: a document's build run again with what the build before it computed
//! from the same input, through its product ([`Product`], [`ProductInputs`]).
//!
//! What is kept between builds is what the steps would compute again:
//!
//! - each module's transformed code, keyed by its path and the SHA-256 of its source, so only
//!   a changed module is transformed again;
//! - the evaluated tree with the build made from it, so a change that evaluates to the same
//!   tree (a comment, formatting), touches no file that is not a module and keeps the app font
//!   set and the modules' lint profiles builds nothing. The product's step also reads the
//!   files that are not modules (pictures, fonts, preserved parts), so a change to one of
//!   those always builds;
//! - what the product's step keeps of its units ([`PartMemo`]), so a build writes again only
//!   the units whose nodes or inherited inputs changed;
//! - the faces of the document's own fonts, by content ([`DocumentFaces`]), so a font is read and
//!   parsed once while its content stays;
//! - the structure index and translation units of each module a variant build reads
//!   ([`VariantCache`]), by content; the module copies a selection evaluates are transformed
//!   and evaluated like any module, so only a copy that changed is transformed and run again;
//! - the evaluation engine with the document's modules loaded in it (`Evaluator`), so an
//!   evaluation runs again only the modules whose source changed, and the modules importing
//!   them, transitively, where they use what changed in more than an element. A document one of
//!   whose modules can write state another module's evaluation reads runs every module on a new
//!   engine;
//! - each module's data references, kept with its transform, and each data file they name as
//!   read, by its content. A change to a data file and no other file that is not a module runs
//!   again the modules that name it and the modules importing them, and writes again the units
//!   whose nodes the new values change.
//!
//! Given a source to read them again from ([`Memo::release_assets`]), each build's asset store
//! releases pictures and media down to a budget, in the build the memo keeps and the copy it
//! returns alike.
//!
//! A copy of the document built beside it (a data row's values shown in it) builds through a
//! memo of its own that starts where the document's stands ([`Memo::fork`]).
//!
//! Bound: one transformed module per module source of the document, entries of sources that
//! left it released on the next build; what the product's memo bounds; one parsed font per
//! distinct content under `fonts/` and per embedded part in the last build; one structure
//! index per module the variant builds read; one engine holding the document's modules and
//! superseded module instances up to their source bytes; one read data file per path and
//! encoding the modules name; what the last builds replaced, until it is freed
//! ([`Memo::free_replaced`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use typecore_font::{AppFonts, InstalledSeen};
use typecore_model::assets::{AssetError, AssetId, AssetSource, Assets, DocumentFiles, FileBytes};
use typecore_registry::diagnostic::Diagnostic;
use typecore_registry::steps::{block_on, yield_now};
use typecore_registry::variants::{VARIANT, VariantSelection, holds_variant, is_variant_path};
use typecore_registry::{Bakes, BuildPhase, BuildProgress, Child, Profiles, Replaced, Shared};
use typecore_script::{
    Evaluated, Evaluator, ModuleChanges, ModuleSources, Renewed, Spare, SpareRequest,
};

use crate::data::{DataCache, DataHost, DataReport, readers, report, wanted};
use crate::product::{BuildRequest, InputKind, Product, ProductInputs};
use crate::{
    Built, Changed, DocError, DocumentFaces, EvalWork, ModuleIndexes, PartMemo, PartWork,
    ProductError, TransformCache, VariantCache, is_font_path, is_module,
};

mod replaced;

/// The least total source of the unit modules that have a stand-in for a preview to evaluate
/// them as stand-ins: below it the evaluation of the document costs less than the second
/// evaluation of the module shown and the evaluation of the others again after it save.
pub const STUB_MIN_BYTES: usize = 256 * 1024;

/// The work the builds have done, counted per step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Work {
    /// The work of the product's step, in units.
    pub parts: PartWork,
    /// Modules transformed.
    pub transforms: u64,
    /// Modules whose source the build read to tell whether it changed; the others were taken
    /// from the build before unread.
    pub modules_compared: u64,
    /// Documents evaluated.
    pub evaluations: u64,
    /// Modules handed to the evaluations: every module of the document to one not told which
    /// changed, and to one told so, while the engine kept on holds the others, those changed
    /// alone.
    pub modules_handed: u64,
    /// Unit modules a preview evaluated as their stand-ins and not as written.
    pub modules_stubbed: u64,
    /// Spare engines taken in place of the kept one, started away from the edits
    /// ([`Memo::take_spare`]).
    pub spares_taken: u64,
    /// Evaluations that ran every module on a new engine; the others ran again only the
    /// modules an edit reached.
    pub full_evaluations: u64,
    /// Modules run again by the evaluations that kept the others.
    pub modules_rerun: u64,
    /// Evaluations that ran only the modules an edit changed and put their new exports in the
    /// tree where the old ones stood, in place of running the modules importing them.
    pub relinked_evaluations: u64,
    /// Elements of the evaluated trees read from the engine; the others were taken as the
    /// evaluation before read them.
    pub elements_read: u64,
    /// Elements the JSX runtime made, function component calls among them; the others were
    /// taken from the evaluation before.
    pub elements_made: u64,
    /// Elements the JSX runtime looked at to make the calls of the modules an edit ran again
    /// where they stand in the tree it kept: those a call made again changed and those that hold
    /// one of them.
    pub elements_walked: u64,
    /// Links between elements the JSX runtime followed from those calls to what holds them; a
    /// list of children is not looked through.
    pub entries_scanned: u64,
    /// Units built from an evaluated tree and laid out.
    pub builds: u64,
    /// Font files under `fonts/` and embedded font parts read and parsed, by the builds and by
    /// the readings handed [`Memo::document_faces`].
    pub faces_parsed: u64,
    /// Data files read and parsed; a file whose content the build before read is taken from
    /// then.
    pub data_reads: u64,
    /// Corrected pictures computed from their originals; a picture an earlier build computed
    /// with the same original and corrections is taken from then
    /// (`typecore_registry::Bakes`).
    pub pictures_corrected: u64,
    /// Provisional pictures a deferred build made in place of a corrected picture it put off
    /// (`typecore_registry::Bakes::set_deferred`); a provisional picture an earlier build made
    /// with the same original and corrections is taken from then.
    pub pictures_previewed: u64,
}

/// Whether a `Variant` stands under each child of the last tree's root: a child the tree
/// shares with the one before holds what it held.
///
/// Bound: one entry per child of the last tree's root.
#[derive(Default)]
struct VariantHolds {
    /// Which of the root's children the last tree read put anew.
    read: Option<Renewed>,
    /// By the root's children, in order: the element and whether a `Variant` stands at or
    /// under it; none for a text.
    children: Vec<Option<(Shared, bool)>>,
    /// The children one stands at or under.
    holding: usize,
}

impl VariantHolds {
    /// Whether a `Variant` stands anywhere under the root of `evaluated`. An evaluation that
    /// tells what it put anew in the tree read last is asked for those children alone.
    fn holds(&mut self, evaluated: &Evaluated) -> bool {
        let root = &evaluated.root;
        let places = self
            .read
            .as_ref()
            .and_then(|read| evaluated.renewed.since(read))
            .filter(|_| self.children.len() == root.children.len());
        match places {
            Some(places) => {
                for &at in places {
                    let Some((now, was)) = root.children.get(at).zip(self.children.get_mut(at))
                    else {
                        continue;
                    };
                    self.holding -= usize::from(was.as_ref().is_some_and(|(_, holds)| *holds));
                    *was = Self::child(now);
                    self.holding += usize::from(was.as_ref().is_some_and(|(_, holds)| *holds));
                }
            }
            None => {
                let before: HashMap<usize, (Shared, bool)> = std::mem::take(&mut self.children)
                    .into_iter()
                    .flatten()
                    .map(|(n, holds)| (n.as_ptr() as usize, (n, holds)))
                    .collect();
                self.children = root
                    .children
                    .iter()
                    .map(|child| match child {
                        Child::Node(n) => match before.get(&(n.as_ptr() as usize)) {
                            Some((kept, holds)) if Shared::ptr_eq(kept, n) => {
                                Some((n.clone(), *holds))
                            }
                            _ => Self::child(child),
                        },
                        Child::Text(_) => None,
                    })
                    .collect();
                self.holding = self
                    .children
                    .iter()
                    .flatten()
                    .filter(|(_, holds)| *holds)
                    .count();
            }
        }
        self.read = Some(evaluated.renewed.clone());
        self.holding > 0
    }

    /// `child` with whether a `Variant` stands at or under it; none for a text.
    fn child(child: &Child) -> Option<(Shared, bool)> {
        match child {
            Child::Node(n) => Some((n.clone(), n.component == VARIANT || holds_variant(n))),
            Child::Text(_) => None,
        }
    }
}

/// Whether `now` evaluated to what `last` did: an evaluation that tells which of the root's
/// children it put anew in that very tree is compared at those alone.
fn same_tree(last: &Evaluated, now: &Evaluated) -> bool {
    match now.renewed.since(&last.renewed) {
        Some(places) => {
            last.diagnostics == now.diagnostics
                && places
                    .iter()
                    .all(|&at| last.root.children.get(at) == now.root.children.get(at))
        }
        None => last == now,
    }
}

/// The app font set a build measured with, the faces that had arrived in it then
/// ([`AppFonts::generation`]) and the installed faces it read ([`AppFonts::installed_seen`]): a
/// set to which a face arrived since measures differently, and a change of the installed faces
/// measures differently the units that asked for a family it touched.
#[derive(Clone)]
pub struct FontsSeen {
    fonts: Option<Arc<AppFonts>>,
    generation: u64,
    installed: InstalledSeen,
}

impl FontsSeen {
    /// `fonts` as it stands now.
    pub fn of(fonts: Option<&Arc<AppFonts>>) -> Self {
        Self {
            fonts: fonts.cloned(),
            generation: fonts.map_or(0, |f| f.generation()),
            installed: fonts.map(|f| f.installed_seen()).unwrap_or_default(),
        }
    }

    /// Whether `fonts` is the set this saw, whatever has arrived in it since.
    pub fn same_set(&self, fonts: Option<&Arc<AppFonts>>) -> bool {
        match (self.fonts.as_ref(), fonts) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    /// Whether a build with `fonts` now measures as the one that saw this did.
    pub fn is(&self, fonts: Option<&Arc<AppFonts>>) -> bool {
        self.is_set(fonts) && self.installed.is(&installed_of(fonts))
    }

    /// Whether `fonts` now is the set this saw, with the same faces arrived in it, whatever
    /// the installed faces did since.
    pub fn is_set(&self, fonts: Option<&Arc<AppFonts>>) -> bool {
        let same = match (self.fonts.as_ref(), fonts) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same && self.generation == fonts.map_or(0, |f| f.generation())
    }

    /// The family names whose installed face changed since this saw them, spelled as
    /// [`InstalledRecord::asked`](typecore_font::InstalledRecord::asked) spells them;
    /// `None` when every family may measure differently.
    pub fn installed_changes(&self, fonts: Option<&Arc<AppFonts>>) -> Option<BTreeSet<String>> {
        self.installed.changed_families(&installed_of(fonts))
    }
}

fn installed_of(fonts: Option<&Arc<AppFonts>>) -> InstalledSeen {
    fonts.map(|f| f.installed_seen()).unwrap_or_default()
}

/// The modules a build hands its evaluation: every one of the document's, or what an edit
/// changed of those the engine kept on holds.
enum Handed {
    All(ModuleSources),
    Changes(ModuleChanges),
}

/// Why a kept tree did not build, as the memo keeps it for a build of the same inputs.
#[derive(Debug, Clone)]
enum Failure {
    Model(Vec<Diagnostic>),
    Product(Arc<dyn ProductError>),
}

impl Failure {
    fn into_error(self) -> DocError {
        match self {
            Failure::Model(findings) => DocError::Model(findings),
            Failure::Product(error) => DocError::Product(error),
        }
    }
}

#[derive(Clone)]
struct Last {
    /// The tree evaluated, the selection applied to it.
    evaluated: Evaluated,
    /// What the variant settings, files and `Variant`s found.
    variant_findings: Vec<Diagnostic>,
    /// What the data references read and found.
    data: DataReport,
    fonts: FontsSeen,
    /// The modules' lint profiles: an import marker written in place of a comment changes
    /// them and leaves the tree as it was.
    profiles: Profiles,
    /// The component records it read ([`ProductInputs::records`]).
    records: [u8; 32],
    /// The corrected pictures put off that had landed when it began
    /// (`typecore_registry::Bakes::landed`): a build after another lands is made again.
    landed: u64,
    built: Result<Built, Failure>,
}

/// `base` with the unit modules `stubs` names read as their stand-ins.
struct StandIns<'f> {
    base: &'f dyn DocumentFiles,
    stubs: &'f BTreeMap<String, String>,
}

impl DocumentFiles for StandIns<'_> {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        self.base.paths()
    }

    fn paths_under<'a>(&'a self, prefix: &'a str) -> Box<dyn Iterator<Item = &'a str> + 'a> {
        self.base.paths_under(prefix)
    }

    fn contains(&self, path: &str) -> bool {
        self.base.contains(path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        match self.stubs.get(path) {
            Some(stub) => Ok(FileBytes::Borrowed(stub.as_bytes())),
            None => self.base.read(path),
        }
    }

    fn id(&self, path: &str) -> Result<AssetId, AssetError> {
        match self.stubs.get(path) {
            Some(stub) => Ok(AssetId::of(stub.as_bytes())),
            None => self.base.id(path),
        }
    }

    fn assets(&self) -> Assets {
        self.base.assets()
    }

    fn put(&self, path: &str, assets: &mut Assets) -> Result<AssetId, AssetError> {
        self.base.put(path, assets)
    }
}

/// What the memoized build keeps between builds.
pub struct Memo {
    product: Arc<dyn Product>,
    inputs: Arc<dyn ProductInputs>,
    /// What the product's step keeps.
    part: Box<dyn PartMemo + Send>,
    /// Each module's source, transformed code and whether it can write state another
    /// module's evaluation reads, by path.
    transformed: TransformCache,
    /// The engine the document evaluates in, with the modules no edit reached since loaded.
    evaluator: Evaluator,
    /// Whether the engine kept holds the modules the last build linked, as it read them: the
    /// next build told which modules changed hands it those alone.
    modules_held: bool,
    /// Whether the engine kept is a spare taken since the last build ([`Memo::take_spare`]):
    /// started from the modules and data as they were when it was asked for, so the next
    /// evaluation compares every module and runs again every module reading a data file.
    spare_taken: bool,
    /// What the last build evaluated, the app font set it measured with, and what it built.
    last: Option<Last>,
    /// The faces of the fonts under `fonts/` and of the embedded parts, by content.
    faces: DocumentFaces,
    /// The data files the modules name, as read, by content.
    data: DataCache,
    /// Where every build's asset store reads a released asset again, and the bytes it
    /// may hold after a build.
    assets: Option<(Arc<dyn AssetSource>, usize)>,
    /// The modules' structure indexes the variant builds resolve keys against.
    variants: VariantCache,
    /// Whether a `Variant` stands under each child of the last tree's root.
    holds: VariantHolds,
    /// What the builds replaced ([`Memo::free_replaced`]).
    replaced: Replaced,
    /// Whether the last build read a module copy a variant overlaid.
    overlaid: bool,
    /// Where the builds report their step and the units they built, while an owner follows
    /// them ([`Memo::set_progress`]).
    progress: Option<Arc<BuildProgress>>,
    /// The least total source of the unit modules that have a stand-in for a preview to use
    /// them ([`Memo::set_stub_min_bytes`]); [`STUB_MIN_BYTES`] when none was set.
    stub_min_bytes: Option<usize>,
    /// The modules' structure indexes every build of the memo shares, without those of the
    /// modules each build is told were written.
    modules: Arc<ModuleIndexes>,
    /// The files told changed that no build has answered for: a build that ended before it had
    /// an answer the same files give again (a module that does not transform, a script that
    /// fails) or was let go between two steps leaves them to the next, which reads them too.
    unread: Changed,
    work: Work,
}

impl Memo {
    /// A memo of no build yet, building through `product` with what `inputs` reads.
    pub fn new(product: Arc<dyn Product>, inputs: Arc<dyn ProductInputs>) -> Self {
        let part = product.new_memo();
        let author = inputs.author();
        Memo {
            transformed: TransformCache::new(author.components),
            evaluator: Evaluator::new(inputs.modules()),
            modules_held: false,
            spare_taken: false,
            modules: Arc::new(ModuleIndexes::new(author)),
            product,
            inputs,
            part,
            last: None,
            faces: DocumentFaces::default(),
            data: DataCache::default(),
            assets: None,
            variants: VariantCache::default(),
            holds: VariantHolds::default(),
            replaced: Replaced::default(),
            overlaid: false,
            progress: None,
            stub_min_bytes: None,
            unread: Changed::none(),
            work: Work::default(),
        }
    }

    /// A memo of its own that starts where this one stands, for the builds of a copy of the
    /// document beside this one's: told the files the copy differs in, its first build takes
    /// from this memo's last one every unit those files do not reach, and each build after it
    /// from its own last one. What this one was told and has not read yet is told to the fork's
    /// first build too. Nothing either memo builds from then on reaches the other.
    ///
    /// What is kept is shared (the units, the transformed modules, the parsed fonts, the data
    /// files read, the corrected pictures' bytes); the evaluation engine is the copy's own,
    /// started by its first build, which runs every module once. Making the fork costs one entry
    /// for each module and unit held: it is made when a copy is opened, never by an edit.
    #[must_use]
    pub fn fork(&self) -> Self {
        let modules = Arc::new(ModuleIndexes::new(self.inputs.author()));
        let mut last = self.last.clone();
        if let Some(Last {
            built: Ok(built), ..
        }) = &mut last
        {
            built.modules = Arc::clone(&modules);
        }
        Memo {
            product: Arc::clone(&self.product),
            inputs: Arc::clone(&self.inputs),
            part: self.part.fork(),
            transformed: self.transformed.fork(),
            evaluator: Evaluator::new(self.inputs.modules()),
            modules_held: false,
            spare_taken: false,
            last,
            faces: self.faces.fork(),
            data: self.data.clone(),
            assets: self.assets.clone(),
            variants: self.variants.clone(),
            holds: VariantHolds::default(),
            replaced: Replaced::default(),
            overlaid: self.overlaid,
            progress: None,
            stub_min_bytes: self.stub_min_bytes,
            modules,
            unread: self.unread.clone(),
            work: Work::default(),
        }
    }

    /// Builds `files`, reusing what the last build computed from the same input. `changed`
    /// names the files changed since the last build.
    pub fn build(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        changed: &Changed,
    ) -> Result<Built, DocError> {
        self.build_variant(files, entry, fonts, changed, &VariantSelection::default())
    }

    /// Reports the step of the builds from now on and the units they build or take over into
    /// `progress`, or into nothing (`None`). An owner follows the build it wants shown, its first, and
    /// takes the progress back after, so the builds of its edits report nothing.
    pub fn set_progress(&mut self, progress: Option<Arc<BuildProgress>>) {
        self.progress = progress;
    }

    /// Moves the progress followed, if any, to `phase`.
    fn phase(&self, phase: BuildPhase) {
        if let Some(progress) = &self.progress {
            progress.set_phase(phase);
        }
    }

    /// [`build`](Self::build) in a variant selection.
    pub fn build_variant(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        changed: &Changed,
        selection: &VariantSelection,
    ) -> Result<Built, DocError> {
        block_on(self.build_selection_stepping(files, entry, fonts, changed, selection))
    }

    /// [`build`](Self::build) run in steps (`typecore_registry::steps`): it yields between the
    /// modules it transforms and runs, and wherever the product's step yields, so an owner with
    /// no thread to spare runs it between its frames. Run to its end, it makes what
    /// [`build`](Self::build) makes, and keeps in the memo what that keeps.
    pub async fn build_stepping(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        changed: &Changed,
    ) -> Result<Built, DocError> {
        self.build_selection_stepping(files, entry, fonts, changed, &VariantSelection::default())
            .await
    }

    /// [`build_variant`](Self::build_variant) run in steps, as
    /// [`build_stepping`](Self::build_stepping) runs [`build`](Self::build).
    pub async fn build_variant_stepping(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        changed: &Changed,
        selection: &VariantSelection,
    ) -> Result<Built, DocError> {
        self.build_selection_stepping(files, entry, fonts, changed, selection)
            .await
    }

    /// The first build of a document run in steps as
    /// [`build_variant_stepping`](Self::build_variant_stepping) runs it, for showing the units
    /// at `wanted` before the whole document is built: every other unit is built without its
    /// content, so the document has the units, sections and links of the whole, and a unit at
    /// `wanted` is the one the whole's build makes of it. A number past the last unit is the
    /// last. With `stand_ins` the unit modules the document evaluates for other units are
    /// stand-ins ([`STUB_MIN_BYTES`]); without, every module is evaluated as written, which
    /// costs the engine nothing once an evaluation made it so.
    /// The build is not kept as the memo's last: the build of the whole that follows it, with
    /// [`Changed::Files`] of no file, takes the units back from the product's memo and builds
    /// the others, and is the build an edit's is made from. The preview reports no lint
    /// finding.
    #[expect(
        clippy::too_many_arguments,
        reason = "the arguments of the build it previews"
    )]
    pub async fn build_preview_stepping(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        changed: &Changed,
        selection: &VariantSelection,
        wanted: &[usize],
        stand_ins: bool,
    ) -> Result<Built, DocError> {
        self.phase(BuildPhase::Evaluating);
        let wanted: BTreeSet<usize> = wanted.iter().copied().collect();
        let built = self
            .build_selection(
                files,
                entry,
                fonts,
                changed,
                selection,
                Some((&wanted, stand_ins)),
            )
            .await;
        self.phase(BuildPhase::Idle);
        built
    }

    async fn build_selection_stepping(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        changed: &Changed,
        selection: &VariantSelection,
    ) -> Result<Built, DocError> {
        self.phase(BuildPhase::Evaluating);
        let built = self
            .build_selection(files, entry, fonts, changed, selection, None)
            .await;
        self.phase(BuildPhase::Idle);
        built
    }

    /// Whether `path` is a file no module's transform, the configuration, a variant or a
    /// component record is read from: a picture, an ink part, any file only the product's step
    /// reads.
    fn is_plain_file(&self, path: &str) -> bool {
        !matches!(
            self.inputs.kind(path),
            InputKind::Config | InputKind::Record
        ) && !is_variant_path(path)
    }

    async fn build_selection(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        changed: &Changed,
        selection: &VariantSelection,
        preview: Option<(&BTreeSet<usize>, bool)>,
    ) -> Result<Built, DocError> {
        self.free_a_builds_share().await;
        // A build that returns the kept build again, or fails, made no unit anew.
        self.part.begin_build();
        self.unread.extend(changed);
        let changed = &self.unread.clone();
        // The modules this build is told were written lose their indexes, also for the kept
        // build it may return again, which shares the holder.
        self.modules.forget(match changed {
            Changed::All => None,
            Changed::Files(paths) => Some(paths),
        });
        // A build told a file changed reads again an original a computation could not read.
        if !matches!(changed, Changed::Files(paths) if paths.is_empty())
            && let Some(bakes) = self.part.bakes()
        {
            bakes.forget_unreadable();
        }
        // Read before measuring: a face arriving meanwhile makes the next build measure again.
        let measured_with = FontsSeen::of(fonts);
        // Read before building, for the same reason: a picture landing meanwhile is taken by
        // the next build.
        let landed = self.part.bakes().map_or(0, |b| b.landed());
        // Told that only modules and files no module, configuration or record reads changed (a
        // picture, an ink part), the build reads the configuration as it was and the changed
        // modules' profiles alone.
        let modules_changed: Option<BTreeSet<String>> = match changed {
            Changed::Files(paths)
                if paths.iter().all(|p| {
                    is_module(p) || self.inputs.kind(p) == InputKind::Query || self.is_plain_file(p)
                }) =>
            {
                Some(paths.iter().filter(|p| is_module(p)).cloned().collect())
            }
            _ => None,
        };
        let profiles = self
            .inputs
            .check(files, self.part.as_mut(), modules_changed.as_ref());
        let applied =
            self.inputs
                .overlays(files, self.part.as_ref(), selection, &mut self.variants);
        if applied.findings().iter().any(Diagnostic::is_error) {
            return Err(DocError::Model(applied.findings().to_vec()));
        }
        // A preview evaluates the unit modules other than the one it shows as their stand-ins.
        let stubs = match preview {
            Some((wanted, true)) if applied.is_empty() => {
                self.stub_modules(files, entry, wanted).await
            }
            _ => BTreeMap::new(),
        };
        self.work.modules_stubbed += stubs.len() as u64;
        let stubbed = StandIns {
            base: files,
            stubs: &stubs,
        };
        let copies = applied.files(&stubbed);
        // Told which files changed, and none but modules, the build reads no other module's
        // source again: an unchanged module transforms and links as it did.
        // A module copy a variant overlaid, in this build or the last, is read again.
        let overlaid = !applied.is_empty() || !stubs.is_empty();
        let hint = modules_changed.filter(|_| !overlaid && !self.overlaid);
        self.overlaid = overlaid;
        // Told which modules changed, of modules the engine kept on holds as the last
        // evaluation read them, the evaluation is handed those alone. A build that ends before
        // it evaluates leaves the engine holding modules older than the next build's changes.
        let spare_taken = self.spare_taken;
        let engine_holds = std::mem::take(&mut self.modules_held)
            && !spare_taken
            && self.evaluator.holds_modules();
        let modules = match hint.as_ref().filter(|_| engine_holds) {
            Some(changed) => self
                .transformed
                .transform_changed_stepping(&*copies, changed)
                .await
                .map_err(DocError::from)
                .map(|changes| Handed::Changes(self.link_changes(files, entry, changes))),
            None => self
                .linked(files, &*copies, entry, hint.as_ref())
                .await
                .map(Handed::All),
        };
        let records = self.inputs.records(files);
        let sites = self.transformed.sites().clone();
        let wanted = wanted(&sites);
        let reads_before = self.data.reads;
        let store = self.data.store(files, &wanted);
        self.work.data_reads += self.data.reads - reads_before;
        // A data file is read by the evaluation alone, unless the last build also holds it as
        // one of its own files (an embedded workbook).
        let data_paths: BTreeSet<&str> = wanted.iter().map(|(p, _)| p.as_str()).collect();
        let versions_only = self.inputs.config_kept(files, self.part.as_mut());
        let kept = self.kept();
        let inputs = &self.inputs;
        let held_file = |path: &str| kept.is_some_and(|b| inputs.holds_file(b, path));
        let (others_changed, data_changed) = match changed {
            Changed::All => (true, BTreeSet::new()),
            Changed::Files(paths) => {
                // A file the queries read is read by no build, a variant file reaches the build
                // through the module copies alone, and a component's record reaches the
                // evaluation as a module does, through its host module, and the build through
                // the records the last build is kept by. A configuration edit the records carry
                // reaches the build through those records too. A font file under `fonts/`
                // reaches the product's step alone, which lays out again the units whose text
                // named a family the file carries.
                let others: Vec<&String> = paths
                    .iter()
                    .filter(|p| {
                        let kind = self.inputs.kind(p);
                        !is_module(p)
                            && kind != InputKind::Query
                            && !is_variant_path(p)
                            && kind != InputKind::Record
                            && !is_font_path(p)
                            && !(kind == InputKind::Config && versions_only)
                    })
                    .collect();
                let data: BTreeSet<String> = others
                    .iter()
                    .filter(|p| data_paths.contains(p.as_str()) && !held_file(p))
                    .map(|p| p.to_string())
                    .collect();
                (others.len() > data.len(), data)
            }
        };
        // A font file told to have changed under `fonts/` is read by the product's step alone.
        let folder_told =
            matches!(changed, Changed::Files(paths) if paths.iter().any(|p| is_font_path(p)));
        // A change to a file that is not a module builds again, but the units the build
        // before made stay the basis their hashes are taken from.
        let held = if others_changed {
            self.part.inputs_changed();
            self.last.take()
        } else {
            None
        };
        let modules = modules.map_err(|e| applied.script_error(e))?;
        self.work.evaluations += 1;
        let reuse = self.transformed.stateless();
        self.evaluator
            .set_host(Some(Arc::new(DataHost(Arc::clone(&store)))));
        let again = if spare_taken {
            readers(&sites, &wanted.iter().map(|(p, _)| p.clone()).collect())
        } else {
            readers(&sites, &data_changed)
        };
        // A spare engine is compared module by module with what the build linked.
        let hint = hint.filter(|_| !spare_taken);
        let handed = match modules {
            Handed::Changes(changes) => {
                self.work.modules_handed += changes.len() as u64;
                self.evaluator
                    .evaluate_edited_stepping(changes, entry, reuse, &again)
                    .await
            }
            Handed::All(modules) => {
                self.work.modules_handed += modules.len() as u64;
                Some(
                    self.evaluator
                        .evaluate_changed_stepping(modules, entry, reuse, &again, hint.as_ref())
                        .await,
                )
            }
        };
        // An engine that holds no modules after all is handed every one.
        let evaluated = match handed {
            Some(evaluated) => evaluated,
            None => {
                let modules = self
                    .linked(files, &*copies, entry, hint.as_ref())
                    .await
                    .map_err(|e| applied.script_error(e))?;
                self.work.modules_handed += modules.len() as u64;
                self.evaluator
                    .evaluate_changed_stepping(modules, entry, reuse, &again, hint.as_ref())
                    .await
            }
        };
        // Only an evaluation that ended has compared the spare: a build let go before leaves it
        // to the next.
        self.spare_taken = false;
        let evaluated = evaluated.map_err(|e| applied.script_error(DocError::Script(e)))?;
        // The engine holds the modules this build linked, unless a variant or a stand-in
        // overlaid them.
        self.modules_held = !overlaid;
        let data = applied.data_report(report(&sites, &store, &*copies));
        drop(copies);
        let holds = self.holds.holds(&evaluated);
        let (evaluated, variant_findings) = applied.finish(evaluated, selection, holds);
        yield_now().await;
        // Whether the evaluated tree is all the last build read that may be another now.
        let tree_alone = self.last.as_ref().is_some_and(|last| {
            preview.is_none()
                && last.variant_findings == variant_findings
                && last.data == data
                && last.fonts.is(fonts)
                && !folder_told
                && last.profiles == profiles
                && last.records == records
                && last.landed == landed
        });
        if let Some(last) = self.last.as_mut().filter(|_| tree_alone)
            && same_tree(&last.evaluated, &evaluated)
        {
            // The next evaluation tells what it put anew in this tree, not in the equal one held.
            let was = std::mem::replace(&mut last.evaluated, evaluated);
            replaced::hold_tree(&mut self.replaced, &was, &last.evaluated);
            self.unread = Changed::none();
            if let (Some(progress), Ok(built)) = (&self.progress, &last.built) {
                let units = built.sites.parts.table.order.len();
                progress.start_parts(units);
                progress.parts_taken(units);
            }
            return last.built.clone().map_err(Failure::into_error);
        }
        self.work.builds += 1;
        let findings = [variant_findings.as_slice(), data.diagnostics.as_slice()].concat();
        // The units and hashes of the build before, which a unit laid out from the same
        // inputs, or the very unit it held, takes the hash of.
        let before = held.as_ref().or(self.last.as_ref());
        let before = before.and_then(|last| last.built.as_ref().ok());
        // Told which modules changed, and that nothing but modules did, the build differs from
        // the last one in the children of the root the evaluation put anew alone.
        let renewed = self
            .last
            .as_ref()
            .filter(|last| tree_alone && last.built.is_ok() && hint.is_some())
            .and_then(|last| evaluated.renewed.since(&last.evaluated.renewed));
        let request = BuildRequest {
            evaluated: &evaluated,
            files,
            changed,
            fonts,
            faces: &mut self.faces,
            findings: &findings,
            unchanged: hint.as_ref(),
            preview: preview.map(|(wanted, _)| wanted),
            before,
            renewed,
            assets: self.assets.as_ref(),
            progress: self.progress.as_ref(),
        };
        let product = Arc::clone(&self.product);
        let made = product
            .build(request, self.part.as_mut(), &mut self.work.parts)
            .await;
        let mut built = match made {
            Ok(built) => Ok(built),
            Err(DocError::Model(findings)) => Err(Failure::Model(findings)),
            Err(DocError::Product(error)) if error.kept() => Err(Failure::Product(error)),
            // Any other failure is no answer the same inputs give again.
            Err(other) => return Err(other),
        };
        self.unread = Changed::none();
        if let Ok(built) = &mut built {
            built.data_files = data.files.clone();
            built.data_uses = data.uses.clone();
            built.modules = Arc::clone(&self.modules);
        }
        let out = built.clone().map_err(Failure::into_error);
        if preview.is_some() {
            return out;
        }
        let last = Last {
            evaluated,
            variant_findings,
            data,
            fonts: measured_with,
            profiles,
            records,
            landed,
            built,
        };
        self.keep_last(last, held);
        out
    }

    /// Lets the asset store of every build from now on release what `source` reads again,
    /// down to `budget` bytes held, once the build is made
    /// (`typecore_model::assets::Assets::release_to`).
    pub fn release_assets(&mut self, source: Arc<dyn AssetSource>, budget: usize) {
        if let Some(Last {
            built: Ok(built), ..
        }) = &mut self.last
        {
            self.product.release_assets(built, &source, budget);
        }
        self.assets = Some((source, budget));
    }

    /// Sets the least total source of the unit modules that have a stand-in for a preview to
    /// use them (default [`STUB_MIN_BYTES`]); zero uses them whenever there is one.
    pub fn set_stub_min_bytes(&mut self, bytes: usize) {
        self.stub_min_bytes = Some(bytes);
    }

    /// The stand-ins of the unit modules a preview of the units at `wanted` evaluates in their
    /// place: every module that has one but the modules of the units at `wanted`, found by
    /// evaluating the document with all of them. No stand-ins when the document cannot be
    /// evaluated so.
    async fn stub_modules(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
        wanted: &BTreeSet<usize>,
    ) -> BTreeMap<String, String> {
        let mut size = 0;
        let mut stubs = BTreeMap::new();
        for path in files.paths().filter(|p| is_module(p) && *p != entry) {
            let Ok(bytes) = files.read(path) else {
                continue;
            };
            let text = std::str::from_utf8(&bytes).ok();
            if let Some(stub) = text.and_then(|text| self.inputs.stand_in(text)) {
                size += bytes.len();
                stubs.insert(path.to_string(), stub);
                yield_now().await;
            }
        }
        if stubs.is_empty() || size < self.stub_min_bytes.unwrap_or(STUB_MIN_BYTES) {
            return BTreeMap::new();
        }
        match self.modules_of_units(files, entry, &stubs, wanted).await {
            Some(shown) => {
                for path in shown {
                    stubs.remove(&path);
                }
                stubs
            }
            None => BTreeMap::new(),
        }
    }

    /// Evaluates the document with `stubs` and names the modules that wrote the units at
    /// `units` among them; `None` when the document did not evaluate.
    async fn modules_of_units(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
        stubs: &BTreeMap<String, String>,
        units: &BTreeSet<usize>,
    ) -> Option<Vec<String>> {
        let stubbed = StandIns { base: files, stubs };
        let mut modules = self.transform(&stubbed, None).await.ok()?;
        {
            let transformed = &self.transformed;
            self.inputs.link(files, entry, &mut modules, &|path| {
                transformed.get(path).map(|t| &t.tags)
            });
        }
        let sites = self.transformed.sites().clone();
        let wanted = wanted(&sites);
        let store = self.data.store(files, &wanted);
        let reuse = self.transformed.stateless();
        self.evaluator
            .set_host(Some(Arc::new(DataHost(Arc::clone(&store)))));
        let evaluated = self
            .evaluator
            .evaluate_changed_stepping(
                modules,
                entry,
                reuse,
                &readers(&sites, &BTreeSet::new()),
                None,
            )
            .await
            .ok()?;
        let mut all = Vec::new();
        self.inputs.units(&evaluated.root, &mut all);
        let last = all.len().checked_sub(1)?;
        Some(
            units
                .iter()
                .filter_map(|unit| all.get((*unit).min(last))?.source.as_ref())
                .map(|source| source.file.clone())
                .filter(|file| stubs.contains_key(file))
                .collect(),
        )
    }

    /// Whether the engine kept, evaluating `entry`, nears the bound past which an edit starts a
    /// new one, and an owner that runs long jobs starts a spare for it
    /// ([`Memo::spare_request`]); never while a variant overlays the modules.
    pub fn wants_spare(&self, entry: &str) -> bool {
        !self.overlaid && self.evaluator.wants_spare(entry)
    }

    /// The request that starts a spare engine with every module of `files`, whose entry is
    /// `entry`, as the last build linked them: a long job its owner runs away from the edits
    /// and hands back ([`Memo::take_spare`]).
    ///
    /// # Errors
    ///
    /// [`DocError`] where a module does not transform: the last build failed on it.
    pub fn spare_request(
        &mut self,
        files: &dyn DocumentFiles,
        entry: &str,
    ) -> Result<SpareRequest, DocError> {
        let modules = block_on(self.linked(files, files, entry, Some(&BTreeSet::new())))?;
        Ok(self.evaluator.spare_request(modules, entry))
    }

    /// Takes `spare` in place of the engine kept: the next build evaluates on it, comparing
    /// every module with the ones it was started from.
    pub fn take_spare(&mut self, spare: Spare) {
        self.evaluator.take_spare(spare);
        self.spare_taken = true;
    }

    /// Every module of `copies`, the module copies of `files`, transformed and linked.
    async fn linked(
        &mut self,
        files: &dyn DocumentFiles,
        copies: &dyn DocumentFiles,
        entry: &str,
        hint: Option<&BTreeSet<String>>,
    ) -> Result<ModuleSources, DocError> {
        let mut modules = self.transform(copies, hint).await?;
        let transformed = &self.transformed;
        self.inputs.link(files, entry, &mut modules, &|path| {
            transformed.get(path).map(|t| &t.tags)
        });
        Ok(modules)
    }

    /// `changes`, the modules an edit changed transformed, linked as the build links every
    /// module: each present one through the product's link, with what the link adds.
    fn link_changes(
        &self,
        files: &dyn DocumentFiles,
        entry: &str,
        changes: ModuleChanges,
    ) -> ModuleChanges {
        let mut present = ModuleSources::new();
        let mut gone = Vec::new();
        for (path, source) in changes {
            match source {
                Some(source) => {
                    present.insert(path, source);
                }
                None => gone.push((path, None)),
            }
        }
        let transformed = &self.transformed;
        self.inputs.link(files, entry, &mut present, &|path| {
            transformed.get(path).map(|t| &t.tags)
        });
        gone.extend(present.into_iter().map(|(path, js)| (path, Some(js))));
        gone
    }

    async fn transform(
        &mut self,
        files: &dyn DocumentFiles,
        changed: Option<&BTreeSet<String>>,
    ) -> Result<ModuleSources, DocError> {
        self.transformed
            .transform_stepping(files, changed)
            .await
            .map_err(DocError::from)
    }

    /// The work done so far.
    pub fn work(&self) -> Work {
        let reuse = self.evaluator.reuse();
        // Every counter the transforms keep, named, so one added there is carried here.
        let EvalWork {
            transforms,
            modules_compared,
        } = self.transformed.work();
        let bakes = self.part.bakes();
        Work {
            transforms,
            modules_compared,
            faces_parsed: self.faces.parses(),
            full_evaluations: reuse.full,
            spares_taken: reuse.spares,
            modules_rerun: reuse.modules_rerun,
            relinked_evaluations: reuse.relinked,
            elements_read: reuse.elements_read,
            elements_made: reuse.elements_made,
            elements_walked: reuse.elements_walked,
            entries_scanned: reuse.entries_scanned,
            pictures_corrected: bakes.map_or(0, |b| b.computed()),
            pictures_previewed: bakes.map_or(0, |b| b.previewed()),
            ..self.work
        }
    }

    /// What the product's step keeps, read as its own type `T`: `None` for another type.
    pub fn part_memo<T: PartMemo>(&self) -> Option<&T> {
        self.part.as_any().downcast_ref::<T>()
    }

    /// The corrected pictures the builds computed and put off, where the product corrects
    /// pictures: an owner editing live sets them deferred and runs what they put off off its
    /// build's thread.
    pub fn bakes(&self) -> Option<&Bakes> {
        self.part.bakes()
    }

    /// The product the memo builds through.
    pub fn product(&self) -> &dyn Product {
        &*self.product
    }

    /// The transformed modules held.
    pub fn held(&self) -> usize {
        self.transformed.len()
    }

    /// The modules whose structure index the variant builds hold.
    pub fn held_variant_modules(&self) -> usize {
        self.variants.held()
    }

    /// The faces of the fonts under `fonts/` and of the embedded parts the last build parsed,
    /// for a reading of the build it returned to take rather than parse again.
    pub fn document_faces(&mut self) -> &mut DocumentFaces {
        &mut self.faces
    }

    /// A copy of [`Memo::document_faces`], for a reading that leaves what the next build takes
    /// as it is.
    pub fn copied_faces(&self) -> DocumentFaces {
        self.faces.clone()
    }

    /// The font files and embedded parts held parsed for the next build.
    pub fn held_faces(&self) -> usize {
        self.faces.held()
    }

    /// The last build, as the memo keeps it for the next; `None` when it failed.
    pub fn kept(&self) -> Option<&Built> {
        self.last.as_ref()?.built.as_ref().ok()
    }

    /// The tree the last build evaluated, kept beside what it built.
    pub fn evaluated(&self) -> Option<&Evaluated> {
        self.last.as_ref().map(|l| &l.evaluated)
    }
}
