//! The function a call of a function component calls, resolved over facts each read from one
//! module's text: for every JSX element, what its tag names in its own module (a function, an
//! import, or neither), and for every export, what function it names there. A module is parsed
//! once for its facts, which hold until that module's text changes; the steps from one module
//! to another (an import's target, a document design's records) are taken at each resolution and
//! read no module again. A resolution answers what [`called_function`](super::called_function)
//! answers, with every file it read.
//!
//! Bound: one entry per module read, holding one fact per JSX element whose tag is a name and
//! one per export; [`CallFacts::forget`] drops a module's entry when its text changes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use super::*;

/// What a name means in its own module: a function declared there, an import, or neither.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Named {
    /// A function at this start in the module.
    Function(u32),
    /// What `specifier` exports as `name` (none: its default export).
    Import {
        specifier: String,
        name: Option<String>,
    },
    Nothing,
}

/// A JSX element's tag: what it names, the name it is imported as (or its own), and the
/// `design` the element names as a literal.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Tag {
    named: Named,
    tag: String,
    design: Option<String>,
}

/// The facts of one module that resolve calls written in it and calls of what it exports.
#[derive(Debug, Default, PartialEq, Eq)]
struct ModuleCalls {
    /// Each JSX element whose tag is a name, by the line and column it starts at.
    tags: BTreeMap<(u32, u32), Tag>,
    /// What each export names (none: the default export).
    exports: BTreeMap<Option<String>, Named>,
}

/// A call resolved: the function it calls and every file its resolution read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallResolution {
    /// The file and start of the function, as [`called_function`](super::called_function)
    /// answers it.
    pub function: Option<(String, u32)>,
    /// The document paths the resolution read, those that hold no file included.
    pub read: BTreeSet<String>,
}

/// The facts of the modules read so far, kept until a module's text changes.
pub struct CallFacts {
    /// The product's component library the modules are written against.
    library: &'static dyn ProductLibrary,
    /// Each module read, `None` for one that does not parse or holds no text.
    modules: BTreeMap<String, Option<Arc<ModuleCalls>>>,
    parsed: u64,
}

impl fmt::Debug for CallFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CallFacts")
            .field("modules", &self.modules)
            .field("parsed", &self.parsed)
            .finish_non_exhaustive()
    }
}

impl CallFacts {
    /// No module's facts yet, the modules written against `library`.
    pub fn new(library: &'static dyn ProductLibrary) -> Self {
        CallFacts {
            library,
            modules: BTreeMap::new(),
            parsed: 0,
        }
    }

    /// The modules parsed so far.
    pub fn parsed(&self) -> u64 {
        self.parsed
    }

    /// The modules whose facts are held.
    pub fn len(&self) -> usize {
        self.modules.len()
    }

    /// Whether no module's facts are held.
    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// Drops the facts of the file at `path`, for a file whose text changed, was added or
    /// was removed.
    pub fn forget(&mut self, path: &str) {
        self.modules.remove(path);
    }

    /// The function the call `call` calls, read over `source` (a document file's text by its document
    /// path) and the facts held.
    pub fn resolve<S: AsRef<str>>(
        &mut self,
        call: &Source,
        source: impl Fn(&str) -> Option<S>,
    ) -> CallResolution {
        let read = RefCell::new(BTreeSet::new());
        let function = self.function_called(call, &source, &read);
        CallResolution {
            function,
            read: read.into_inner(),
        }
    }

    fn function_called<S: AsRef<str>>(
        &mut self,
        call: &Source,
        source: &impl Fn(&str) -> Option<S>,
        read: &RefCell<BTreeSet<String>>,
    ) -> Option<(String, u32)> {
        let tag = self
            .facts(&call.file, source, read)?
            .tags
            .get(&(call.line, call.column))?
            .clone();
        if let Some(found) = self.follow(&call.file, tag.named, source, read) {
            return Some(found);
        }
        // A tag that names no function: a document design's tree module or a library tree
        // design's module draws it.
        let recording = |p: &str| {
            read.borrow_mut().insert(p.to_string());
            source(p)
        };
        let reading = Reading::new(recording, self.library);
        let node = Node::new("");
        let module = super::edits::resolver(&node, &reading, Expected::Array)
            .deck_design_module(&tag.tag, tag.design.as_deref());
        let module = match module {
            Some(module) => module,
            None => self
                .library
                .library_design_module(&tag.tag, tag.design.as_deref())?
                .to_string(),
        };
        self.exported(&module, None, source, read)
    }

    /// The function `named`, written in `file`, names: through imports and exports to the
    /// module that declares it.
    fn follow<S: AsRef<str>>(
        &mut self,
        file: &str,
        named: Named,
        source: &impl Fn(&str) -> Option<S>,
        read: &RefCell<BTreeSet<String>>,
    ) -> Option<(String, u32)> {
        let mut file = file.to_string();
        let mut named = named;
        for _ in 0..STEPS {
            match named {
                Named::Function(start) => return Some((file, start)),
                Named::Nothing => return None,
                Named::Import { specifier, name } => {
                    let target = crate::index::resolve_import(&file, &specifier, |c| {
                        read.borrow_mut().insert(c.to_string());
                        source(c).is_some()
                    })?;
                    named = self
                        .facts(&target, source, read)?
                        .exports
                        .get(&name)
                        .cloned()
                        .unwrap_or(Named::Nothing);
                    file = target;
                }
            }
        }
        None
    }

    /// The function `file` exports as `name` (none: its default export).
    fn exported<S: AsRef<str>>(
        &mut self,
        file: &str,
        name: Option<String>,
        source: &impl Fn(&str) -> Option<S>,
        read: &RefCell<BTreeSet<String>>,
    ) -> Option<(String, u32)> {
        let named = self
            .facts(file, source, read)?
            .exports
            .get(&name)
            .cloned()?;
        self.follow(file, named, source, read)
    }

    /// The facts of the module at `path`, parsed on first need: the document file's text, or the
    /// registry's source of a library tree design.
    fn facts<S: AsRef<str>>(
        &mut self,
        path: &str,
        source: &impl Fn(&str) -> Option<S>,
        read: &RefCell<BTreeSet<String>>,
    ) -> Option<Arc<ModuleCalls>> {
        read.borrow_mut().insert(path.to_string());
        if let Some(held) = self.modules.get(path) {
            return held.clone();
        }
        let text: Option<String> = source(path)
            .map(|t| t.as_ref().to_string())
            .or_else(|| self.library.design_module(path).map(str::to_string));
        let library = self.library;
        let facts = text.and_then(|text| {
            self.parsed += 1;
            module_calls(path, &text, library).map(Arc::new)
        });
        self.modules.insert(path.to_string(), facts.clone());
        facts
    }
}

/// The facts of the module at `path` with `text`; `None` when it does not parse.
fn module_calls(path: &str, text: &str, library: &dyn ProductLibrary) -> Option<ModuleCalls> {
    let reading = Reading::new(|p: &str| (p == path).then_some(text), library);
    let node = Node::new("");
    let resolver = super::edits::resolver(&node, &reading, Expected::Array);
    resolver.module(path, |m| {
        let mut out = ModuleCalls::default();
        for n in m.semantic.nodes().iter() {
            let AstKind::JSXElement(element) = n.kind() else {
                continue;
            };
            let JSXElementName::IdentifierReference(id) = &element.opening_element.name else {
                continue;
            };
            let start = element.span.start as usize;
            out.tags.insert(
                crate::position(m.text, start),
                Tag {
                    named: m.named(id, 0),
                    tag: m.imported_name(id),
                    design: super::modules::design_literal(
                        &element.opening_element,
                        library.design_prop(),
                    ),
                },
            );
        }
        for name in export_names(m.program) {
            let named = m.exported_function(name.as_deref());
            out.exports.insert(name, named);
        }
        out
    })
}

/// Every name a module exports, `None` for its default export.
fn export_names(program: &Program<'_>) -> BTreeSet<Option<String>> {
    let mut names = BTreeSet::new();
    for statement in &program.body {
        match statement {
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        names.insert(Some(id.name.to_string()));
                    }
                }
                Declaration::VariableDeclaration(list) => {
                    for d in &list.declarations {
                        if let BindingPattern::BindingIdentifier(id) = &d.id {
                            names.insert(Some(id.name.to_string()));
                        }
                    }
                }
                _ => {}
            },
            Statement::ExportNamedDeclaration(e) => {
                for s in &e.specifiers {
                    names.insert(Some(s.exported.name().to_string()));
                }
            }
            Statement::ExportDefaultDeclaration(_) => {
                names.insert(None);
            }
            _ => {}
        }
    }
    names
}

/// How deep a name's meaning is followed through `const` bindings in one module.
const DEPTH: usize = 64;

impl<'a> Module<'a, '_, '_, '_> {
    /// What the function `file` exports as `name` names in this module, as
    /// `function_exported` reads it.
    fn exported_function(&self, name: Option<&str>) -> Named {
        for statement in &self.program.body {
            match statement {
                Statement::ExportDeclaration(e) => {
                    if let Declaration::FunctionDeclaration(f) = &e.declaration
                        && name.is_some()
                        && f.id.as_ref().map(|i| i.name.as_str()) == name
                    {
                        return Named::Function(f.span.start);
                    }
                }
                Statement::ExportDefaultDeclaration(e) if name.is_none() => {
                    if let ExportDefaultDeclarationKind::FunctionDeclaration(f) = &e.declaration {
                        return Named::Function(f.span.start);
                    }
                }
                _ => {}
            }
        }
        match self.exported(name) {
            Some((e, _)) => self.named_by(e, 0),
            None => Named::Nothing,
        }
    }

    /// What a component tag names in this module, as `function_named` reads it.
    fn named(&self, id: &'a IdentifierReference<'a>, depth: usize) -> Named {
        if depth > DEPTH {
            return Named::Nothing;
        }
        let scoping = self.semantic.scoping();
        let Some(symbol) = scoping.get_reference(id.reference_id()).symbol_id() else {
            return Named::Nothing;
        };
        let nodes = self.semantic.nodes();
        let Some(declaration) = declaration_of(self.semantic, scoping.symbol_declaration(symbol))
        else {
            return Named::Nothing;
        };
        let import = |name: Option<String>| match nodes.parent_kind(declaration) {
            AstKind::ImportDeclaration(import) => Named::Import {
                specifier: import.source.value.to_string(),
                name,
            },
            _ => Named::Nothing,
        };
        match nodes.kind(declaration) {
            AstKind::Function(f) => Named::Function(f.span.start),
            AstKind::VariableDeclarator(d) => match d.init.as_ref() {
                Some(e) => self.named_by(e, depth + 1),
                None => Named::Nothing,
            },
            AstKind::ImportSpecifier(s) => import(Some(s.imported.name().to_string())),
            AstKind::ImportDefaultSpecifier(_) => import(None),
            _ => Named::Nothing,
        }
    }

    /// What an expression names as a function in this module, as `function_of` reads it.
    fn named_by(&self, e: &'a Expression<'a>, depth: usize) -> Named {
        match e.get_inner_expression() {
            Expression::ArrowFunctionExpression(f) => Named::Function(f.span.start),
            Expression::FunctionExpression(f) => Named::Function(f.span.start),
            Expression::Identifier(id) => self.named(id, depth),
            _ => Named::Nothing,
        }
    }
}
