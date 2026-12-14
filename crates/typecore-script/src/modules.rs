//! How the engine finds a document's modules: the resolver and loader over the document's transformed
//! modules and the compiled-in components, and the record of what an evaluation loaded, which
//! an [`Evaluator`](crate::Evaluator) reads to tell which modules an edit reaches.
//!
//! The engine keeps a loaded module by its specifier for as long as the context lives. A module
//! of the document is loaded under its document path the first time; when its source changes, or a
//! module it imports is loaded again, it is loaded again under `path#generation`, so the
//! modules it does not reach keep their instance and the ones it reaches run anew.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::module::Declared;
use rquickjs::{Ctx, Module};
use typecore_author::{child_value_imports, element_type_imports};

use crate::{ModuleChanges, ModuleSources, ProductModules, locked};

/// Collapses `.` and `..` segments.
fn normalize(path: &str) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            s => out.push(s),
        }
    }
    Some(out.join("/"))
}

/// The compiled-in source of the product's module `name`, or of its design module `name` as
/// transformed.
fn component(product: &'static dyn ProductModules, name: &str) -> Option<&'static str> {
    let name = product.components().resolve_specifier(name);
    let name = name.as_ref();
    product
        .modules()
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, s)| *s)
        .or_else(|| match product.designs().get(name)? {
            Ok(js) => Some(js.as_str()),
            Err(_) => None,
        })
}

/// Why the product's design module `name` does not load: the diagnostics of its transform;
/// `None` for a module that loads or is none.
fn design_error<'p>(product: &'p dyn ProductModules, name: &str) -> Option<&'p str> {
    product
        .designs()
        .get(name)?
        .as_ref()
        .err()
        .map(String::as_str)
}

/// The document module `name`, imported by the document module at `base`, resolves to: the first of
/// the path itself, the path with a module extension, and the folder's index module that is
/// among `files`.
fn resolve_in(files: &ModuleSources, base: &str, name: &str) -> Option<String> {
    if !name.starts_with("./") && !name.starts_with("../") {
        return None;
    }
    let dir = base.rsplit_once('/').map_or("", |(d, _)| d);
    let joined = normalize(&format!("{dir}/{name}"))?;
    [
        joined.clone(),
        format!("{joined}.tsx"),
        format!("{joined}.ts"),
        format!("{joined}.jsx"),
        format!("{joined}.js"),
        format!("{joined}/index.tsx"),
        format!("{joined}/index.ts"),
    ]
    .into_iter()
    .find(|c| files.contains_key(c))
}

/// How the importers of a module use what they import from it: the specifiers used only as
/// element types, and those used only as children written directly in an element.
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

/// The loaded modules whose source changed, which can be run again without the modules
/// importing them, and for each whether an importer places what it exports as a child.
pub(crate) struct Relinkable {
    pub(crate) changed: Vec<String>,
    pub(crate) values: Vec<bool>,
}

/// The document's modules and what the context has loaded of them.
pub(crate) struct Graph {
    /// The product whose modules are compiled in.
    product: &'static dyn ProductModules,
    /// The document's transformed modules by path, as the current evaluation sees them.
    pub(crate) files: ModuleSources,
    /// The specifier each document path loads under now.
    current: BTreeMap<String, String>,
    /// The document path of every current specifier.
    path_of: HashMap<String, String>,
    /// The source each document path was loaded from, for the paths loaded under their current
    /// specifier.
    loaded: ModuleSources,
    /// The source bytes `loaded` holds.
    live: usize,
    /// What each import a loaded document module made resolved to: (importer, specifier) to path.
    edges: BTreeMap<(String, String), String>,
    /// The imports of `edges` by the path they resolved to.
    importers: HashMap<String, BTreeSet<(String, String)>>,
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
            current: BTreeMap::new(),
            path_of: HashMap::new(),
            loaded: ModuleSources::new(),
            live: 0,
            edges: BTreeMap::new(),
            importers: HashMap::new(),
            generation: 0,
            superseded: 0,
            element_types: HashMap::new(),
        }
    }

    /// The specifier `path` loads under, handing out the path itself the first time.
    fn specifier(&mut self, path: &str) -> String {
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

    /// The specifier the entry module loads under.
    pub(crate) fn entry(&mut self, entry: &str) -> String {
        self.specifier(entry)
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

    /// Takes `given` as the document's modules, giving no module a new specifier. Answers
    /// whether the paths the document holds are the ones it held, told the modules that changed
    /// (`hint`): each of them stood in the document before and stands in it now.
    pub(crate) fn take(&mut self, given: Given, hint: Option<&BTreeSet<String>>) -> bool {
        match given {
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
        }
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
        for ((base, name), path) in &self.edges {
            if resolve_in(&self.files, base, name).as_ref() != Some(path) {
                changed.insert(base.clone());
            }
        }
        let mut importers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for ((base, _), path) in &self.edges {
            importers.entry(path).or_default().push(base);
        }
        let mut stack: Vec<String> = changed.iter().cloned().collect();
        while let Some(path) = stack.pop() {
            for base in importers.get(path.as_str()).into_iter().flatten() {
                if changed.insert(base.to_string()) {
                    stack.push(base.to_string());
                }
            }
        }
        if changed.is_empty() {
            return 0;
        }
        self.generation += 1;
        for path in &changed {
            if let Some(source) = self.loaded.remove(path) {
                self.superseded += source.len();
                self.live -= source.len();
            }
            self.remove_edges_of(path);
            let specifier = format!("{path}#{}", self.generation);
            self.path_of.insert(specifier.clone(), path.clone());
            // The instance under the old specifier has resolved its imports already, and no
            // import resolves to it again.
            if let Some(old) = self.current.insert(path.clone(), specifier) {
                self.path_of.remove(&old);
            }
        }
        changed.len()
    }
}

impl Graph {
    /// The modules whose imports resolved to `path` in the evaluations so far, each once.
    pub(crate) fn importers_of(&self, path: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .importers
            .get(path)
            .into_iter()
            .flatten()
            .map(|(base, _)| base.clone())
            .collect();
        out.dedup();
        out
    }

    /// Records that the module at `base` imports `name`, which resolved to `path`.
    fn add_edge(&mut self, base: String, name: String, path: String) {
        self.importers
            .entry(path.clone())
            .or_default()
            .insert((base.clone(), name.clone()));
        if let Some(old) = self.edges.insert((base.clone(), name.clone()), path)
            && let Some(set) = self.importers.get_mut(&old)
        {
            set.remove(&(base, name));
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
            if let Some(path) = self.edges.remove(&key)
                && let Some(set) = self.importers.get_mut(&path)
            {
                set.remove(&key);
                if set.is_empty() {
                    self.importers.remove(&path);
                }
            }
        }
    }

    /// Takes `files` as the document's modules and answers the loaded modules whose source
    /// changed, where each of them can be run again without the modules importing it: none
    /// is the entry, every import now resolves where it did, and every module importing one
    /// of them, unchanged itself, uses what it imports only as element types
    /// ([`typecore_author::element_type_imports`]) or as children written directly in an
    /// element ([`typecore_author::child_value_imports`]). `None` where any of that fails.
    pub(crate) fn relinkable(
        &mut self,
        given: Given,
        entry: &str,
        hint: Option<&BTreeSet<String>>,
    ) -> Option<Relinkable> {
        // An import resolves by the paths the document holds alone; told the modules that
        // changed, each of them in the document before and now, the paths are the same.
        let same_paths = self.take(given, hint);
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
        if !same_paths {
            for ((base, name), path) in &self.edges {
                if resolve_in(&self.files, base, name).as_ref() != Some(path) {
                    return None;
                }
            }
        }
        let changing: HashSet<&str> = changed.iter().map(String::as_str).collect();
        let mut values = Vec::with_capacity(changed.len());
        for path in &changed {
            let edges: Vec<(String, String)> = self
                .importers
                .get(path)
                .into_iter()
                .flatten()
                .cloned()
                .collect();
            let mut as_value = false;
            for (base, name) in edges {
                if changing.contains(base.as_str()) {
                    return None;
                }
                let uses = self.uses(&base);
                if uses.types.contains(&name) {
                    continue;
                }
                if !uses.values.contains(&name) {
                    return None;
                }
                as_value = true;
            }
            values.push(as_value);
        }
        Some(Relinkable { changed, values })
    }

    /// The imports of the loaded module at `path` used only as element types, and those used
    /// only as children, kept by its source.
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

    /// The specifier `path` loads under now, if it was loaded.
    pub(crate) fn current(&self, path: &str) -> Option<String> {
        self.current.get(path).cloned()
    }

    /// Gives `paths` new specifiers, so the next import of each runs it anew, and answers
    /// them; the modules importing them keep theirs.
    pub(crate) fn respecify(&mut self, paths: &[String]) -> Vec<String> {
        self.generation += 1;
        paths
            .iter()
            .map(|path| {
                if let Some(source) = self.loaded.remove(path) {
                    self.superseded += source.len();
                    self.live -= source.len();
                }
                self.remove_edges_of(path);
                let specifier = format!("{path}#{}", self.generation);
                self.path_of.insert(specifier.clone(), path.clone());
                if let Some(old) = self.current.insert(path.clone(), specifier.clone()) {
                    self.path_of.remove(&old);
                }
                specifier
            })
            .collect()
    }

    /// Gives every module importing one of `paths`, transitively, a new specifier, as
    /// [`Graph::update`] does for the modules a change reaches.
    pub(crate) fn rerun_importers(&mut self, paths: &[String]) -> usize {
        let mut importers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for ((base, _), path) in &self.edges {
            importers.entry(path).or_default().push(base);
        }
        let mut reached: BTreeSet<String> = BTreeSet::new();
        let mut stack: Vec<String> = paths.to_vec();
        while let Some(path) = stack.pop() {
            for base in importers.get(path.as_str()).into_iter().flatten() {
                if reached.insert(base.to_string()) {
                    stack.push(base.to_string());
                }
            }
        }
        let reached: Vec<String> = reached.into_iter().collect();
        if !reached.is_empty() {
            self.respecify(&reached);
        }
        reached.len()
    }
}

/// Resolves and loads the document's modules and the components' modules.
#[derive(Clone)]
pub(crate) struct Modules(pub(crate) Arc<Mutex<Graph>>);

impl Resolver for Modules {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<String> {
        let product = locked(&self.0).product;
        // A component module is named by the package it is, an alias by the package it stands
        // for: its own relative imports then resolve inside that package, and an alias and the
        // package are one module.
        if component(product, name).is_some() || design_error(product, name).is_some() {
            return Ok(product.components().resolve_specifier(name).into_owned());
        }
        let not_found = || rquickjs::Error::new_resolving(base, name);
        let mut graph = locked(&self.0);
        // The entry is imported by its specifier, with no module importing it.
        if base.is_empty() && graph.path_of.contains_key(name) {
            return Ok(name.to_string());
        }
        if !name.starts_with("./") && !name.starts_with("../") {
            return Err(not_found());
        }
        let package = product.components().package;
        if base.starts_with(package) {
            let joined = format!("{package}/{}", name.trim_start_matches("./"));
            return component(product, &joined)
                .map(|_| joined.clone())
                .ok_or_else(not_found);
        }
        // An entry named by a relative path resolves from the document folder.
        if base.is_empty() {
            let path = resolve_in(&graph.files, "", name).ok_or_else(not_found)?;
            return Ok(graph.specifier(&path));
        }
        let from = graph.path_of.get(base).cloned().ok_or_else(not_found)?;
        let path = resolve_in(&graph.files, &from, name).ok_or_else(not_found)?;
        graph.add_edge(from, name.to_string(), path.clone());
        Ok(graph.specifier(&path))
    }
}

impl Loader for Modules {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<Module<'js, Declared>> {
        let product = locked(&self.0).product;
        if let Some(e) = design_error(product, name) {
            return Err(rquickjs::Error::new_loading_message(name, e));
        }
        let source: Arc<str> = match component(product, name) {
            Some(s) => Arc::from(s),
            None => {
                let mut graph = locked(&self.0);
                let path = graph
                    .path_of
                    .get(name)
                    .cloned()
                    .ok_or_else(|| rquickjs::Error::new_loading(name))?;
                let source = graph
                    .files
                    .get(&path)
                    .cloned()
                    .ok_or_else(|| rquickjs::Error::new_loading(name))?;
                graph.live += source.len();
                if let Some(was) = graph.loaded.insert(path, source.clone()) {
                    graph.live -= was.len();
                }
                source
            }
        };
        Module::declare(ctx.clone(), name, source.as_bytes())
    }
}
