//! The transform of a document's modules: every module turned into the JavaScript the script
//! host runs ([`transform_modules`]), and the transforms kept between builds, one per module
//! while its source stays ([`TransformCache`]). An edit transforms again only the modules
//! whose source it changed; the memo tells the cache which ones, so it compares no other.
//!
//! Bound: one transform per module source of the document; the transforms of modules that
//! left the document are released by the next transform.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use typecore_author::{DataSites, data_sites, jsx_tags, module_state, transform};
use typecore_model::assets::DocumentFiles;
use typecore_registry::steps::{block_on, yield_now};
use typecore_registry::{Code, Diagnostic, ProductComponents, Source};
use typecore_script::{ModuleChanges, ModuleSources, ScriptError};

use crate::is_module;

/// Why a document's modules could not be evaluated.
#[derive(Debug, Clone, PartialEq)]
pub enum EvalError {
    /// Sources that could not be transformed: `syntax` diagnostics.
    Author(Vec<Diagnostic>),
    /// The evaluation failed.
    Script(ScriptError),
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalError::Author(errors) => {
                for (i, error) in errors.iter().enumerate() {
                    if i > 0 {
                        writeln!(f)?;
                    }
                    write!(f, "{error}")?;
                }
                Ok(())
            }
            EvalError::Script(e) => write!(f, "{e}"),
        }
    }
}

impl Error for EvalError {}

/// The modules of `files` transformed to JavaScript by `transform`, given each module's text
/// and bytes; a module `held` gives is taken as it gives it, unread.
///
/// # Errors
///
/// [`EvalError::Author`] with every module that does not read, is not UTF-8 or does not
/// transform.
pub fn transform_modules(
    files: &dyn DocumentFiles,
    held: impl FnMut(&str) -> Option<Arc<str>>,
    transform: impl FnMut(&str, &str, &[u8]) -> Result<Arc<str>, Vec<Diagnostic>>,
) -> Result<ModuleSources, EvalError> {
    block_on(transform_modules_stepping(files, held, transform))
}

/// [`transform_modules`] run in steps (`typecore_registry::steps`): it yields after each module
/// it hands `transform`.
async fn transform_modules_stepping(
    files: &dyn DocumentFiles,
    mut held: impl FnMut(&str) -> Option<Arc<str>>,
    mut transform: impl FnMut(&str, &str, &[u8]) -> Result<Arc<str>, Vec<Diagnostic>>,
) -> Result<ModuleSources, EvalError> {
    let mut modules = BTreeMap::new();
    let mut errors = Vec::new();
    for path in files.paths().filter(|p| is_module(p)) {
        let js = match held(path) {
            Some(js) => Ok(js),
            None => {
                let made = module_js(files, path, &mut transform);
                yield_now().await;
                made
            }
        };
        match js {
            Ok(js) => {
                modules.insert(path.to_string(), js);
            }
            Err(e) => errors.extend(e),
        }
    }
    if errors.is_empty() {
        Ok(modules)
    } else {
        Err(EvalError::Author(errors))
    }
}

/// The module at `path` of `files` read and transformed by `transform`, given its text and
/// bytes; the `syntax` diagnostics of a module that does not read, is not UTF-8 or does not
/// transform.
fn module_js(
    files: &dyn DocumentFiles,
    path: &str,
    transform: &mut impl FnMut(&str, &str, &[u8]) -> Result<Arc<str>, Vec<Diagnostic>>,
) -> Result<Arc<str>, Vec<Diagnostic>> {
    let source = |message: String| {
        vec![Diagnostic::new(Code::Syntax, message).at(Some(Source {
            file: path.to_string(),
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 1,
        }))]
    };
    let bytes = files.read(path).map_err(|e| source(e.to_string()))?;
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return Err(source("the source is not UTF-8".to_string()));
    };
    transform(path, text, &bytes)
}

/// A module's transform, kept while its source stays.
pub struct Transformed {
    /// The source it was transformed from.
    pub source: Vec<u8>,
    pub js: Arc<str>,
    /// Whether the module can write state another module's evaluation reads
    /// ([`module_state`]).
    pub stateful: bool,
    /// The data references it writes.
    pub sites: Arc<DataSites>,
    /// The component names its JSX elements are written with.
    pub tags: BTreeSet<String>,
}

/// What the transforms of a [`TransformCache`] did so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EvalWork {
    /// Modules transformed.
    pub transforms: u64,
    /// Modules whose source a transform read to tell whether it changed.
    pub modules_compared: u64,
}

/// The transforms of a document's modules kept between builds, made against the product's
/// packages, with what the transforms so far did.
pub struct TransformCache {
    components: &'static ProductComponents,
    held: BTreeMap<String, Arc<Transformed>>,
    /// The data references of the modules held that write any, by path.
    sites: BTreeMap<String, Arc<DataSites>>,
    /// The modules held that can write state another module's evaluation reads.
    stateful: usize,
    work: EvalWork,
}

impl TransformCache {
    /// No transform yet; each made against `components`.
    #[must_use]
    pub fn new(components: &'static ProductComponents) -> Self {
        TransformCache {
            components,
            held: BTreeMap::new(),
            sites: BTreeMap::new(),
            stateful: 0,
            work: EvalWork::default(),
        }
    }

    /// A cache of its own that holds the transforms this one holds, shared, and has done nothing
    /// yet.
    #[must_use]
    pub fn fork(&self) -> Self {
        TransformCache {
            components: self.components,
            held: self.held.clone(),
            sites: self.sites.clone(),
            stateful: self.stateful,
            work: EvalWork::default(),
        }
    }

    /// Every module of `files` transformed, from the cache where its source is unchanged, in
    /// steps (`typecore_registry::steps`): it yields after each module it reads. Told which
    /// modules `changed`, the others held are taken unread. The transforms of modules no longer
    /// among `files` are released first.
    ///
    /// # Errors
    ///
    /// [`EvalError::Author`], as [`transform_modules`] answers it.
    pub async fn transform_stepping(
        &mut self,
        files: &dyn DocumentFiles,
        changed: Option<&BTreeSet<String>>,
    ) -> Result<ModuleSources, EvalError> {
        let gone: Vec<String> = self
            .held
            .keys()
            .filter(|path| !files.contains(path) || !is_module(path))
            .cloned()
            .collect();
        for path in gone {
            self.release(&path);
        }
        let mut held: ModuleSources = match changed {
            Some(changed) => self
                .held
                .iter()
                .filter(|(p, _)| !changed.contains(*p))
                .map(|(p, t)| (p.clone(), t.js.clone()))
                .collect(),
            None => BTreeMap::new(),
        };
        transform_modules_stepping(
            files,
            |path| held.remove(path),
            |path, text, bytes| self.module(path, text, bytes),
        )
        .await
    }

    /// What `changed` names of the modules of `files`, the others taken as the last transform
    /// left them: each module among `files` transformed, from the cache where its source is
    /// unchanged, and each one no longer among them released and answered `None`. What an
    /// edit changed of the modules it hands an evaluation kept on
    /// (`typecore_script::Evaluator::evaluate_edited_stepping`), in steps as
    /// [`transform_stepping`](Self::transform_stepping) takes them.
    ///
    /// # Errors
    ///
    /// [`EvalError::Author`] with every changed module that does not read, is not UTF-8 or
    /// does not transform.
    pub async fn transform_changed_stepping(
        &mut self,
        files: &dyn DocumentFiles,
        changed: &BTreeSet<String>,
    ) -> Result<ModuleChanges, EvalError> {
        let mut out = Vec::new();
        let mut errors = Vec::new();
        for path in changed.iter().filter(|p| is_module(p)) {
            if !files.contains(path) {
                self.release(path);
                out.push((path.clone(), None));
                continue;
            }
            let made = module_js(files, path, &mut |path, text, bytes| {
                self.module(path, text, bytes)
            });
            yield_now().await;
            match made {
                Ok(js) => out.push((path.clone(), Some(js))),
                Err(e) => errors.extend(e),
            }
        }
        if errors.is_empty() {
            Ok(out)
        } else {
            Err(EvalError::Author(errors))
        }
    }

    /// The transform of the module at `path`, read as `text` and `bytes`: the one held while
    /// its source is the same, else made and held.
    fn module(
        &mut self,
        path: &str,
        text: &str,
        bytes: &[u8],
    ) -> Result<Arc<str>, Vec<Diagnostic>> {
        self.work.modules_compared += 1;
        if let Some(t) = self.held.get(path)
            && t.source == bytes
        {
            return Ok(t.js.clone());
        }
        self.work.transforms += 1;
        let js: Arc<str> = Arc::from(transform(path, text, self.components)?);
        let made = Transformed {
            source: bytes.to_vec(),
            js: js.clone(),
            stateful: module_state(path, text).is_some(),
            sites: Arc::new(data_sites(path, text, self.components)),
            tags: jsx_tags(path, text),
        };
        self.release(path);
        if made.stateful {
            self.stateful += 1;
        }
        if !made.sites.is_empty() {
            self.sites.insert(path.to_string(), Arc::clone(&made.sites));
        }
        self.held.insert(path.to_string(), Arc::new(made));
        Ok(js)
    }

    /// Lets go of the transform held of the module at `path`.
    fn release(&mut self, path: &str) {
        if let Some(gone) = self.held.remove(path) {
            if gone.stateful {
                self.stateful -= 1;
            }
            self.sites.remove(path);
        }
    }

    /// The transform held of the module at `path`.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Transformed> {
        self.held.get(path).map(|t| &**t)
    }

    /// Whether no module held can write state another module's evaluation reads, so an
    /// evaluation may keep the instances of the modules an edit does not reach.
    #[must_use]
    pub fn stateless(&self) -> bool {
        self.stateful == 0
    }

    /// The data references of the modules held that write any, by path.
    #[must_use]
    pub fn sites(&self) -> &BTreeMap<String, Arc<DataSites>> {
        &self.sites
    }

    /// Every transform held, by module path.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Transformed)> {
        self.held.iter().map(|(path, t)| (path, &**t))
    }

    /// The transforms held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.held.len()
    }

    /// Whether no transform is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// What the transforms so far did.
    #[must_use]
    pub fn work(&self) -> EvalWork {
        self.work
    }
}
