//! The record of what an evaluation loaded of a document's modules, which an
//! [`Evaluator`](crate::Evaluator) reads to tell which modules an edit reaches.
//!
//! The engine keeps a loaded module by its specifier for as long as the context lives. A module
//! of the document is loaded under its document path the first time; when its source changes, or a
//! module it imports is loaded again, it is loaded again under `path#generation`, so the
//! modules it does not reach keep their instance and the ones it reaches run anew.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use typecore_author::{child_value_imports, element_type_imports, module_imports};

use crate::loader::{is_relative, resolve_in};
use crate::order::ToRun;
use crate::{ModuleChanges, ModuleSources, ProductModules};

/// How the importers of a module use what they import from it: the specifiers used only as
/// element types, and those used only as such or as children written directly in an element.
#[derive(Default)]
struct Uses {
    types: BTreeSet<String>,
    values: BTreeSet<String>,
}

/// The modules an evaluation reads: every one of the document's, or what changed of those the
/// graph holds.
pub(crate) enum Given {
    All(ModuleSources),
    Changes(ModuleChanges),
}

impl Given {
    /// The modules given to an engine that holds none.
    pub(crate) fn alone(self) -> ModuleSources {
        match self {
            Given::All(files) => files,
            Given::Changes(changes) => changes
                .into_iter()
                .filter_map(|(path, source)| Some((path, source?)))
                .collect(),
        }
    }
}

/// The loaded modules whose source changed, which can be run again without the modules importing
/// them, and for each the specifiers of its instances whose exports an importer places as
/// children.
pub(crate) struct Relinkable {
    pub(crate) changed: Vec<String>,
    pub(crate) held: Vec<Vec<String>>,
}

/// Where an import a loaded module made leads: the document's module at `path`, and the specifier
/// it was loaded under when the importer ran, which names the instance the importer holds.
struct Edge {
    path: String,
    specifier: String,
}

/// The document's modules and what the context has loaded of them.
pub(crate) struct Graph {
    /// The product whose modules are compiled in.
    product: &'static dyn ProductModules,
    /// The document's transformed modules by path, as the current evaluation sees them.
    files: ModuleSources,
    /// Whether `files` holds other paths than when every edge was last known to lead where an
    /// import leads now.
    moved: bool,
    /// The specifier each document path loads under now.
    current: BTreeMap<String, String>,
    /// The document path of every current specifier.
    path_of: HashMap<String, String>,
    /// The source each document path was loaded from, for the paths loaded under their current
    /// specifier.
    loaded: ModuleSources,
    /// The source bytes `loaded` holds.
    live: usize,
    /// What each import a loaded document module made resolved to, by importer and specifier
    /// written.
    edges: BTreeMap<(String, String), Edge>,
    /// The imports of `edges` by the path they resolved to.
    importers: HashMap<String, BTreeSet<(String, String)>>,
    /// The paths whose last importer let them go since the last evaluation ended.
    unimported: BTreeSet<String>,
    /// The generation the next reloaded specifiers take.
    generation: u64,
    /// The source bytes of the module instances the context holds and no specifier reaches.
    superseded: usize,
    /// The imports each loaded module uses only as element types, with the source they were
    /// read from.
    element_types: HashMap<String, (Arc<str>, Arc<Uses>)>,
}

impl Graph {
    pub(crate) fn new(product: &'static dyn ProductModules, files: ModuleSources) -> Self {
        Graph {
            product,
            files,
            moved: false,
            current: BTreeMap::new(),
            path_of: HashMap::new(),
            loaded: ModuleSources::new(),
            live: 0,
            edges: BTreeMap::new(),
            importers: HashMap::new(),
            unimported: BTreeSet::new(),
            generation: 0,
            superseded: 0,
            element_types: HashMap::new(),
        }
    }

    pub(crate) fn product(&self) -> &'static dyn ProductModules {
        self.product
    }

    /// The path of the document's module `entry` names: the path itself, or one named by a
    /// relative path from the document's folder.
    pub(crate) fn entry(&self, entry: &str) -> Option<String> {
        if self.files.contains_key(entry) {
            return Some(entry.to_string());
        }
        resolve_in(&self.files, "", entry)
    }

    /// The document path a current specifier names.
    pub(crate) fn path_of(&self, specifier: &str) -> Option<String> {
        self.path_of.get(specifier).cloned()
    }

    /// The specifier `path` loads under, handing out the path itself the first time.
    pub(crate) fn specifier(&mut self, path: &str) -> String {
        let specifier = self
            .current
            .entry(path.to_string())
            .or_insert_with(|| path.to_string())
            .clone();
        self.path_of
            .entry(specifier.clone())
            .or_insert_with(|| path.to_string());
        specifier
    }

    /// The specifier the import of `name` the module at `base` makes leads to, noted as an
    /// import of it.
    pub(crate) fn import(&mut self, base: String, name: &str) -> Option<String> {
        let path = resolve_in(&self.files, &base, name)?;
        let specifier = self.specifier(&path);
        let edge = Edge {
            path,
            specifier: specifier.clone(),
        };
        self.add_edge(base, name.to_string(), edge);
        Some(specifier)
    }

    /// The source of the document's module `specifier` names, noted as loaded from it.
    pub(crate) fn load(&mut self, specifier: &str) -> Option<Arc<str>> {
        let path = self.path_of.get(specifier)?.clone();
        let source = self.files.get(&path)?.clone();
        self.live += source.len();
        if let Some(was) = self.loaded.insert(path, source.clone()) {
            self.live -= was.len();
        }
        Some(source)
    }

    /// The source bytes of the modules loaded under their current specifier.
    pub(crate) fn live(&self) -> usize {
        self.live
    }

    /// The source bytes of the module instances held that no specifier reaches.
    pub(crate) fn superseded(&self) -> usize {
        self.superseded
    }

    /// The entries of the maps the graph keeps: specifiers, loaded sources and imports.
    pub(crate) fn entries(&self) -> usize {
        self.current.len() + self.path_of.len() + self.loaded.len() + self.edges.len()
    }

    /// Takes `given` as the document's modules, giving no module a new specifier, told the
    /// modules that changed (`hint`).
    pub(crate) fn take(&mut self, given: Given, hint: Option<&BTreeSet<String>>) {
        // An import resolves by the paths the document holds alone.
        let same_paths = match given {
            Given::All(files) => {
                let same_paths = match hint {
                    Some(hint) => hint
                        .iter()
                        .all(|p| self.files.contains_key(p) && files.contains_key(p)),
                    None => self.files.len() == files.len() && self.files.keys().eq(files.keys()),
                };
                self.files = files;
                same_paths
            }
            Given::Changes(changes) => {
                let mut same_paths = true;
                for (path, source) in changes {
                    let stood = match source {
                        Some(source) => self.files.insert(path, source).is_some(),
                        None => {
                            same_paths = false;
                            self.files.remove(&path).is_some()
                        }
                    };
                    same_paths &= stood;
                }
                same_paths
            }
        };
        self.moved |= !same_paths;
    }

    /// The document's modules, taken out.
    pub(crate) fn take_files(&mut self) -> ModuleSources {
        std::mem::take(&mut self.files)
    }

    /// Gives every loaded module whose evaluation the modules the graph holds now (`files`)
    /// can change a new specifier: a module whose source changed or left the document, a module
    /// one of whose imports now resolves elsewhere, a module `again` names, and every module
    /// importing one of those, transitively. Every other loaded module keeps its specifier, so
    /// the next evaluation takes its instance as it is. Answers how many modules were given a
    /// new specifier.
    pub(crate) fn update(&mut self, again: &BTreeSet<String>) -> usize {
        let mut changed: BTreeSet<String> = self
            .loaded
            .iter()
            .filter(|(path, source)| {
                self.files.get(*path) != Some(*source) || again.contains(*path)
            })
            .map(|(path, _)| path.clone())
            .collect();
        if std::mem::take(&mut self.moved) {
            changed.extend(self.led_elsewhere());
        }
        let changed: Vec<String> = changed.into_iter().collect();
        self.rerun(&changed)
    }

    /// The modules one of whose imports resolves elsewhere now than when they ran.
    fn led_elsewhere(&self) -> impl Iterator<Item = String> + '_ {
        self.edges
            .iter()
            .filter(|((base, name), edge)| {
                resolve_in(&self.files, base, name).as_ref() != Some(&edge.path)
            })
            .map(|((base, _), _)| base.clone())
    }
}

impl Graph {
    /// Records that the import `name` the module at `base` made leads to `edge`.
    fn add_edge(&mut self, base: String, name: String, edge: Edge) {
        self.importers
            .entry(edge.path.clone())
            .or_default()
            .insert((base.clone(), name.clone()));
        let path = edge.path.clone();
        if let Some(old) = self.edges.insert((base.clone(), name.clone()), edge)
            && old.path != path
        {
            self.remove_importer(&old.path, &(base, name));
        }
    }

    fn remove_importer(&mut self, path: &str, import: &(String, String)) {
        if let Some(set) = self.importers.get_mut(path) {
            set.remove(import);
            if set.is_empty() {
                self.importers.remove(path);
                self.unimported.insert(path.to_string());
            }
        }
    }

    /// Forgets every import the module at `base` made.
    fn remove_edges_of(&mut self, base: &str) {
        let keys: Vec<(String, String)> = self
            .edges
            .range((base.to_string(), String::new())..)
            .take_while(|((b, _), _)| b == base)
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            if let Some(edge) = self.edges.remove(&key) {
                self.remove_importer(&edge.path, &key);
            }
        }
    }

    /// The loaded modules whose source changed (`hint` told those that did), where each of them can
    /// be run again without the modules importing it: none is the entry, every import now
    /// resolves where it did, and every module importing one of them that does not run again
    /// itself uses what it imports only as element types
    /// ([`typecore_author::element_type_imports`]) or as children written directly in an
    /// element ([`typecore_author::child_value_imports`]). `None` where any of that fails.
    pub(crate) fn relinkable(
        &mut self,
        entry: &str,
        hint: Option<&BTreeSet<String>>,
    ) -> Option<Relinkable> {
        // Told which modules changed, the graph compares those alone.
        let changed: Vec<String> = match hint {
            Some(hint) => hint
                .iter()
                .filter(|path| {
                    self.loaded.contains_key(*path)
                        && self.files.get(*path) != self.loaded.get(*path)
                })
                .cloned()
                .collect(),
            None => self
                .loaded
                .iter()
                .filter(|(path, source)| self.files.get(*path) != Some(*source))
                .map(|(path, _)| path.clone())
                .collect(),
        };
        // A module left out of the document is the full evaluation's to report.
        if changed.is_empty()
            || changed
                .iter()
                .any(|p| p == entry || !self.files.contains_key(p))
        {
            return None;
        }
        if self.moved {
            if self.led_elsewhere().next().is_some() {
                return None;
            }
            self.moved = false;
        }
        let changing: HashSet<&str> = changed.iter().map(String::as_str).collect();
        let mut held = Vec::with_capacity(changed.len());
        for path in &changed {
            let imports: Vec<(String, String)> = self
                .importers
                .get(path)
                .into_iter()
                .flatten()
                .cloned()
                .collect();
            let mut placed = BTreeSet::new();
            for (base, name) in imports {
                // It runs again too, and takes what the module exports now.
                if changing.contains(base.as_str()) {
                    continue;
                }
                let uses = self.uses(&base);
                if uses.types.contains(&name) {
                    continue;
                }
                if !uses.values.contains(&name) {
                    return None;
                }
                placed.extend(
                    self.edges
                        .get(&(base, name))
                        .map(|edge| edge.specifier.clone()),
                );
            }
            held.push(placed.into_iter().collect());
        }
        Some(Relinkable { changed, held })
    }

    /// The imports of the loaded module at `path` used only in elements ([`Uses`]), kept by its
    /// source.
    fn uses(&mut self, path: &str) -> Arc<Uses> {
        let Some(source) = self.loaded.get(path) else {
            return Arc::default();
        };
        if let Some((was, found)) = self.element_types.get(path)
            && was == source
        {
            return Arc::clone(found);
        }
        let found = Arc::new(Uses {
            types: element_type_imports(path, source),
            values: child_value_imports(path, source),
        });
        self.element_types
            .insert(path.to_string(), (source.clone(), Arc::clone(&found)));
        found
    }

    /// The modules to run one by one so that `starts` and all they import have run, those loaded
    /// left out: to be read for what they import ([`Graph::read_imports`]) before they are ordered.
    pub(crate) fn to_run(&self, starts: &[String]) -> ToRun {
        ToRun::new(
            starts
                .iter()
                .filter(|path| !self.loaded.contains_key(*path))
                .cloned()
                .collect(),
        )
    }

    /// Reads what up to `count` more of the modules of `to_run` import; whether any is left to
    /// read. A module importing one that is not in the document comes alone: the engine reads every
    /// module before it runs one, so it says what is missing first.
    pub(crate) fn read_imports(&self, to_run: &mut ToRun, count: usize) -> bool {
        to_run.read(count, |path| {
            let mut out = Vec::new();
            for name in self
                .files
                .get(path)
                .map(|source| module_imports(path, source))
                .unwrap_or_default()
            {
                if is_relative(&name) {
                    let to = resolve_in(&self.files, path, &name)?;
                    if !self.loaded.contains_key(&to) {
                        out.push(to);
                    }
                }
            }
            Some(out)
        })
    }

    /// Gives `paths` new specifiers, so the next import of each runs it anew, and answers
    /// them; the modules importing them keep theirs.
    pub(crate) fn respecify(&mut self, paths: &[String]) -> Vec<String> {
        self.generation += 1;
        paths.iter().map(|path| self.let_go(path)).collect()
    }

    /// Lets go of the instance of the module at `path`: no import resolves to it again, and the
    /// next runs the module anew under the specifier answered.
    fn let_go(&mut self, path: &str) -> String {
        if let Some(source) = self.loaded.remove(path) {
            self.superseded += source.len();
            self.live -= source.len();
        }
        self.remove_edges_of(path);
        let specifier = format!("{path}#{}", self.generation);
        self.path_of.insert(specifier.clone(), path.to_string());
        if let Some(old) = self.current.insert(path.to_string(), specifier.clone()) {
            self.path_of.remove(&old);
        }
        specifier
    }

    /// Gives `paths` and every module importing one of them, transitively, new specifiers, and
    /// answers how many modules those are.
    pub(crate) fn rerun(&mut self, paths: &[String]) -> usize {
        let mut reached: BTreeSet<String> = paths.iter().cloned().collect();
        let mut stack: Vec<String> = paths.to_vec();
        while let Some(path) = stack.pop() {
            for (base, _) in self.importers.get(&path).into_iter().flatten() {
                if reached.insert(base.clone()) {
                    stack.push(base.clone());
                }
            }
        }
        if reached.is_empty() {
            return 0;
        }
        let reached: Vec<String> = reached.into_iter().collect();
        self.respecify(&reached);
        reached.len()
    }

    /// Gives every module importing one of `paths`, transitively, a new specifier, as
    /// [`Graph::update`] does for the modules a change reaches; `paths` ran again and hold what
    /// the others of them export now.
    pub(crate) fn rerun_importers(&mut self, paths: &[String]) -> usize {
        let ran: HashSet<&str> = paths.iter().map(String::as_str).collect();
        let importers: BTreeSet<String> = paths
            .iter()
            .flat_map(|path| self.importers.get(path).into_iter().flatten())
            .filter(|(base, _)| !ran.contains(base.as_str()))
            .map(|(base, _)| base.clone())
            .collect();
        let importers: Vec<String> = importers.into_iter().collect();
        self.rerun(&importers)
    }

    /// Lets go of the modules no import leads to any more but the entry, once an evaluation has
    /// run: an edit of one runs nothing, and an import of one runs it anew.
    pub(crate) fn let_go_unimported(&mut self, entry: &str) {
        if self.unimported.is_empty() {
            return;
        }
        self.generation += 1;
        while let Some(path) = self.unimported.pop_first() {
            if path != entry
                && !self.importers.contains_key(&path)
                && self.loaded.contains_key(&path)
            {
                self.let_go(&path);
            }
        }
    }
}
