//! The data references a module writes (`docs/design/deck-inputs.md`, 「참조 API」), read from
//! its source before it is evaluated: the handles it declares (`const sales =
//! data("data/매출.xlsx", { encoding })` at the top level, `data` imported from the
//! product's components package), the reads it makes of a handle with literal arguments
//! (`sales.cell("실적!B3", { format, divide })`, `.table(range, { header })`, `.rows(range, {
//! key })`), and the reads of a row in a `.map` over `rows()` (`r.text("지역", { format })`,
//! `r.value("지역")`).
//!
//! A module's sites depend on its source alone, so they are kept with its transform; a read
//! of a handle another module exports names that module, and the document joins the two.

use std::collections::BTreeMap;
use std::ops::Range;

use oxc::allocator::Allocator;
use oxc::ast::AstKind;
use oxc::ast::ast::{
    Argument, BindingPattern, CallExpression, Declaration, Expression, ImportDeclarationSpecifier,
    ObjectPropertyKind, Program, Statement,
};
use oxc::parser::Parser;
use oxc::semantic::{Semantic, SemanticBuilder};
use oxc::span::{GetSpan, SourceType, Span};

use crate::Literal;
use crate::provenance::literal_value;
use typecore_registry::ProductComponents;

/// A byte range of a module's source.
pub type Bytes = Range<usize>;

fn bytes(span: Span) -> Bytes {
    span.start as usize..span.end as usize
}

/// A literal argument: its value and where it is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Arg<T> {
    pub value: T,
    pub range: Bytes,
}

/// A handle a module declares at its top level.
#[derive(Debug, Clone, PartialEq)]
pub struct DataHandle {
    /// The name the module binds it to.
    pub name: String,
    /// Where that name is written.
    pub binding: Bytes,
    /// The file it reads.
    pub path: Arg<String>,
    /// The `encoding` option.
    pub encoding: Option<Arg<String>>,
    /// The options object, where one is written.
    pub options: Option<Bytes>,
    /// The `data(…)` call.
    pub call: Bytes,
}

/// What a read's receiver is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Receiver {
    /// A handle the module declares, by its name.
    Local(String),
    /// A name the module imports: the import's specifier and the name imported.
    Imported { specifier: String, name: String },
}

/// The method of a handle a read calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataMethod {
    Cell,
    Table,
    Rows,
}

impl DataMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            DataMethod::Cell => "cell",
            DataMethod::Table => "table",
            DataMethod::Rows => "rows",
        }
    }
}

/// A read of a handle: `sales.cell("실적!B3", { format: "#,##0" })`.
#[derive(Debug, Clone, PartialEq)]
pub struct DataCall {
    pub receiver: Receiver,
    pub method: DataMethod,
    /// The whole call.
    pub call: Bytes,
    /// The reference, the first argument, when it is a literal string.
    pub reference: Option<Arg<String>>,
    pub format: Option<Arg<String>>,
    pub divide: Option<f64>,
    pub header: Option<Arg<String>>,
    pub key: Option<Arg<String>>,
}

/// What a row read calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowMethod {
    Text,
    Value,
}

/// A read of a row inside a `.map` over a `rows()` call: `r.text("비중", { format: "0%" })`.
#[derive(Debug, Clone, PartialEq)]
pub struct RowCall {
    /// The `rows()` call the `.map` runs over.
    pub rows: Bytes,
    pub method: RowMethod,
    pub call: Bytes,
    pub column: Option<Arg<String>>,
    pub format: Option<Arg<String>>,
}

/// What one module writes of data.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DataSites {
    pub handles: Vec<DataHandle>,
    /// The names the module exports its handles as, to the handles' own names.
    pub exports: BTreeMap<String, String>,
    pub calls: Vec<DataCall>,
    pub rows: Vec<RowCall>,
    /// The path and `encoding` option of every `data("<literal>")` call, top-level or not:
    /// the files the module's evaluation may read.
    pub paths: Vec<(String, Option<String>)>,
}

impl DataSites {
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty() && self.calls.is_empty()
    }

    /// The handle the module declares as `name`.
    pub fn handle(&self, name: &str) -> Option<&DataHandle> {
        self.handles.iter().find(|h| h.name == name)
    }

    /// The read whose call starts at `start`.
    pub fn call_at(&self, start: usize) -> Option<&DataCall> {
        self.calls.iter().find(|c| c.call.start == start)
    }

    /// The row read whose call starts at `start`.
    pub fn row_at(&self, start: usize) -> Option<&RowCall> {
        self.rows.iter().find(|c| c.call.start == start)
    }
}

fn string_arg(e: &Expression<'_>) -> Option<Arg<String>> {
    match literal_value(e)? {
        Literal::String(s) => Some(Arg {
            value: s,
            range: bytes(e.span()),
        }),
        _ => None,
    }
}

/// The literal entries of an options object: `{ format: "0%", divide: 100 }`.
fn options<'a>(e: &'a Expression<'a>) -> Option<BTreeMap<String, &'a Expression<'a>>> {
    let Expression::ObjectExpression(o) = e.get_inner_expression() else {
        return None;
    };
    let mut out = BTreeMap::new();
    for p in &o.properties {
        if let ObjectPropertyKind::ObjectProperty(p) = p
            && !p.computed
            && let Some(key) = p.key.static_name()
        {
            out.insert(key.to_string(), &p.value);
        }
    }
    Some(out)
}

fn arg<'a>(call: &'a CallExpression<'a>, i: usize) -> Option<&'a Expression<'a>> {
    match call.arguments.get(i)? {
        Argument::SpreadElement(_) => None,
        a => a.as_expression(),
    }
}

fn number(e: &Expression<'_>) -> Option<f64> {
    match literal_value(e)? {
        Literal::Number(n) => Some(n),
        _ => None,
    }
}

/// The names `data` is imported as from the components package.
fn data_names(program: &Program<'_>, components: &ProductComponents) -> Vec<String> {
    let mut out = Vec::new();
    for s in &program.body {
        if let Statement::ImportDeclaration(i) = s
            && components.resolve_specifier(&i.source.value) == components.package
        {
            for spec in i.specifiers.iter().flatten() {
                if let ImportDeclarationSpecifier::ImportSpecifier(s) = spec
                    && s.imported.name() == "data"
                {
                    out.push(s.local.name.to_string());
                }
            }
        }
    }
    out
}

/// Whether `call` is `data(…)` by one of `names`.
fn is_data_call(call: &CallExpression<'_>, names: &[String]) -> bool {
    matches!(call.callee.get_inner_expression(), Expression::Identifier(id) if names.iter().any(|n| n == id.name.as_str()))
}

fn handle_of(name: &str, binding: Span, call: &CallExpression<'_>) -> Option<DataHandle> {
    let path = string_arg(arg(call, 0)?)?;
    let opts = arg(call, 1);
    let entries = opts.and_then(options);
    Some(DataHandle {
        name: name.to_string(),
        binding: bytes(binding),
        path,
        encoding: entries
            .as_ref()
            .and_then(|o| o.get("encoding"))
            .and_then(|e| string_arg(e)),
        options: opts.map(|o| bytes(o.span())),
        call: bytes(call.span),
    })
}

/// The handles a top-level statement declares, and the names it exports.
fn declared(statement: &Statement<'_>, names: &[String], sites: &mut DataSites) {
    let (list, exported) = match statement {
        Statement::VariableDeclaration(v) => (v, false),
        Statement::ExportNamedDeclaration(e) => {
            for s in &e.specifiers {
                sites
                    .exports
                    .insert(s.exported.name().to_string(), s.local.name().to_string());
            }
            return;
        }
        Statement::ExportDeclaration(e) => match &e.declaration {
            Declaration::VariableDeclaration(v) => (v, true),
            _ => return,
        },
        _ => return,
    };
    if !list.kind.is_const() {
        return;
    }
    for d in &list.declarations {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&d.id, &d.init)
            && let Expression::CallExpression(call) = init.get_inner_expression()
            && is_data_call(call, names)
            && let Some(h) = handle_of(&id.name, id.span, call)
        {
            if exported {
                sites
                    .exports
                    .insert(id.name.to_string(), id.name.to_string());
            }
            sites.handles.push(h);
        }
    }
}

/// What the identifier `object` refers to, as a read's receiver.
fn receiver(
    semantic: &Semantic<'_>,
    object: &Expression<'_>,
    sites: &DataSites,
) -> Option<Receiver> {
    let Expression::Identifier(id) = object.get_inner_expression() else {
        return None;
    };
    let scoping = semantic.scoping();
    let symbol = scoping.get_reference(id.reference_id()).symbol_id()?;
    let nodes = semantic.nodes();
    let declaration = scoping.symbol_declaration(symbol);
    let mut at = Some(declaration);
    while let Some(node) = at {
        match nodes.kind(node) {
            AstKind::VariableDeclarator(_) => {
                let span = bytes(scoping.symbol_span(symbol));
                return sites
                    .handles
                    .iter()
                    .find(|h| h.binding == span)
                    .map(|h| Receiver::Local(h.name.clone()));
            }
            AstKind::ImportSpecifier(s) => {
                let AstKind::ImportDeclaration(import) = nodes.parent_kind(node) else {
                    return None;
                };
                return Some(Receiver::Imported {
                    specifier: import.source.value.to_string(),
                    name: s.imported.name().to_string(),
                });
            }
            AstKind::Program(_) => return None,
            _ => at = Some(nodes.parent_id(node)),
        }
        if at == Some(node) {
            return None;
        }
    }
    None
}

/// The `rows()` call a `.map` callback's first parameter `object` is an item of.
fn rows_of(semantic: &Semantic<'_>, object: &Expression<'_>, sites: &DataSites) -> Option<Bytes> {
    let Expression::Identifier(id) = object.get_inner_expression() else {
        return None;
    };
    let scoping = semantic.scoping();
    let symbol = scoping.get_reference(id.reference_id()).symbol_id()?;
    let nodes = semantic.nodes();
    let mut node = scoping.symbol_declaration(symbol);
    // Up to the parameter, its list, the callback and the `.map` call.
    loop {
        match nodes.kind(node) {
            AstKind::FormalParameter(_) => break,
            AstKind::Program(_) => return None,
            _ => node = nodes.parent_id(node),
        }
    }
    let param = node;
    let params = nodes.parent_id(param);
    let AstKind::FormalParameters(list) = nodes.kind(params) else {
        return None;
    };
    if list.items.first().map(|p| p.span) != Some(nodes.kind(param).span()) {
        return None;
    }
    let function = nodes.parent_id(params);
    let callback = nodes.kind(function).span();
    let AstKind::CallExpression(map) = nodes.parent_kind(function) else {
        return None;
    };
    let Expression::StaticMemberExpression(callee) = map.callee.get_inner_expression() else {
        return None;
    };
    if callee.property.name != "map" || map.arguments.first().map(GetSpan::span) != Some(callback) {
        return None;
    }
    let Expression::CallExpression(rows) = callee.object.get_inner_expression() else {
        return None;
    };
    sites
        .calls
        .iter()
        .find(|c| c.method == DataMethod::Rows && c.call == bytes(rows.span))
        .map(|c| c.call.clone())
}

/// The data sites of the module at `path` holding `source`; a source that does not parse has
/// none.
pub fn data_sites(path: &str, source: &str, components: &ProductComponents) -> DataSites {
    let mut sites = DataSites::default();
    // Every site names `data` or one of the methods; a module naming none is not parsed.
    if !["data", "cell", "table", "rows"]
        .iter()
        .any(|w| source.contains(w))
    {
        return sites;
    }
    let Ok(source_type) = SourceType::from_path(path) else {
        return sites;
    };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if parsed.fatal_error {
        return sites;
    }
    let program = allocator.alloc(parsed.program);
    let names = data_names(program, components);
    for statement in &program.body {
        declared(statement, &names, &mut sites);
    }
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let calls: Vec<&CallExpression<'_>> = semantic
        .nodes()
        .iter()
        .filter_map(|n| match n.kind() {
            AstKind::CallExpression(c) => Some(c),
            _ => None,
        })
        .collect();
    for call in &calls {
        if is_data_call(call, &names)
            && let Some(p) = arg(call, 0).and_then(string_arg)
        {
            let encoding = arg(call, 1)
                .and_then(options)
                .and_then(|o| o.get("encoding").and_then(|e| string_arg(e)))
                .map(|e| e.value);
            sites.paths.push((p.value, encoding));
        }
    }
    for call in &calls {
        let Expression::StaticMemberExpression(callee) = call.callee.get_inner_expression() else {
            continue;
        };
        let method = match callee.property.name.as_str() {
            "cell" => DataMethod::Cell,
            "table" => DataMethod::Table,
            "rows" => DataMethod::Rows,
            _ => continue,
        };
        let Some(receiver) = receiver(&semantic, &callee.object, &sites) else {
            continue;
        };
        let opts = arg(call, 1).and_then(options);
        let opt = |key: &str| {
            opts.as_ref()
                .and_then(|o| o.get(key))
                .and_then(|e| string_arg(e))
        };
        sites.calls.push(DataCall {
            receiver,
            method,
            call: bytes(call.span),
            reference: arg(call, 0).and_then(string_arg),
            format: opt("format"),
            divide: opts
                .as_ref()
                .and_then(|o| o.get("divide"))
                .and_then(|e| number(e)),
            header: opt("header"),
            key: opt("key"),
        });
    }
    for call in &calls {
        let Expression::StaticMemberExpression(callee) = call.callee.get_inner_expression() else {
            continue;
        };
        let method = match callee.property.name.as_str() {
            "text" => RowMethod::Text,
            "value" => RowMethod::Value,
            _ => continue,
        };
        let Some(rows) = rows_of(&semantic, &callee.object, &sites) else {
            continue;
        };
        let opts = arg(call, 1).and_then(options);
        sites.rows.push(RowCall {
            rows,
            method,
            call: bytes(call.span),
            column: arg(call, 0).and_then(string_arg),
            format: opts
                .as_ref()
                .and_then(|o| o.get("format"))
                .and_then(|e| string_arg(e)),
        });
    }
    sites
}
