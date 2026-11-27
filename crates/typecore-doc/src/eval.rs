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
use std::rc::Rc;
use std::sync::Arc;

use typecore_author::{DataSites, data_sites, jsx_tags, module_state, transform};
use typecore_model::assets::DeckFiles;
use typecore_registry::{Code, Diagnostic, ProductComponents, Source};
use typecore_script::{ModuleSources, ScriptError};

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
    files: &dyn DeckFiles,
    mut held: impl FnMut(&str) -> Option<Rc<str>>,
    mut transform: impl FnMut(&str, &str, &[u8]) -> Result<Rc<str>, Vec<Diagnostic>>,
) -> Result<ModuleSources, EvalError> {
    let mut modules = BTreeMap::new();
    let mut errors = Vec::new();
    for path in files.paths().filter(|p| is_module(p)) {
        if let Some(js) = held(path) {
            modules.insert(path.to_string(), js);
            continue;
        }
        let source = |message: String| {
            Diagnostic::new(Code::Syntax, message).at(Some(Source {
                file: path.to_string(),
                line: 1,
                column: 1,
                end_line: 1,
                end_column: 1,
            }))
        };
        let bytes = match files.read(path) {
            Ok(bytes) => bytes,
            Err(e) => {
                errors.push(source(e.to_string()));
                continue;
            }
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            errors.push(source("the source is not UTF-8".to_string()));
            continue;
        };
        match transform(path, text, &bytes) {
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

/// A module's transform, kept while its source stays.
pub struct Transformed {
    /// The source it was transformed from.
    pub source: Vec<u8>,
    pub js: Rc<str>,
    /// Whether the module can write state another module's evaluation reads
    /// ([`module_state`]).
    pub stateful: bool,
    /// The data references it writes.
    pub sites: Arc<DataSites>,
    /// The component names its JSX elements are written with.
    pub tags: BTreeSet<String>,
}

/// The transforms of a document's modules kept between builds, made against the product's
/// packages, with what the transforms so far did.
pub struct TransformCache {
    components: &'static ProductComponents,
    held: BTreeMap<String, Transformed>,
    /// Modules transformed.
    transforms: u64,
    /// Modules whose source a transform read to tell whether it changed.
    compared: u64,
}

impl TransformCache {
    /// No transform yet; each made against `components`.
    #[must_use]
    pub fn new(components: &'static ProductComponents) -> Self {
        TransformCache {
            components,
            held: BTreeMap::new(),
            transforms: 0,
            compared: 0,
        }
    }

    /// Every module of `files` transformed, from the cache where its source is unchanged.
    /// Told which modules `changed`, the others held are taken unread. The transforms of
    /// modules no longer among `files` are released first.
    ///
    /// # Errors
    ///
    /// [`EvalError::Author`], as [`transform_modules`] answers it.
    pub fn transform(
        &mut self,
        files: &dyn DeckFiles,
        changed: Option<&BTreeSet<String>>,
    ) -> Result<ModuleSources, EvalError> {
        self.held
            .retain(|path, _| files.contains(path) && is_module(path));
        let TransformCache {
            components,
            held: transformed,
            transforms,
            compared,
        } = self;
        let mut held: ModuleSources = match changed {
            Some(changed) => transformed
                .iter()
                .filter(|(p, _)| !changed.contains(*p))
                .map(|(p, t)| (p.clone(), t.js.clone()))
                .collect(),
            None => BTreeMap::new(),
        };
        transform_modules(
            files,
            |path| held.remove(path),
            |path, text, bytes| {
                *compared += 1;
                if let Some(t) = transformed.get(path)
                    && t.source == bytes
                {
                    return Ok(t.js.clone());
                }
                *transforms += 1;
                let js: Rc<str> = Rc::from(transform(path, text, components)?);
                transformed.insert(
                    path.to_string(),
                    Transformed {
                        source: bytes.to_vec(),
                        js: js.clone(),
                        stateful: module_state(path, text).is_some(),
                        sites: Arc::new(data_sites(path, text, components)),
                        tags: jsx_tags(path, text),
                    },
                );
                Ok(js)
            },
        )
    }

    /// The transform held of the module at `path`.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Transformed> {
        self.held.get(path)
    }

    /// Whether no module held can write state another module's evaluation reads, so an
    /// evaluation may keep the instances of the modules an edit does not reach.
    #[must_use]
    pub fn stateless(&self) -> bool {
        self.held.values().all(|t| !t.stateful)
    }

    /// Every transform held, by module path.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Transformed)> {
        self.held.iter()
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

    /// Modules transformed so far.
    #[must_use]
    pub fn transforms(&self) -> u64 {
        self.transforms
    }

    /// Modules whose source the transforms so far read to tell whether it changed.
    #[must_use]
    pub fn compared(&self) -> u64 {
        self.compared
    }
}
