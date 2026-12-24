//! The value chip query read through the session (`docs/design/agent-authoring.md`, 「원문 편집
//! 질의」): the session holds one [`SourceIndex`] and brings it to the tree it evaluated in the
//! same step that installs that tree, so a query reads the tree the session shows and never an
//! index left behind by it. What the index holds of the modules' imports follows the sources
//! alone, so [`Session::importers`] answers while no tree stands too.
//!
//! Bound: what [`SourceIndex`] holds (one entry per module and import, per call site resolved,
//! per binding asked about, and per child and grandchild of the root), dropped by an update
//! that names no files (a whole build: open, reload, a variant chosen) and with the session.

use std::collections::BTreeSet;

use typecore_doc::{DocError, Sources};
use typecore_lang::{ListSource, SourceIndex, SourceIndexHeld, SourceIndexWork, ValueSource};
use typecore_registry::{Node, Shared};
#[cfg(doc)]
use typecore_script::Renewed;

use super::Session;
use crate::ValueSourceError;

/// What a query reads: the value index, the files held and the tree they evaluate to.
struct Indexed<'a> {
    index: &'a mut SourceIndex,
    files: &'a Sources,
    tree: &'a Node,
}

impl Session {
    /// Where the value at `path` (the prop's name, then object keys and list indexes, or
    /// `children` and a text child's index) of the element at element path `element` was
    /// written, and the chip that says what editing it there changes:
    /// `typecore_lang::value_source` of [`Session::evaluated`], read through the index the
    /// session keeps per edit, so one query after one edit costs the value's work and not the
    /// document's.
    ///
    /// # Errors
    ///
    /// [`ValueSourceError::Unevaluated`] when no tree stands for the files held,
    /// [`ValueSourceError::Variant`] while the session builds in a document variant other than
    /// the default (its tree carries the variant's values, which the chip would name as
    /// written in the modules), and [`ValueSourceError::Query`] for what the query itself
    /// refuses (no element at the path).
    pub fn value_source(
        &mut self,
        element: &str,
        path: &[String],
    ) -> Result<ValueSource, ValueSourceError> {
        let Indexed { index, files, tree } = self.indexed()?;
        index
            .value_source(files, tree, element, path)
            .map_err(ValueSourceError::Query)
    }

    /// The list the innermost `map` callback at site `site` of the element at element path
    /// `element` ran over (site 0 is the element, `n` the `n`th component call around it,
    /// innermost first), and the chip that says what editing the list changes:
    /// `SourceIndex::list_source` of the tree and the index [`Session::value_source`] reads.
    /// None for a list no array of the document writes.
    ///
    /// # Errors
    ///
    /// Those of [`Session::value_source`], and [`ValueSourceError::Query`] where no `map`
    /// callback runs around the site.
    pub fn list_source(
        &mut self,
        element: &str,
        site: usize,
    ) -> Result<Option<ListSource>, ValueSourceError> {
        let Indexed { index, files, tree } = self.indexed()?;
        index
            .list_source(files, tree, element, site)
            .map_err(ValueSourceError::Query)
    }

    /// The node of the evaluated tree at element path `element`, found through the session's
    /// value index as [`Session::value_source`] finds it: the piece of the tree the path stands
    /// in, then the walk inside that piece, so one lookup after one edit costs the element's
    /// piece and not the document. None where no tree stands for the files held, in a document
    /// variant other than the default, and for a path that names no node.
    pub fn evaluated_node(&mut self, element: &str) -> Option<Shared> {
        let Indexed { index, files, tree } = self.indexed().ok()?;
        index.locate(files, tree, element).map(|(node, _)| node)
    }

    /// The value index with the tree it answers for.
    fn indexed(&mut self) -> Result<Indexed<'_>, ValueSourceError> {
        if !self.variant.is_default() {
            return Err(ValueSourceError::Variant);
        }
        let tree = match &self.problem {
            None | Some(DocError::Model(_)) => self.memo.evaluated(),
            Some(_) => None,
        }
        .ok_or(ValueSourceError::Unevaluated)?;
        Ok(Indexed {
            index: &mut self.source_index,
            files: &self.files,
            tree: &tree.root,
        })
    }

    /// The document modules whose sources import the module at `path`
    /// (`typecore_lang::SourceIndex::importers`): read from the sources the session holds, so
    /// it answers for every build, whether or not the engine that evaluated it is kept. The
    /// first question reads the imports of every module; an edit reads those of the modules it
    /// wrote.
    pub fn importers(&mut self, path: &str) -> BTreeSet<String> {
        self.source_index.importers(&self.files, path)
    }

    /// The document modules the source of the module at `path` imports, read as
    /// [`Session::importers`] reads them.
    pub fn imports(&mut self, path: &str) -> BTreeSet<String> {
        self.source_index.imports(&self.files, path)
    }

    /// What the session's value index did so far ([`Session::value_source`]).
    #[must_use]
    pub fn source_index_work(&self) -> SourceIndexWork {
        self.source_index.work()
    }

    /// What the session's value index holds.
    #[must_use]
    pub fn source_index_held(&self) -> SourceIndexHeld {
        self.source_index.held()
    }

    /// Brings the index to the tree the session now shows, after a build that wrote the files
    /// `changed` (`None` for a build of every file). While no tree stands for the files held
    /// (a build that failed before it evaluated), the files are gathered and all of the index
    /// but the modules' imports waits for the next tree, which a query cannot reach until then.
    /// The index reads again only what the evaluation put anew in the tree it was brought to
    /// before ([`Renewed::since`]).
    pub(crate) fn update_source_index(&mut self, changed: Option<&BTreeSet<String>>) {
        match (&mut self.index_changed, changed) {
            (Some(gathered), Some(changed)) => gathered.extend(changed.iter().cloned()),
            (gathered, _) => *gathered = None,
        }
        let tree = match &self.problem {
            None | Some(DocError::Model(_)) => self.memo.evaluated(),
            Some(_) => None,
        };
        if let Some(tree) = tree {
            let held = self.index_tree.as_ref();
            let renewed = held.and_then(|held| tree.renewed.since(held));
            let changed = self.index_changed.as_ref();
            self.source_index
                .update(&self.files, &tree.root, changed, renewed);
            self.index_changed = Some(BTreeSet::new());
            self.index_tree = Some(tree.renewed.clone());
        } else {
            self.source_index.update_modules(&self.files, changed);
        }
    }
}
