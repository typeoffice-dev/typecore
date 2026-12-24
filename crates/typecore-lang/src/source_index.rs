//! What the value chip query reads, held by its caller and brought up to date per edit, so one
//! query costs the selected value's work, not the document's (`docs/design/agent-authoring.md`,
//! 「원문 편집 질의」), and which module imports which ([`SourceIndex::imports`],
//! [`SourceIndex::importers`]).
//!
//! Five parts, each filled on the first query that needs it:
//!
//! - **Modules**: the path each import of each module writes, read from the module's text, and
//!   the modules that write each path. Which module a path is depends on the modules the
//!   document holds, so it is resolved when asked: a module added or removed is one module read.
//! - **Bindings**: the uses of an exported binding, by the module it is declared in and its
//!   name, counted per module that reads it. A changed module has its own count made again
//!   from its text and the binding's module alone; a binding no longer exported is dropped.
//!   A binding no other module can read is counted in its module at each query.
//! - **Calls**: the function each call names, kept until a file its resolution read changes,
//!   resolved over facts each parsed once from one module ([`CallFacts`]) and kept until that
//!   module changes: a fill or an update parses each module it reads once.
//! - **Pieces**: the tree cut at the children and grandchildren of its root, each piece held
//!   by its node ([`Shared`]) and its place under the root, with its element path and the runs
//!   of function components its nodes were built through. An element is found by the piece
//!   its path starts with; the runs of a function are counted over the pieces. An update told
//!   which children of the root were put anew brings the pieces of those children to the tree,
//!   and the pieces built through a call that changed: each piece whose node is the node it held
//!   and none of whose calls changed is kept, and the others are made. An update told nothing,
//!   for a tree read whole, compares every piece the same way; while neither the runs nor the
//!   copies are filled and the root keeps its number of children it leaves the pieces unchecked
//!   instead, and a lookup checks the one piece it reaches: kept when the root holds its node at
//!   its place, made again with the other pieces of that place otherwise. A lookup that reaches
//!   no piece, or one whose place another element took, brings every piece to the tree.
//! - **Copies**: the nodes each JSX element made in one run of the function components around
//!   it (the same source and the same calls, the items of a `map`), counted per piece and
//!   over the pieces, for the nodes built in a `map` callback only.
//!
//! One edit of one page followed by a query on it compares or makes the pieces of that page:
//! work that does not grow with the document, whether or not a chip was asked for before. An
//! update that brings every piece to the tree compares one pointer per piece.
//!
//! Bound: one entry per module and two per import, one per call site resolved, the call
//! facts of each module a resolution read, one per
//! binding asked about, one per child and grandchild of the root with its runs and the calls
//! it was built through (an unchecked piece holds the node it was made from until a lookup or an
//! update replaces it), and one per element written in a `map` callback and run of the calls
//! around it; dropped with the index, and an update with no change set drops everything.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use typecore_author::edit::{
    Occurrence, OccurrenceKind, exported_at, imported_specifiers, references_among,
};
use typecore_author::{
    CallFacts, ProductLibrary, import_path, import_paths_of, resolve_import, resolve_import_path,
};

use crate::ProductLang;
use typecore_doc::ModuleText;
use typecore_registry::{Child, Node, Shared, Source};

/// A call site: file, line and column.
type CallKey = (String, u32, u32);
/// A function component: its module and the line it is declared at.
type Target = (String, u32);
/// One run of a function component: the chain of calls from a call of it outward, with the
/// `map` items around them.
type Run = (Vec<CallKey>, Vec<Vec<usize>>);
/// The nodes one JSX element made in one run of the calls around it: its source and its
/// calls, innermost first.
type CopyKey = (CallKey, Vec<CallKey>);

/// The work an index did so far: what it read to fill or update its parts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SourceIndexWork {
    /// Module texts parsed for their imports or for a binding's uses.
    pub modules_read: u64,
    /// Calls resolved to the function they name.
    pub calls_resolved: u64,
    /// Pieces of the tree made, by a fill or an update.
    pub pieces_made: u64,
    /// Nodes walked: inside pieces made, inside the piece an element was found in, those of
    /// the pieces held compared with the tree, and by a walk over the whole tree where no piece
    /// held the element.
    pub nodes_walked: u64,
}

/// What an index holds ([`SourceIndex::held`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SourceIndexHeld {
    pub modules: usize,
    pub calls: usize,
    /// The entries of the calls by the files their resolutions read.
    pub call_files: usize,
    /// The modules whose call facts are held.
    pub call_modules: usize,
    pub bindings: usize,
    pub pieces: usize,
    /// The calls the pieces were built through, by piece; none until the runs are filled.
    pub piece_calls: usize,
    /// The elements written in a `map` callback counted, by the run of the calls around them.
    pub copies: usize,
}

/// The parts the value chip query reads, kept between edits ([`SourceIndex::update`]).
#[derive(Debug)]
pub struct SourceIndex {
    /// What the product gives the queries: its library resolves the calls.
    pub(crate) product: &'static dyn ProductLang,
    modules: Option<Modules>,
    /// The uses of each exported binding asked about, by its module and name.
    bindings: BTreeMap<(String, String), Binding>,
    calls: Calls,
    pieces: Option<Pieces>,
    work: SourceIndexWork,
}

#[derive(Debug, Default)]
struct Modules {
    /// The paths the imports of each module of the document write.
    written: BTreeMap<String, BTreeSet<String>>,
    /// The modules that write each path.
    written_by: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Debug, Default)]
struct Binding {
    /// The reads in each module that reads the binding, its own module included.
    reads: BTreeMap<String, Reads>,
    /// The reads of every module together.
    total: Reads,
}

impl Binding {
    fn new(reads: BTreeMap<String, Reads>) -> Self {
        Binding {
            total: Reads::sum(reads.values()),
            reads,
        }
    }

    /// Puts `read` in the module `path`, none taking its entry out.
    fn set(&mut self, path: String, read: Reads) {
        let before = match read.all {
            0 => self.reads.remove(&path),
            _ => self.reads.insert(path, read),
        }
        .unwrap_or_default();
        self.total = Reads {
            all: self.total.all + read.all - before.all,
            lengths: self.total.lengths + read.lengths - before.lengths,
        };
    }
}

/// How many places read a binding.
#[derive(Debug, Clone, Copy, Default)]
struct Reads {
    all: usize,
    /// Of them, those that read how many items an array holds and nothing else of it
    /// (`items.length`).
    lengths: usize,
}

impl Reads {
    fn sum<'a>(reads: impl Iterator<Item = &'a Reads>) -> Reads {
        reads.fold(Reads::default(), |sum, r| Reads {
            all: sum.all + r.all,
            lengths: sum.lengths + r.lengths,
        })
    }

    /// The reads among `found`, by the module they stand in.
    fn by_module(files: &dyn ModuleText, found: &[Occurrence]) -> BTreeMap<String, Reads> {
        let mut by_module: BTreeMap<String, Vec<&Occurrence>> = BTreeMap::new();
        for o in found.iter().filter(|o| o.kind == OccurrenceKind::Reference) {
            by_module.entry(o.file.clone()).or_default().push(o);
        }
        by_module
            .into_iter()
            .map(|(file, read)| {
                let text = files.text(&file).unwrap_or_default();
                let lengths = read.iter().filter(|o| reads_length(&text, &o.range));
                let reads = Reads {
                    all: read.len(),
                    lengths: lengths.count(),
                };
                (file, reads)
            })
            .collect()
    }
}

/// Whether the name written at `range` of `text` is read for the number of its items alone:
/// `items.length`.
fn reads_length(text: &str, range: &Range<usize>) -> bool {
    let named = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    text.get(range.end..)
        .map(str::trim_start)
        .and_then(|after| after.strip_prefix("?.").or_else(|| after.strip_prefix('.')))
        .and_then(|member| member.trim_start().strip_prefix("length"))
        .is_some_and(|rest| !rest.starts_with(named))
}

#[derive(Debug)]
struct Calls {
    /// Each call resolved, with the files the resolution read.
    resolved: BTreeMap<CallKey, (Option<Target>, BTreeSet<String>)>,
    /// The calls whose resolution read each file.
    by_file: BTreeMap<String, BTreeSet<CallKey>>,
    /// The modules parsed by call facts dropped so far.
    parsed: u64,
    /// The facts the calls are resolved over, by module.
    facts: CallFacts,
}

impl Calls {
    /// No call resolved yet, the calls resolved over `library`.
    fn new(library: &'static dyn ProductLibrary) -> Self {
        Calls {
            resolved: BTreeMap::new(),
            by_file: BTreeMap::new(),
            parsed: 0,
            facts: CallFacts::new(library),
        }
    }
}

#[derive(Debug, Default)]
struct Pieces {
    /// Each piece by the address of its node, which the piece holds, and whether it is a
    /// child of the root.
    by_node: BTreeMap<(usize, bool), Piece>,
    /// The piece at each element path.
    by_path: BTreeMap<String, (usize, bool)>,
    /// Whether the runs are filled: those of every piece and of the root, and their count.
    runs: Option<Runs>,
    /// Whether the copies are filled: the nodes of every piece by element and calls.
    copies: Option<BTreeMap<CopyKey, usize>>,
    /// Whether an update left the pieces unchecked: a lookup checks the piece it reaches.
    unchecked: bool,
    /// Whether one node stands at two places (an element put twice under one key): one piece
    /// holds it, so what a place put anew says of that piece is not all there is to know.
    repeated: bool,
    /// The number of the root's children the pieces were brought to.
    root_children: usize,
    /// The pieces made from each child of the root, by its index among the root's children.
    by_place: BTreeMap<usize, Vec<(usize, bool)>>,
    /// The pieces whose nodes were built through each call, while the runs are filled.
    by_call: BTreeMap<CallKey, BTreeSet<(usize, bool)>>,
}

#[derive(Debug, Default)]
struct Runs {
    root: BTreeMap<Target, BTreeSet<Run>>,
    /// Each run with the number of pieces that hold it.
    total: BTreeMap<Target, BTreeMap<Run, usize>>,
}

#[derive(Debug)]
struct Piece {
    node: Shared,
    /// The child of the root a grandchild piece stands under.
    parent: Option<Shared>,
    /// A child of the root is its own node alone: its children are pieces of their own.
    shallow: bool,
    /// The index among the root's children of the child it is or stands under, and for a
    /// grandchild its index among that child's children.
    place: Place,
    path: String,
    runs: Option<PieceRuns>,
    copies: Option<BTreeMap<CopyKey, usize>>,
}

#[derive(Debug, Default)]
struct PieceRuns {
    runs: BTreeMap<Target, BTreeSet<Run>>,
    calls: BTreeSet<CallKey>,
}

fn key(c: &Source) -> CallKey {
    (c.file.clone(), c.line, c.column)
}

impl SourceIndex {
    /// An index that holds nothing yet, of the product's documents.
    pub fn new(product: &'static dyn ProductLang) -> Self {
        SourceIndex {
            product,
            modules: None,
            bindings: BTreeMap::new(),
            calls: Calls::new(product.author().library),
            pieces: None,
            work: SourceIndexWork::default(),
        }
    }
    /// The work the index did so far.
    pub fn work(&self) -> SourceIndexWork {
        self.work
    }

    /// The modules parsed so far to resolve calls: each once until its text changes.
    pub fn call_modules_parsed(&self) -> u64 {
        self.calls.parsed + self.calls.facts.parsed()
    }

    /// What the index holds: modules with their imports, calls resolved, bindings answered,
    /// and pieces of the tree.
    pub fn held(&self) -> SourceIndexHeld {
        SourceIndexHeld {
            modules: self.modules.as_ref().map_or(0, |m| m.written.len()),
            calls: self.calls.resolved.len(),
            call_files: self.calls.by_file.values().map(BTreeSet::len).sum(),
            call_modules: self.calls.facts.len(),
            bindings: self.bindings.len(),
            pieces: self.pieces.as_ref().map_or(0, |p| p.by_node.len()),
            piece_calls: self
                .pieces
                .as_ref()
                .map_or(0, |p| p.by_call.values().map(BTreeSet::len).sum()),
            copies: self
                .pieces
                .as_ref()
                .and_then(|p| p.copies.as_ref())
                .map_or(0, BTreeMap::len),
        }
    }

    /// Brings the index to `tree`, the tree the document evaluates to now, over `files`, after an
    /// edit that wrote the files `changed` (modules added and removed among them). `None`
    /// drops every part, for the next query to fill again.
    ///
    /// `renewed` are the places among the root's children put anew in the tree of the update
    /// before, every other child being the node that tree holds; `None` for a tree read whole.
    pub fn update(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
        changed: Option<&BTreeSet<String>>,
        renewed: Option<&[usize]>,
    ) {
        let Some(changed) = changed else {
            let parsed = self.call_modules_parsed();
            *self = SourceIndex {
                work: self.work,
                ..SourceIndex::new(self.product)
            };
            self.calls.parsed = parsed;
            return;
        };
        // A module's call facts hold until its text changes.
        for file in changed {
            self.calls.facts.forget(file);
        }
        // Calls whose resolution read a changed file.
        let mut stale = BTreeSet::new();
        for file in changed {
            for call in self.calls.by_file.remove(file).unwrap_or_default() {
                // The call goes from every file its resolution read.
                if let Some((_, read)) = self.calls.resolved.remove(&call) {
                    for other in read.iter().filter(|r| *r != file) {
                        if let Some(set) = self.calls.by_file.get_mut(other) {
                            set.remove(&call);
                            if set.is_empty() {
                                self.calls.by_file.remove(other);
                            }
                        }
                    }
                }
                stale.insert(call);
            }
        }
        self.update_modules(files, Some(changed));
        self.recount(files, changed);
        let Some(pieces) = self.pieces.as_mut() else {
            return;
        };
        let same_children = pieces.root_children == tree.children.len();
        match renewed.filter(|_| same_children && !pieces.unchecked && !pieces.repeated) {
            Some(places) => self.bring(files, tree, places, &stale),
            // Nothing counts over every piece: each is checked when a lookup reaches it.
            None if same_children && pieces.counts_nothing() => pieces.unchecked = true,
            None => self.sync(files, tree, &stale),
        }
    }

    /// Brings what the index holds of the modules' imports to `files`, as [`update`](Self::update)
    /// does, without a tree: for an edit that wrote the files `changed` and left the document
    /// with none. The other parts wait for the update of the next tree, which is given the
    /// files changed until then.
    pub fn update_modules(&mut self, files: &dyn ModuleText, changed: Option<&BTreeSet<String>>) {
        let Some(changed) = changed else {
            self.modules = None;
            self.bindings.clear();
            return;
        };
        let Some(modules) = &mut self.modules else {
            return;
        };
        let mut added_or_removed = false;
        for path in changed.iter().filter(|p| is_module(p)) {
            let text = files.text(path);
            added_or_removed |= modules.written.contains_key(path) != text.is_some();
            modules.read(path, text.as_deref(), &mut self.work);
        }
        if added_or_removed {
            // A module added or removed can change what any import resolves to.
            self.bindings.clear();
        }
    }

    /// The modules of the document whose sources import the module at `path`: by an import, a
    /// type import, a re-export or an `import()` of a string. Read from the sources, so it
    /// answers for any `files` the index was brought to, whatever became of the engine that
    /// evaluated them; an import the product adds as it links the document stands in no source
    /// and is not among them.
    pub fn importers(&mut self, files: &dyn ModuleText, path: &str) -> BTreeSet<String> {
        self.modules(files).importers(path)
    }

    /// The modules of the document the source of the module at `path` imports, by the imports
    /// [`importers`](Self::importers) reads.
    pub fn imports(&mut self, files: &dyn ModuleText, path: &str) -> BTreeSet<String> {
        self.modules(files).imports(path)
    }

    /// How many places read the binding whose name is written at byte `start` of `file`. The
    /// binding is found from `file` and the modules it imports from; the uses of an exported
    /// binding are counted once over the modules that import its module and kept.
    pub fn binding_uses(&mut self, files: &dyn ModuleText, file: &str, start: usize) -> usize {
        self.binding_reads(files, file, start).all
    }

    /// [`binding_uses`](Self::binding_uses) of a binding that holds an array, for its items: a
    /// place that reads how many there are and nothing else (`items.length`) is no use.
    pub fn array_uses(&mut self, files: &dyn ModuleText, file: &str, start: usize) -> usize {
        let reads = self.binding_reads(files, file, start);
        reads.all - reads.lengths
    }

    fn binding_reads(&mut self, files: &dyn ModuleText, file: &str, start: usize) -> Reads {
        // The module and the modules it imports from, read from its own text.
        let exists = |p: &str| is_module(p) && files.text(p).is_some();
        let mut probe: BTreeSet<String> = BTreeSet::from([file.to_string()]);
        if let Some(text) = files.text(file) {
            self.work.modules_read += 1;
            probe.extend(
                imported_specifiers(file, &text)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|s| resolve_import(file, s, exists)),
            );
        }
        let Some(found) = self.occurrences(files, &probe, file, start) else {
            return Reads::default();
        };
        let declared = found
            .iter()
            .find(|o| o.kind == OccurrenceKind::Declaration)
            .map(|o| (o.file.clone(), o.range.clone()));
        let all = |found: &[Occurrence]| Reads::sum(Reads::by_module(files, found).values());
        let Some((home, at)) = declared else {
            return all(&found);
        };
        // A binding its module does not export under its own name is read in that module
        // alone, which the probe read.
        let name = files.text(&home).and_then(|text| {
            let name = text.get(at.clone())?.to_string();
            (exported_at(&home, &text, &name).ok() == Some(at.start)).then_some(name)
        });
        let Some(name) = name else {
            return all(&found);
        };
        if self.modules(files).importing(&home).next().is_none() {
            return all(&found);
        }
        let k = (home.clone(), name);
        if let Some(b) = self.bindings.get(&k) {
            return b.total;
        }
        let mut among = probe;
        among.extend(self.modules(files).importers(&home));
        among.insert(home);
        let found = self
            .occurrences(files, &among, file, start)
            .unwrap_or_default();
        let binding = Binding::new(Reads::by_module(files, &found));
        let total = binding.total;
        self.bindings.insert(k, binding);
        total
    }

    /// The occurrences of the binding at `start` of `file`, read in the modules `among`.
    fn occurrences(
        &mut self,
        files: &dyn ModuleText,
        among: &BTreeSet<String>,
        file: &str,
        start: usize,
    ) -> Option<Vec<Occurrence>> {
        let texts: Vec<(String, String)> = among
            .iter()
            .filter_map(|p| Some((p.clone(), files.text(p)?.into_owned())))
            .collect();
        self.work.modules_read += texts.len() as u64;
        let pairs: Vec<(&str, &str)> = texts
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        let exists = |p: &str| is_module(p) && files.text(p).is_some();
        references_among(&pairs, &exists, file, start).ok()
    }

    /// Counts again, in each binding kept, the uses in the modules `changed` that read it or
    /// now import its module, and in its own module when that changed; a binding no longer
    /// exported is dropped.
    fn recount(&mut self, files: &dyn ModuleText, changed: &BTreeSet<String>) {
        let keys: Vec<(String, String)> = self.bindings.keys().cloned().collect();
        for k in keys {
            let (home, name) = &k;
            let modules = self.modules.as_ref();
            let importing: Vec<&BTreeSet<String>> = modules
                .into_iter()
                .flat_map(|m| m.importing(home))
                .collect();
            let binding = self.bindings.get(&k);
            let touched: Vec<String> = changed
                .iter()
                .filter(|m| {
                    *m == home
                        || importing.iter().any(|by| by.contains(*m))
                        || binding.is_some_and(|b| b.reads.contains_key(*m))
                })
                .cloned()
                .collect();
            if touched.is_empty() {
                continue;
            }
            let at = files
                .text(home)
                .and_then(|text| exported_at(home, &text, name).ok());
            let Some(at) = at else {
                self.bindings.remove(&k);
                continue;
            };
            for m in touched {
                let among = BTreeSet::from([home.clone(), m.clone()]);
                let read = if files.text(&m).is_some() {
                    self.occurrences(files, &among, home, at)
                        .and_then(|found| Reads::by_module(files, &found).remove(&m))
                        .unwrap_or_default()
                } else {
                    Reads::default()
                };
                if let Some(b) = self.bindings.get_mut(&k) {
                    b.set(m, read);
                }
            }
        }
    }

    /// The modules part, filled from every module on first need.
    fn modules(&mut self, files: &dyn ModuleText) -> &Modules {
        if self.modules.is_none() {
            let mut modules = Modules::default();
            for (path, text) in files.modules() {
                modules.read(path, Some(text), &mut self.work);
            }
            self.modules = Some(modules);
        }
        self.modules.get_or_insert_with(Modules::default)
    }

    /// The function the call `c` names, resolved once until a file it read changes.
    fn function_of(&mut self, files: &dyn ModuleText, c: &Source) -> Option<Target> {
        let k = key(c);
        if let Some((target, _)) = self.calls.resolved.get(&k) {
            return target.clone();
        }
        let resolved = self.calls.facts.resolve(c, |p: &str| files.text(p));
        let (target, read) = (resolved.function, resolved.read);
        self.work.calls_resolved += 1;
        for file in &read {
            self.calls
                .by_file
                .entry(file.clone())
                .or_default()
                .insert(k.clone());
        }
        self.calls.resolved.insert(k, (target.clone(), read));
        target
    }

    /// How many runs of the function component the call `call` calls the tree holds: each
    /// distinct chain of calls from a call of it outward, with the `map` items around them.
    pub fn function_uses(&mut self, files: &dyn ModuleText, tree: &Node, call: &Source) -> usize {
        let Some(target) = self.function_of(files, call) else {
            return 0;
        };
        self.fill_pieces(files, tree);
        self.fill_runs(files, tree);
        let Some(runs) = self.pieces.as_ref().and_then(|p| p.runs.as_ref()) else {
            return 0;
        };
        let in_pieces = runs.total.get(&target);
        let in_root_alone = runs
            .root
            .get(&target)
            .into_iter()
            .flatten()
            .filter(|run| !in_pieces.is_some_and(|r| r.contains_key(*run)));
        in_root_alone.count() + in_pieces.map_or(0, BTreeMap::len)
    }

    /// How many nodes of the tree the JSX element `node` was built from made in the run of the
    /// calls `node` was built through: the items of the `map` callbacks it is written in, 1
    /// for a node built in none.
    pub fn copies(&mut self, files: &dyn ModuleText, tree: &Node, node: &Node) -> usize {
        let Some(key) = copy_key(node) else {
            return 1;
        };
        self.copy_counts(files, tree)
            .and_then(|c| c.get(&key))
            .copied()
            .unwrap_or(1)
    }

    /// How many nodes of the tree the JSX element `node` was built from made in every run of
    /// the call `node.call_stack[inner]`'s function: the nodes with its source and its
    /// `inner` innermost calls, whatever calls stand around those, summed. 1 for a node built
    /// in no `map` callback.
    pub fn copies_in_runs(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
        node: &Node,
        inner: usize,
    ) -> usize {
        let Some((source, calls)) = copy_key(node) else {
            return 1;
        };
        let Some(inside) = calls.get(..inner) else {
            return 1;
        };
        let Some(counts) = self.copy_counts(files, tree) else {
            return 1;
        };
        // The keys are ordered by source first, so one source's entries stand together.
        let from = (source.clone(), Vec::new());
        let drawn: usize = counts
            .range(from..)
            .take_while(|((s, _), _)| *s == source)
            .filter(|((_, c), _)| c.get(..inner) == Some(inside))
            .map(|(_, n)| *n)
            .sum();
        drawn.max(1)
    }

    /// The nodes every element written in a `map` callback made, by element and calls, counted
    /// over the pieces on first need.
    fn copy_counts(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
    ) -> Option<&BTreeMap<CopyKey, usize>> {
        self.fill_pieces(files, tree);
        if self.pieces.as_ref()?.copies.is_none() && self.pieces.as_ref()?.unchecked {
            self.sync(files, tree, &BTreeSet::new());
        }
        let pieces = self.pieces.as_mut()?;
        if pieces.copies.is_none() {
            let mut total = BTreeMap::new();
            for piece in pieces.by_node.values_mut() {
                let made = copies_of(&piece.node, piece.shallow, &mut self.work);
                add_copies(&mut total, &made);
                piece.copies = Some(made);
            }
            pieces.copies = Some(total);
        }
        pieces.copies.as_ref()
    }

    /// The node at element path `element` and how many calls the page that holds it was
    /// built through (the nearest element of the product's page component above it or itself,
    /// none on no page).
    pub fn locate(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
        element: &str,
    ) -> Option<(Shared, usize)> {
        if tree.path.to_string() == element {
            let calls = page_calls_of(&[tree], self.product.page_component());
            return Some((Shared::from(tree.clone()), calls));
        }
        self.fill_pieces(files, tree);
        let mut found = self.piece_at(element);
        let holds = match found {
            Some(at) => self.checked(files, tree, at),
            None => self.none_unchecked(files, tree),
        };
        if !holds {
            found = self.piece_at(element);
        }
        let found = found.and_then(|at| self.pieces.as_ref()?.by_node.get(&at));
        if let Some(piece) = found {
            let (node, parent) = (piece.node.clone(), piece.parent.clone());
            let mut chain: Vec<&Node> = vec![tree];
            if let Some(parent) = &parent {
                chain.push(parent);
            }
            let mut walked = 0;
            let page = self.product.page_component();
            let hit = find_in(&node, element, page, &mut chain, &mut walked);
            self.work.nodes_walked += walked;
            if let Some((hit, calls)) = hit {
                return Some((hit, calls));
            }
        }
        // No piece holds the element: a walk over the whole tree.
        let mut walked = 0;
        let mut chain = Vec::new();
        let page = self.product.page_component();
        let hit = find_node(tree, element, page, &mut chain, &mut walked);
        self.work.nodes_walked += walked;
        hit
    }

    /// The pieces part, its paths filled from the tree on first need.
    fn fill_pieces(&mut self, files: &dyn ModuleText, tree: &Node) {
        if self.pieces.is_none() {
            self.pieces = Some(Pieces::default());
            self.sync(files, tree, &BTreeSet::new());
        }
    }

    /// The runs of every piece and of the root, filled on first need.
    fn fill_runs(&mut self, files: &dyn ModuleText, tree: &Node) {
        let Some(pieces) = self.pieces.as_mut() else {
            return;
        };
        if pieces.runs.is_some() {
            return;
        }
        if pieces.unchecked {
            self.sync(files, tree, &BTreeSet::new());
        }
        let Some(pieces) = self.pieces.as_mut() else {
            return;
        };
        let nodes: Vec<((usize, bool), Shared, bool)> = pieces
            .by_node
            .iter()
            .map(|(at, p)| (*at, p.node.clone(), p.shallow))
            .collect();
        let mut runs = Runs::default();
        for (at, node, shallow) in nodes {
            let made = self.runs_of(files, &node, shallow);
            add_runs(&mut runs.total, &made.runs);
            if let Some(pieces) = self.pieces.as_mut() {
                pieces.built_through(at, &made.calls);
                if let Some(piece) = pieces.by_node.get_mut(&at) {
                    piece.runs = Some(made);
                }
            }
        }
        runs.root = self.runs_of(files, tree, true).runs;
        if let Some(pieces) = self.pieces.as_mut() {
            pieces.runs = Some(runs);
        }
    }

    /// Brings the pieces to `tree`: a piece whose node is the node it holds and none of whose
    /// calls are `stale` is kept, the others are made.
    fn sync(&mut self, files: &dyn ModuleText, tree: &Node, stale: &BTreeSet<CallKey>) {
        let Some(mut pieces) = self.pieces.take() else {
            return;
        };
        let mut seen = BTreeSet::new();
        pieces.by_place.clear();
        pieces.repeated = false;
        for (node, parent, place) in place_nodes(tree, None) {
            let shallow = parent.is_none();
            let at = (node.as_ptr() as usize, shallow);
            if !seen.insert(at) {
                pieces.repeated = true;
                continue;
            }
            self.keep_or_make(&mut pieces, files, node, parent, place, stale);
        }
        let gone: Vec<(usize, bool)> = pieces
            .by_node
            .keys()
            .filter(|at| !seen.contains(at))
            .copied()
            .collect();
        for at in gone {
            if let Some(old) = pieces.by_node.remove(&at) {
                pieces.drop_piece(&old);
            }
        }
        self.count_root(&mut pieces, files, tree);
        pieces.unchecked = false;
        pieces.root_children = tree.children.len();
        self.pieces = Some(pieces);
    }

    /// Brings the pieces to `tree`, the tree they stand for with the root's children at
    /// `places` put anew: the pieces of those children and of the children built through a call
    /// that is `stale` are kept or made as [`SourceIndex::sync`] does, and no other is read.
    fn bring(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
        places: &[usize],
        stale: &BTreeSet<CallKey>,
    ) {
        let Some(mut pieces) = self.pieces.take() else {
            return;
        };
        let mut brought: BTreeSet<usize> = places.iter().copied().collect();
        let built = stale.iter().filter_map(|call| pieces.by_call.get(call));
        brought.extend(
            built
                .flatten()
                .filter_map(|at| pieces.by_node.get(at))
                .map(|piece| piece.place.0),
        );
        if self.bring_places(&mut pieces, files, tree, &brought, stale) {
            self.count_root(&mut pieces, files, tree);
            self.pieces = Some(pieces);
        } else {
            self.pieces = Some(pieces);
            self.sync(files, tree, stale);
        }
    }

    /// Brings the pieces of the root's children at `places` to `tree`, a child that moved among
    /// those places keeping its pieces. False, with nothing brought, where one node stands at
    /// two places of the tree: every piece is compared then.
    fn bring_places(
        &mut self,
        pieces: &mut Pieces,
        files: &dyn ModuleText,
        tree: &Node,
        places: &BTreeSet<usize>,
        stale: &BTreeSet<CallKey>,
    ) -> bool {
        let nodes: Vec<_> = places
            .iter()
            .flat_map(|index| place_nodes(tree, Some(*index)))
            .collect();
        let mut stand = BTreeSet::new();
        let once = nodes.iter().all(|(node, parent, _)| {
            let at = (node.as_ptr() as usize, parent.is_none());
            let elsewhere = |piece: &Piece| !places.contains(&piece.place.0);
            stand.insert(at) && !pieces.by_node.get(&at).is_some_and(elsewhere)
        });
        if !once {
            return false;
        }
        let held: Vec<(usize, bool)> = places
            .iter()
            .filter_map(|index| pieces.by_place.remove(index))
            .flatten()
            .collect();
        for (node, parent, place) in nodes {
            self.keep_or_make(pieces, files, node, parent, place, stale);
        }
        for at in held.into_iter().filter(|at| !stand.contains(at)) {
            if let Some(old) = pieces.by_node.remove(&at) {
                pieces.drop_piece(&old);
            }
        }
        true
    }

    /// Keeps the piece that holds `node`, standing under `parent` at `place`, when none of its
    /// calls is `stale`, and makes it otherwise.
    fn keep_or_make(
        &mut self,
        pieces: &mut Pieces,
        files: &dyn ModuleText,
        node: Shared,
        parent: Option<Shared>,
        place: Place,
        stale: &BTreeSet<CallKey>,
    ) {
        let at = (node.as_ptr() as usize, parent.is_none());
        let held = pieces.by_node.get_mut(&at);
        let kept = held.filter(|p| p.runs.as_ref().is_none_or(|r| r.calls.is_disjoint(stale)));
        let Some(piece) = kept else {
            self.make_piece(pieces, files, node, parent, place);
            return;
        };
        self.work.nodes_walked += 1;
        // A piece stands where it stands now, a grandchild under the child of the root it
        // stands under now.
        piece.parent = parent;
        piece.place = place;
        pieces.by_place.entry(place.0).or_default().push(at);
    }

    /// Counts the runs of the root itself again, once the runs are filled.
    fn count_root(&mut self, pieces: &mut Pieces, files: &dyn ModuleText, tree: &Node) {
        if pieces.runs.is_some() {
            let root = self.runs_of(files, tree, true).runs;
            if let Some(runs) = pieces.runs.as_mut() {
                runs.root = root;
            }
        }
    }

    /// Makes the piece of `node`, standing under `parent` at `place` (a child of the root when
    /// `parent` is none), in place of any piece it held before.
    fn make_piece(
        &mut self,
        pieces: &mut Pieces,
        files: &dyn ModuleText,
        node: Shared,
        parent: Option<Shared>,
        place: Place,
    ) {
        let shallow = parent.is_none();
        let at = (node.as_ptr() as usize, shallow);
        if let Some(old) = pieces.by_node.remove(&at) {
            pieces.drop_piece(&old);
        }
        let path = node.path.to_string();
        self.work.pieces_made += 1;
        self.work.nodes_walked += 1;
        let runs = pieces
            .runs
            .is_some()
            .then(|| self.runs_of(files, &node, shallow));
        if let (Some(r), Some(total)) = (&runs, pieces.runs.as_mut()) {
            add_runs(&mut total.total, &r.runs);
            pieces.built_through(at, &r.calls);
        }
        let copies = pieces
            .copies
            .is_some()
            .then(|| copies_of(&node, shallow, &mut self.work));
        if let (Some(c), Some(total)) = (&copies, pieces.copies.as_mut()) {
            add_copies(total, c);
        }
        pieces.by_path.insert(path.clone(), at);
        pieces.by_place.entry(place.0).or_default().push(at);
        pieces.by_node.insert(
            at,
            Piece {
                node,
                parent,
                shallow,
                place,
                path,
                runs,
                copies,
            },
        );
    }

    /// The piece the longest prefix of `element`, cut at a step boundary, stands at.
    fn piece_at(&self, element: &str) -> Option<(usize, bool)> {
        let pieces = self.pieces.as_ref()?;
        let cuts = element
            .match_indices('/')
            .map(|(i, _)| i)
            .chain(std::iter::once(element.len()));
        let cuts: Vec<usize> = cuts.collect();
        cuts.iter()
            .rev()
            .find_map(|cut| pieces.by_path.get(&element[..*cut]).copied())
    }

    /// Whether the piece `at`, left unchecked by an update, still holds the node `tree` holds at
    /// its place. A piece that does not is made again with the other pieces of its place, or,
    /// where the child of the root at its place is another element, every piece is brought to
    /// the tree; either way the caller looks the piece up again.
    fn checked(&mut self, files: &dyn ModuleText, tree: &Node, at: (usize, bool)) -> bool {
        let Some(pieces) = self.pieces.as_ref() else {
            return true;
        };
        let Some(piece) = pieces.by_node.get(&at).filter(|_| pieces.unchecked) else {
            return true;
        };
        self.work.nodes_walked += 1;
        let (index, under) = piece.place;
        let child = match tree.children.get(index) {
            Some(Child::Node(child)) => Some(child.clone()),
            _ => None,
        };
        let holds =
            |held: &Shared, now: Option<&Shared>| now.is_some_and(|n| Shared::ptr_eq(held, n));
        let same = match (&piece.parent, under) {
            (None, _) => holds(&piece.node, child.as_ref()),
            (Some(parent), Some(under)) => {
                let grandchild = child.as_ref().and_then(|c| match c.children.get(under) {
                    Some(Child::Node(g)) => Some(g.clone()),
                    _ => None,
                });
                holds(parent, child.as_ref()) && holds(&piece.node, grandchild.as_ref())
            }
            (Some(_), None) => false,
        };
        if same {
            return true;
        }
        let root_path = match &piece.parent {
            Some(parent) => parent.path.to_string(),
            None => piece.path.clone(),
        };
        let Some(mut pieces) = self.pieces.take() else {
            return false;
        };
        // The element at this place was made again: its pieces are, and no other. Where another
        // element stands there, every piece is brought to the tree.
        let made_again = child.is_some_and(|c| c.path.to_string() == root_path);
        let place = BTreeSet::from([index]);
        let none = BTreeSet::new();
        let brought = made_again && self.bring_places(&mut pieces, files, tree, &place, &none);
        self.pieces = Some(pieces);
        if !brought {
            self.sync(files, tree, &none);
        }
        false
    }

    /// Whether no piece was left unchecked, for an element that stands under none: its child of
    /// the root can have taken its path since the pieces were last brought to the tree. They
    /// are brought to it otherwise, and the caller looks the piece up again.
    fn none_unchecked(&mut self, files: &dyn ModuleText, tree: &Node) -> bool {
        let checked = self.pieces.as_ref().is_none_or(|p| !p.unchecked);
        if !checked {
            self.sync(files, tree, &BTreeSet::new());
        }
        checked
    }

    /// The runs the nodes of a piece were built through: `node` alone when `shallow`, else
    /// every node under it too.
    fn runs_of(&mut self, files: &dyn ModuleText, node: &Node, shallow: bool) -> PieceRuns {
        let mut out = PieceRuns::default();
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            self.work.nodes_walked += 1;
            for (i, c) in n.call_stack.iter().enumerate() {
                out.calls.insert(key(c));
                if let Some(target) = self.function_of(files, c) {
                    let calls = n.call_stack[i..].iter().map(key).collect();
                    let items = n.map_items.iter().skip(i + 1).cloned().collect();
                    out.runs.entry(target).or_default().insert((calls, items));
                }
            }
            if !shallow {
                for c in &n.children {
                    if let Child::Node(child) = c {
                        stack.push(child);
                    }
                }
            }
        }
        out
    }
}

/// A place under the root: the index of a child among the root's children, and a
/// grandchild's among that child's.
type Place = (usize, Option<usize>);

/// The children and grandchildren of `tree`'s root, each with the child it stands under (none
/// for a child) and its place: the index of the child among the root's children, and the
/// grandchild's among the child's. With `only`, those of the child at that index alone.
fn place_nodes(tree: &Node, only: Option<usize>) -> Vec<(Shared, Option<Shared>, Place)> {
    let mut out = Vec::new();
    for (index, child) in tree.children.iter().enumerate() {
        let Child::Node(c) = child else { continue };
        if only.is_some_and(|only| only != index) {
            continue;
        }
        out.push((c.clone(), None, (index, None)));
        for (under, grandchild) in c.children.iter().enumerate() {
            if let Child::Node(g) = grandchild {
                out.push((g.clone(), Some(c.clone()), (index, Some(under))));
            }
        }
    }
    out
}

impl Pieces {
    /// Whether nothing is counted over the pieces: neither their runs nor their copies.
    fn counts_nothing(&self) -> bool {
        self.runs.is_none() && self.copies.is_none()
    }

    /// Notes that the nodes of the piece `at` were built through `calls`.
    fn built_through(&mut self, at: (usize, bool), calls: &BTreeSet<CallKey>) {
        for call in calls {
            self.by_call.entry(call.clone()).or_default().insert(at);
        }
    }

    /// Takes a piece's path, calls, runs and copies out of the totals.
    fn drop_piece(&mut self, piece: &Piece) {
        if let (Some(copies), Some(total)) = (&piece.copies, self.copies.as_mut()) {
            for (key, n) in copies {
                if let Some(t) = total.get_mut(key) {
                    *t -= n;
                    if *t == 0 {
                        total.remove(key);
                    }
                }
            }
        }
        let at = (piece.node.as_ptr() as usize, piece.shallow);
        if self.by_path.get(&piece.path) == Some(&at) {
            self.by_path.remove(&piece.path);
        }
        for call in piece.runs.iter().flat_map(|r| &r.calls) {
            if let Some(built) = self.by_call.get_mut(call) {
                built.remove(&at);
                if built.is_empty() {
                    self.by_call.remove(call);
                }
            }
        }
        if let (Some(runs), Some(total)) = (&piece.runs, self.runs.as_mut()) {
            for (target, set) in &runs.runs {
                if let Some(counts) = total.total.get_mut(target) {
                    for run in set {
                        if let Some(n) = counts.get_mut(run) {
                            *n -= 1;
                            if *n == 0 {
                                counts.remove(run);
                            }
                        }
                    }
                    if counts.is_empty() {
                        total.total.remove(target);
                    }
                }
            }
        }
    }
}

impl Modules {
    /// Reads the imports of the module at `path` from its `text`, in place of what was read of
    /// it before; a module the document no longer holds has none.
    fn read(&mut self, path: &str, text: Option<&str>, work: &mut SourceIndexWork) {
        for old in self.written.remove(path).unwrap_or_default() {
            if let Some(by) = self.written_by.get_mut(&old) {
                by.remove(path);
                if by.is_empty() {
                    self.written_by.remove(&old);
                }
            }
        }
        let Some(text) = text else {
            return;
        };
        work.modules_read += 1;
        let written: BTreeSet<String> = imported_specifiers(path, text)
            .unwrap_or_default()
            .iter()
            .filter_map(|specifier| import_path(path, specifier))
            .collect();
        for import in &written {
            self.written_by
                .entry(import.clone())
                .or_default()
                .insert(path.to_string());
        }
        self.written.insert(path.to_string(), written);
    }

    /// The modules the imports of the module at `path` resolve to.
    fn imports(&self, path: &str) -> BTreeSet<String> {
        self.written
            .get(path)
            .into_iter()
            .flatten()
            .filter_map(|written| resolve_import_path(written, |p| self.written.contains_key(p)))
            .collect()
    }

    /// The modules that import the module at `path`, a set for each way they write it (`./a`,
    /// `./a.ts`); none of the sets is empty.
    fn importing<'a>(&'a self, path: &'a str) -> impl Iterator<Item = &'a BTreeSet<String>> {
        import_paths_of(path)
            .filter(move |written| {
                resolve_import_path(written, |p| self.written.contains_key(p)).as_deref()
                    == Some(path)
            })
            .filter_map(|written| self.written_by.get(written))
    }

    /// The modules an import of which resolves to the module at `path`.
    fn importers(&self, path: &str) -> BTreeSet<String> {
        self.importing(path).flatten().cloned().collect()
    }
}

fn add_runs(
    total: &mut BTreeMap<Target, BTreeMap<Run, usize>>,
    runs: &BTreeMap<Target, BTreeSet<Run>>,
) {
    for (target, set) in runs {
        let counts = total.entry(target.clone()).or_default();
        for run in set {
            *counts.entry(run.clone()).or_insert(0) += 1;
        }
    }
}

/// The element and calls `node` was built from, for a node built in a `map` callback.
fn copy_key(node: &Node) -> Option<CopyKey> {
    if node.map_items.iter().all(Vec::is_empty) {
        return None;
    }
    let source = node.source.as_ref()?;
    Some((key(source), node.call_stack.iter().map(key).collect()))
}

/// The nodes of a piece built in a `map` callback, by element and calls: `node` alone when
/// `shallow`, else every node under it too.
fn copies_of(node: &Node, shallow: bool, work: &mut SourceIndexWork) -> BTreeMap<CopyKey, usize> {
    let mut out = BTreeMap::new();
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        work.nodes_walked += 1;
        if let Some(k) = copy_key(n) {
            *out.entry(k).or_insert(0) += 1;
        }
        if !shallow {
            for c in &n.children {
                if let Child::Node(child) = c {
                    stack.push(child);
                }
            }
        }
    }
    out
}

fn add_copies(total: &mut BTreeMap<CopyKey, usize>, copies: &BTreeMap<CopyKey, usize>) {
    for (k, n) in copies {
        *total.entry(k.clone()).or_insert(0) += n;
    }
}

fn is_module(path: &str) -> bool {
    typecore_doc::is_module(path)
}

/// The calls the nearest element of the component `page` in `chain` (outermost first) was
/// built through.
fn page_calls_of(chain: &[&Node], page: &str) -> usize {
    chain
        .iter()
        .rev()
        .find(|n| n.component == page)
        .map_or(0, |n| n.call_stack.len())
}

/// The node at `element` under `node` (itself included), with the calls of the nearest
/// element of the component `page` in `chain` and the nodes on the way.
fn find_in<'a>(
    node: &'a Shared,
    element: &str,
    page: &str,
    chain: &mut Vec<&'a Node>,
    walked: &mut u64,
) -> Option<(Shared, usize)> {
    *walked += 1;
    let path = node.path.to_string();
    if !element.starts_with(path.as_str()) {
        return None;
    }
    chain.push(node);
    if path == element {
        let calls = page_calls_of(chain, page);
        chain.pop();
        return Some((node.clone(), calls));
    }
    let found = node.children.iter().find_map(|c| match c {
        Child::Node(n) => find_in(n, element, page, chain, walked),
        Child::Text(_) => None,
    });
    chain.pop();
    found
}

/// The node at `element` anywhere in `tree`, walking every node.
fn find_node<'t>(
    tree: &'t Node,
    element: &str,
    page: &str,
    chain: &mut Vec<&'t Node>,
    walked: &mut u64,
) -> Option<(Shared, usize)> {
    *walked += 1;
    chain.push(tree);
    if tree.path.to_string() == element {
        let calls = page_calls_of(chain, page);
        chain.pop();
        return Some((Shared::from(tree.clone()), calls));
    }
    let found = tree.children.iter().find_map(|c| match c {
        Child::Node(n) => find_node(n, element, page, chain, walked),
        Child::Text(_) => None,
    });
    chain.pop();
    found
}
