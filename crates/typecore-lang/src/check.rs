//! The check of a document: every diagnostic one build of it gives, in one list, with the
//! answers a product computes beside it from the same reading ([`Analyser`], [`Checker`]).

use std::sync::Arc;

use crate::check_kept::{FileDigests, KeptBuilt, KeptFixes};
use crate::fixes;
use crate::{
    Answers, CheckOf, CheckReport, CheckSource, ProductAnswer, ProductChecks, ProductLang, Run,
    Wants,
};
use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::DocumentFaces;
use typecore_doc::Memo;
use typecore_doc::PartMemo;
use typecore_doc::PlacedDiagnostic;
use typecore_doc::Work;
use typecore_doc::terms::read_glossary;
use typecore_doc::variables_findings;
use typecore_doc::{Files, is_module};
use typecore_font::AppFonts;
use typecore_registry::steps::{Pace, block_on};
use typecore_registry::variants::{VariantSelection, is_variant_path};
use typecore_registry::{Diagnostic, Measured, Node};

/// One run over a document's files with the answers [`Wants`] asked for, all computed from
/// one reading of the built document's texts: the review and the answers each measure every
/// text, so reading them once is what keeps an analysis at the cost of one of them.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub run: Run,
    /// The layout report, when asked for and the document built.
    pub layout: Option<Box<dyn ProductAnswer>>,
    /// The document context, when asked for and the document built.
    pub context: Option<Box<dyn ProductAnswer>>,
}

/// What the analyses of one document keep between runs: the memoized build ([`Memo`]),
/// what the product's checks keep ([`ProductChecks`]), and the fixes of the last run's
/// diagnostics.
pub struct Analyser {
    product: &'static dyn ProductLang,
    memo: Memo,
    caches: Caches,
    /// The selection the last run built.
    selection: VariantSelection,
}

/// What a check takes from the runs before it: what an [`Analyser`] or a [`Checker`] keeps,
/// or a product's state made for the one check.
pub enum Reuse<'c> {
    Caches(&'c mut Caches),
    Once(&'c mut dyn CheckSource),
}

/// What the checks of one document keep between runs.
pub struct Caches {
    /// What the product's checks keep.
    product: Box<dyn ProductChecks + Send>,
    /// The fixes of the last run's diagnostics, by the bytes of the file each is at.
    fixes: KeptFixes,
    /// The build's own diagnostics as the last run shared them.
    built: KeptBuilt,
}

impl Caches {
    fn new(product: &dyn ProductLang) -> Self {
        Caches {
            product: product.checks(),
            fixes: KeptFixes::default(),
            built: KeptBuilt::default(),
        }
    }

    /// Drops the measures `changed` or a selection other than `last`, the last run's, can
    /// move, and takes `selection` as the last.
    fn prepare(
        &mut self,
        product: &dyn ProductLang,
        changed: &Changed,
        selection: &VariantSelection,
        last: &mut VariantSelection,
    ) {
        // The texts are measured in the fonts among the files beside the modules; the files
        // only the queries read do not reach the measures, a variant file reaches the texts
        // through the modules alone, and a document component's record reaches the build as
        // a module does.
        let others = match changed {
            Changed::All => true,
            Changed::Files(paths) => paths
                .iter()
                .any(|p| !is_module(p) && !product.read_beside_measures(p) && !is_variant_path(p)),
        };
        if others || selection != last {
            self.product.clear();
            *last = selection.clone();
        }
    }

    /// What the product's checks keep, as its own type `T`.
    pub fn product<T: ProductChecks>(&self) -> Option<&T> {
        self.product.as_any().downcast_ref()
    }

    /// What the product's checks keep, as its own type `T`, to change.
    pub fn product_mut<T: ProductChecks>(&mut self) -> Option<&mut T> {
        self.product.as_any_mut().downcast_mut()
    }

    /// The fixes kept of the last run's diagnostics.
    pub fn fixes(&self) -> &KeptFixes {
        &self.fixes
    }

    /// The build's own diagnostics as the last run shared them.
    pub fn built(&self) -> &KeptBuilt {
        &self.built
    }
}

/// What a check of one build found ([`Checker::check`]): the report, and the answers when
/// they were asked for and the document built.
#[derive(Debug, Clone)]
pub struct Checked {
    pub report: CheckReport,
    pub layout: Option<Box<dyn ProductAnswer>>,
    pub context: Option<Box<dyn ProductAnswer>>,
}

/// A build an owner made, as [`Checker::check`] reads it.
#[derive(Debug, Clone, Copy)]
pub enum Outcome<'a> {
    /// The files built to `built`, evaluated to `tree`.
    Built { tree: &'a Node, built: &'a Built },
    /// The files did not build for `error`; `tree` is the tree they evaluated to where the
    /// evaluation ran.
    Failed {
        tree: Option<&'a Node>,
        error: &'a DocError,
    },
}

/// The checks of a document an owner builds itself (the editor's session, whose memo is its
/// one build): what an [`Analyser`] keeps beside its memo, so each check reads again only the
/// parts an edit changed, the same report an analysis of the same files gives. What a check
/// keeps of a part is kept by the part's hash; the files that are not modules and changed
/// since the last check are told apart by a digest of each (`check_kept`).
///
/// Bound: what the product's checks keep, the fixes of the last check's diagnostics with the
/// files they are at, the faces under the document's fonts folder, and a digest of each file
/// that is not a module; every cache is dropped by a change it can move.
pub struct Checker {
    product: &'static dyn ProductLang,
    caches: Caches,
    faces: DocumentFaces,
    selection: VariantSelection,
    digests: FileDigests,
}

impl Checker {
    /// The checker of a document of `product`, holding nothing yet.
    pub fn new(product: &'static dyn ProductLang) -> Self {
        Checker {
            product,
            caches: Caches::new(product),
            faces: DocumentFaces::default(),
            selection: VariantSelection::default(),
            digests: FileDigests::default(),
        }
    }

    /// The check of the document the owner built from `files` in `selection` (an analysis's
    /// report), `outcome` the build or why the files did not build. Reads again the parts
    /// whose content changed since the last check, and the fixes of the files that changed;
    /// digests the files that are not modules to tell which of them changed.
    pub fn check(
        &mut self,
        files: &Files,
        selection: &VariantSelection,
        outcome: Outcome<'_>,
        fonts: Option<&Arc<AppFonts>>,
        wants: Wants,
    ) -> Checked {
        block_on(self.check_stepping(files, selection, outcome, fonts, wants, Pace::Whole))
    }

    /// [`check`](Self::check) run in steps, `pace` parts read between two yields: the same
    /// report, whatever the pace. An owner may stop at any yield and let the check go: the
    /// parts read until then are kept, so the next check, of this build or of a later one,
    /// reads only the rest.
    pub async fn check_stepping(
        &mut self,
        files: &Files,
        selection: &VariantSelection,
        outcome: Outcome<'_>,
        fonts: Option<&Arc<AppFonts>>,
        wants: Wants,
        pace: Pace,
    ) -> Checked {
        // What a change drops is dropped before the first yield, so a check let go leaves the
        // digests and the caches agreeing.
        let changed = self.digests.changed(files);
        let fonts_moved = match &changed {
            Changed::All => true,
            Changed::Files(paths) => paths.iter().any(|p| !is_module(p)),
        };
        if fonts_moved {
            self.faces = DocumentFaces::default();
        }
        self.caches
            .prepare(self.product, &changed, selection, &mut self.selection);
        match outcome {
            Outcome::Built { tree, built } => {
                let of = CheckOf {
                    files,
                    tree,
                    built,
                    fonts,
                    wants,
                    pace,
                };
                checked_built(
                    self.product,
                    of,
                    Reuse::Caches(&mut self.caches),
                    Some(&mut self.faces),
                )
                .await
            }
            Outcome::Failed { tree, error } => Checked {
                report: failed_report(self.product, files, tree, error),
                layout: None,
                context: None,
            },
        }
    }

    /// What the checker keeps between checks.
    pub fn caches(&self) -> &Caches {
        &self.caches
    }

    /// What the checker keeps between checks and the faces under the document's fonts folder as
    /// the last check read them, for a reading of the build it checked.
    pub fn parts_mut(&mut self) -> (&mut Caches, &mut DocumentFaces) {
        (&mut self.caches, &mut self.faces)
    }

    /// How many files were digested to tell which changed: the files that are not modules,
    /// at each check.
    pub fn files_digested(&self) -> u64 {
        self.digests.digested()
    }
}

impl Analyser {
    /// The analyser of a document of `product`, holding nothing yet.
    pub fn new(product: &'static dyn ProductLang) -> Self {
        Analyser {
            product,
            memo: product.memo(),
            caches: Caches::new(product),
            selection: VariantSelection::default(),
        }
    }

    /// An analysis of `files`, reusing what the last run computed; `changed` names the files
    /// changed since it ([`Memo::build`]).
    pub fn analyse(
        &mut self,
        changed: &Changed,
        files: &Files,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        wants: Wants,
    ) -> Analysis {
        self.analyse_variant(
            changed,
            files,
            entry,
            fonts,
            wants,
            &VariantSelection::default(),
        )
    }

    /// [`analyse`](Self::analyse) in a document variant selection; a selection other than the
    /// last run's measures the texts again, which a page setting moves.
    pub fn analyse_variant(
        &mut self,
        changed: &Changed,
        files: &Files,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        wants: Wants,
        selection: &VariantSelection,
    ) -> Analysis {
        self.prepare(changed, selection);
        let built = self
            .memo
            .build_variant(files, entry, fonts, changed, selection);
        let tree = self.kept_tree(&built);
        let outcome = match (tree, built) {
            (Some(tree), built) => Ok((tree, built)),
            (None, Err(e)) => Err(e),
            // The memo keeps the tree of every build it returns; read it again otherwise.
            (None, Ok(built)) => self
                .product
                .evaluate(files, entry, selection)
                .map(|e| (e.evaluated.root, Ok(built))),
        };
        finish(
            self.product,
            files,
            outcome,
            fonts,
            wants,
            Reuse::Caches(&mut self.caches),
            Some(self.memo.document_faces()),
        )
    }

    /// The tree the memo keeps of `built`, the last build: a build that failed after the
    /// evaluation leaves its tree in the memo, one that failed in the transform or the
    /// evaluation has none.
    pub fn kept_tree(&self, built: &Result<Built, DocError>) -> Option<Node> {
        match built {
            Ok(_) | Err(DocError::Model(_)) => self.memo.evaluated().map(|e| e.root.clone()),
            Err(e) if self.product.failed_after_evaluation(e) => {
                self.memo.evaluated().map(|e| e.root.clone())
            }
            Err(_) => None,
        }
    }

    /// Each of `diagnostics` with where it stands in `tree`, a tree the document evaluated
    /// to, in the order given.
    pub fn place(&self, tree: &Node, diagnostics: &[Arc<Diagnostic>]) -> Vec<PlacedDiagnostic> {
        self.memo.product().place(tree, diagnostics)
    }

    /// Drops the measures `changed` or a selection other than the last run's can move.
    pub fn prepare(&mut self, changed: &Changed, selection: &VariantSelection) {
        self.caches
            .prepare(self.product, changed, selection, &mut self.selection);
    }

    /// The memoized build and what the checks keep, to run a product's own query over both.
    pub fn parts_mut(&mut self) -> (&mut Memo, &mut Caches) {
        (&mut self.memo, &mut self.caches)
    }

    /// What the checks keep.
    pub fn caches(&self) -> &Caches {
        &self.caches
    }

    /// How many parts had their texts measured rather than taken from what the checks keep.
    pub fn parts_measured(&self) -> u64 {
        self.caches.product.measured()
    }

    /// The tree the last build evaluated to.
    pub fn tree(&self) -> Option<&Node> {
        self.memo.evaluated().map(|e| &e.root)
    }

    /// The faces of the document's fonts the memoized build parsed, for a drawing of the build
    /// it returned to take rather than parse again.
    pub fn document_faces(&mut self) -> &mut DocumentFaces {
        self.memo.document_faces()
    }

    /// The work the memoized build has done.
    pub fn work(&self) -> Work {
        self.memo.work()
    }

    /// What the product's step of the memoized build keeps, read as its own type `T`
    /// ([`Memo::part_memo`]).
    pub fn part_memo<T: PartMemo>(&self) -> Option<&T> {
        self.memo.part_memo()
    }
}

/// The analysis of a document that evaluated to a tree and built as the result beside it
/// says, or did not evaluate for the error given.
pub fn finish(
    product: &dyn ProductLang,
    files: &Files,
    outcome: Result<(Node, Result<Built, DocError>), DocError>,
    fonts: Option<&Arc<AppFonts>>,
    wants: Wants,
    caches: Reuse<'_>,
    folder: Option<&mut DocumentFaces>,
) -> Analysis {
    let (tree, e) = match outcome {
        Ok((tree, Ok(built))) => {
            return finish_built(product, files, tree, built, fonts, wants, caches, folder);
        }
        Ok((tree, Err(e))) => (Some(tree), e),
        Err(e) => (None, e),
    };
    let report = failed_report(product, files, tree.as_ref(), &e);
    Analysis {
        run: Run {
            tree,
            built: None,
            report,
        },
        layout: None,
        context: None,
    }
}

/// The check of a document that did not build for `e`, its evaluated tree `tree` where the
/// evaluation ran.
fn failed_report(
    product: &dyn ProductLang,
    files: &Files,
    tree: Option<&Node>,
    e: &DocError,
) -> CheckReport {
    let mut diagnostics: Vec<Arc<Diagnostic>> = e.diagnostics().into_iter().map(Arc::new).collect();
    fixes::attach(files, tree, &mut diagnostics);
    let failure = diagnostics.is_empty().then(|| e.to_string());
    diagnostics.extend(product.plan_unreadable(files).into_iter().map(Arc::new));
    diagnostics.extend(
        read_glossary(files, product.glossary_path())
            .err()
            .into_iter()
            .flatten()
            .map(Arc::new),
    );
    // A document that did not evaluate reports its variables module too, which an import of
    // a module the configuration names but the document lacks is the cause of; a build
    // reports it itself.
    if !(matches!(e, DocError::Model(_)) || product.failed_after_evaluation(e))
        && let Ok(config) = product.config(files)
    {
        diagnostics.extend(
            variables_findings(files, product.config_path(), config.variables.as_deref())
                .into_iter()
                .map(Arc::new),
        );
    }
    CheckReport::new(diagnostics, Measured::Estimate, failure)
}

#[allow(clippy::too_many_arguments)]
fn finish_built(
    product: &dyn ProductLang,
    files: &Files,
    tree: Node,
    built: Built,
    fonts: Option<&Arc<AppFonts>>,
    wants: Wants,
    caches: Reuse<'_>,
    folder: Option<&mut DocumentFaces>,
) -> Analysis {
    let of = CheckOf {
        files,
        tree: &tree,
        built: &built,
        fonts,
        wants,
        pace: Pace::Whole,
    };
    let Checked {
        report,
        layout,
        context,
    } = block_on(checked_built(product, of, caches, folder));
    Analysis {
        run: Run {
            tree: Some(tree),
            built: Some(built),
            report,
        },
        layout,
        context,
    }
}

/// The check of the built document `of`, with the answers it asks for, its texts read once;
/// yields where the product's steps do.
async fn checked_built(
    product: &dyn ProductLang,
    of: CheckOf<'_>,
    caches: Reuse<'_>,
    folder: Option<&mut DocumentFaces>,
) -> Checked {
    // The faces under the fonts folder the build parsed, where the build was memoized.
    let mut own = DocumentFaces::default();
    let folder = folder.unwrap_or(&mut own);
    let CheckOf {
        files, tree, built, ..
    } = of;
    let (source, kept, kept_built): (
        &mut dyn CheckSource,
        Option<&mut KeptFixes>,
        Option<&mut KeptBuilt>,
    ) = match caches {
        Reuse::Caches(Caches {
            product: checks,
            fixes,
            built,
        }) => (checks.as_mut(), Some(fixes), Some(built)),
        Reuse::Once(source) => (source, None, None),
    };
    let mut check = source.begin(of, folder).await;
    let measured = check.measured();
    // The review codes are computed over the built document, after the build's own.
    let mut diagnostics: Vec<Arc<Diagnostic>> = match kept_built {
        Some(kept) => kept.shared(&built.diagnostics),
        None => built.diagnostics.iter().cloned().map(Arc::new).collect(),
    };
    diagnostics.extend(check.review());
    // A glossary that does not read holds nothing; the document's spellings are still
    // compared.
    let glossary = match read_glossary(files, product.glossary_path()) {
        Ok(glossary) => glossary,
        Err(invalid) => {
            diagnostics.extend(invalid.into_iter().map(Arc::new));
            None
        }
    };
    diagnostics.extend(check.terms(glossary.as_ref()).await);
    let glossary_pending = check.terms_pending();
    if let Some(glossary) = &glossary {
        let variants = product.config(files).ok().and_then(|c| c.variants);
        diagnostics.extend(
            product
                .translations(files, glossary, variants.as_ref())
                .into_iter()
                .map(Arc::new),
        );
    }
    match kept {
        Some(fixes) => fixes.attach(files, Some(tree), &mut diagnostics),
        None => fixes::attach(files, Some(tree), &mut diagnostics),
    }
    diagnostics.extend(check.plan());
    let Answers { layout, context } = check.answers();
    Checked {
        report: CheckReport {
            glossary_pending,
            ..CheckReport::new(diagnostics, measured, None)
        },
        layout,
        context,
    }
}
