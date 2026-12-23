//! How the engine finds the modules a document imports: the document's own, transformed, and
//! those the product compiles in.

use std::sync::{Arc, Mutex};

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::module::Declared;
use rquickjs::{Ctx, Module};

use crate::modules::Graph;
use crate::{ModuleSources, ProductModules, locked};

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

/// Whether an import of `name` leads to a file beside the module importing it.
pub(crate) fn is_relative(name: &str) -> bool {
    name.starts_with("./") || name.starts_with("../")
}

/// The document module `name`, imported by the document module at `base`, resolves to: the first of
/// the path itself, the path with a module extension, and the folder's index module that is
/// among `files`.
pub(crate) fn resolve_in(files: &ModuleSources, base: &str, name: &str) -> Option<String> {
    if !is_relative(name) {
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

/// Resolves and loads the document's modules and the product's.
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
        let not_found = || rquickjs::Error::new_resolving(base, name);
        let product = {
            let mut graph = locked(&self.0);
            // A module of the document imports another by a relative path, and the host asks for
            // one by its specifier, with no module importing it.
            if is_relative(name)
                && let Some(importer) = graph.path_of(base)
            {
                return graph.import(importer, name).ok_or_else(not_found);
            }
            if base.is_empty() && graph.path_of(name).is_some() {
                return Ok(name.to_string());
            }
            graph.product()
        };
        // A component module is named by the package it is, an alias by the package it stands
        // for: its own relative imports then resolve inside that package, and an alias and the
        // package are one module.
        if component(product, name).is_some() || design_error(product, name).is_some() {
            return Ok(product.components().resolve_specifier(name).into_owned());
        }
        let package = product.components().package;
        if is_relative(name) && base.starts_with(package) {
            let joined = format!("{package}/{}", name.trim_start_matches("./"));
            return component(product, &joined)
                .map(|_| joined.clone())
                .ok_or_else(not_found);
        }
        Err(not_found())
    }
}

impl Loader for Modules {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<Module<'js, Declared>> {
        let (source, product) = {
            let mut graph = locked(&self.0);
            (graph.load(name), graph.product())
        };
        if let Some(source) = source {
            return Module::declare(ctx.clone(), name, source.as_bytes());
        }
        if let Some(e) = design_error(product, name) {
            return Err(rquickjs::Error::new_loading_message(name, e));
        }
        let source = component(product, name).ok_or_else(|| rquickjs::Error::new_loading(name))?;
        Module::declare(ctx.clone(), name, source)
    }
}
