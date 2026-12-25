//! Edits stated by element and prop (`AstEdit`), lowered to source edits through the source
//! ranges of the element they name (`docs/design/agent-authoring.md`, 「편집 검사」), and
//! edits stated by what they do to the document's code, lowered through the patches
//! `typecore_author::edit` and the provenance of the evaluated tree give.

mod expand;
pub mod ops;
#[cfg(any(test, feature = "test-support"))]
pub mod support;

use std::ops::Range;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_author::edit::{
    VariableKind, import_name, is_attribute_name, is_component_name, jsx_attribute,
    relative_specifier,
};
pub(crate) use typecore_author::edit::{literal_text, value_text};
use typecore_author::{ElementRanges, element_at, position, resolve_import};
use typecore_doc::Files;
use typecore_registry::diagnostic::wrap_edits;
use typecore_registry::profile::is_marked;
use typecore_registry::{Child, Node, Source, SourceEdit};

use crate::{ProductLang, QueryError};

/// The JSX element an edit names: by its element path in the evaluated tree (as a
/// diagnostic's `element.path` gives it), or by where its JSX element starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Target {
    Path {
        /// The element path, as a diagnostic gives it.
        element: String,
    },
    At {
        file: String,
        line: u32,
        column: u32,
    },
}

/// An edit stated by element and prop rather than by source range. Values are TSX
/// expressions as they are written in a prop (`"2cm"`, `{ scheme: "accent1" }`, `12`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum AstEdit {
    /// Gives the element the prop with the value, replacing the value it has.
    SetProp {
        target: Target,
        prop: String,
        value: String,
    },
    /// Takes the prop off the element.
    RemoveProp {
        target: Target,
        prop: String,
    },
    /// Writes the prop under another name, its value as it is.
    RenameProp {
        target: Target,
        from: String,
        to: String,
    },
    /// Replaces the value at `path` under a prop: the prop's name, then the keys of the
    /// object literals and the indexes of the array literals inside its value.
    SetValue {
        target: Target,
        path: Vec<String>,
        value: String,
    },
    /// Wraps the element in `<wrapper>`.
    Wrap {
        target: Target,
        wrapper: String,
    },
    /// Replaces the whole element with TSX, importing the components it names that the module
    /// does not bind.
    Replace {
        target: Target,
        tsx: String,
    },
    /// Takes the element out.
    Remove {
        target: Target,
    },
    /// Writes the element's tag as `to`, in its opening and closing tags, and imports `to`
    /// where the module does not yet, from the product's library package for a library
    /// contract's tag and from its components package otherwise: an alias tag becomes its
    /// component's tag, a call another component's (`docs/design/component-model.md`,
    /// 「바꾸기」).
    RenameTag {
        target: Target,
        to: String,
    },
    /// Adds TSX as the element's last child, importing the components it names that the
    /// module does not bind.
    Append {
        target: Target,
        tsx: String,
    },
    /// Puts TSX among the element's children at `index`, counting the children the JSX
    /// runtime receives (last when none), importing the components it names that the module
    /// does not bind.
    Insert {
        target: Target,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
        tsx: String,
    },
    /// Moves the element to `index` of the children of `to`, counted once it is taken out;
    /// last when none.
    Move {
        target: Target,
        to: Target,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
    /// Puts `value` in the array at `index`, or with no value a copy of the element at
    /// `index` right after it.
    ArrayAdd {
        array: ArrayTarget,
        index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
    },
    /// Takes the element at `index` out of the array.
    ArrayRemove {
        array: ArrayTarget,
        index: usize,
    },
    /// Moves the array element at `from` to `to`, its index once moved.
    ArrayMove {
        array: ArrayTarget,
        from: usize,
        to: usize,
    },
    /// Makes the literal a value at `path` of the element was written as, inside a function
    /// component it was built in, a new prop `name` of that component, defaulting to the
    /// literal; the call gives `name` the `value` (the literal when none).
    ExtractProp {
        target: Target,
        path: Vec<String>,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
    },
    /// Makes each of `props` a new prop as [`AstEdit::ExtractProp`] does, all in one change:
    /// the props of one function component are added to its parameters in one place, and
    /// those one call gives to that call in one place.
    ExtractProps {
        props: Vec<PropExtraction>,
    },
    /// Replaces the reference written at the element for the value at `path` with the
    /// literal it reads, or with `value`.
    InlineReference {
        target: Target,
        path: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
    },
    /// Replaces a call of a function component with the JSX it evaluated to. A path names
    /// the innermost call its element was built in.
    Expand {
        call: Target,
    },
    /// Makes a function component named `name` of the sibling elements `targets`, in their
    /// module, with each of `params` a parameter, and puts a call of it in their place.
    MakeComponent {
        targets: Vec<Target>,
        name: String,
        #[serde(default)]
        params: Vec<ParamValue>,
    },
    /// Renames the binding named at the position, with its uses across the document.
    Rename {
        file: String,
        line: u32,
        column: u32,
        to: String,
    },
    /// Creates the document variable `name` in the document's variables module, with its
    /// `@variable` comment: `label`, `kind`, and for a date its `format` and `date`, from
    /// which its value is written. A text or number variable takes `value`, a string or
    /// number literal (the literal of the first use when none). A document whose config names no
    /// variables module gets `module` (`variables.ts` when none) and the config key naming
    /// it. Each use's literal is pointed at the variable.
    CreateVariable {
        name: String,
        label: String,
        kind: VariableKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        date: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        module: Option<String>,
        #[serde(default)]
        uses: Vec<ValueRef>,
    },
    /// Rewrites the document variable `name`: its display name, its value (text and number),
    /// or the date and format a date variable writes its value from.
    SetVariable {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        date: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
    },
    UseVariable {
        name: String,
        uses: Vec<ValueRef>,
    },
    /// Replaces the literal written from `line:column` to `end_line:end_column` of `file`
    /// with `value`, a TSX expression, written as the literal is: a JSX text takes a plain
    /// string's text (an expression in braces otherwise) and keeps its whitespace, an
    /// attribute string takes a value that is no plain string in braces.
    SetLiteral {
        file: String,
        line: u32,
        column: u32,
        end_line: u32,
        end_column: u32,
        value: String,
    },
    /// Pins library contracts (key the component, `KpiTile`) and designs (key the component
    /// and design, `KpiTile/headline`) to versions in the configuration's `library`. The
    /// configuration is created when the document has none; a team component's pin keeps its team.
    SetLibraryPins {
        pins: Vec<LibraryPin>,
    },
}

/// One pin of the configuration's `library`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LibraryPin {
    pub key: String,
    pub version: u32,
}

/// A value of an element: the prop's name, then the keys of objects and indexes of lists
/// (or `children` and the index of a text child), followed to the literal it was written
/// as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ValueRef {
    pub target: Target,
    pub path: Vec<String>,
}

/// A literal [`AstEdit::ExtractProps`] makes a new prop: the value at `path` of the element,
/// the prop's `name`, and what the call gives it (the literal when none).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PropExtraction {
    pub target: Target,
    pub path: Vec<String>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// A value of the selected elements made a parameter of a new component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ParamValue {
    /// The element and the value, as written in it.
    pub target: Target,
    pub path: Vec<String>,
    /// The parameter's name.
    pub name: String,
    /// The name a panel shows for it, written as its doc comment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// The array literal an array edit names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ArrayTarget {
    /// The array the `map` callback around the element ran over: at `site` (0 around the
    /// element, `n` around the call `call_stack[n - 1]`), or the innermost when none.
    Map {
        element: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        site: Option<usize>,
    },
    /// The array literal written for a prop of an element: the prop's name, then keys and
    /// indexes; followed through bindings and props when the element is named by its path.
    Prop { target: Target, path: Vec<String> },
    /// The array literal starting at a source position.
    At {
        file: String,
        line: u32,
        column: u32,
    },
}

impl AstEdit {
    /// The element an edit of an element and its props names.
    fn element(&self) -> Option<&Target> {
        match self {
            AstEdit::SetProp { target, .. }
            | AstEdit::RemoveProp { target, .. }
            | AstEdit::RenameProp { target, .. }
            | AstEdit::SetValue { target, .. }
            | AstEdit::Wrap { target, .. }
            | AstEdit::Replace { target, .. }
            | AstEdit::Remove { target }
            | AstEdit::RenameTag { target, .. }
            | AstEdit::Append { target, .. } => Some(target),
            _ => None,
        }
    }

    /// Refuses a name the edit would write into the source as it stands where the grammar has
    /// no such name: a name can come from a file others wrote, the changes of a team component
    /// among them, and what is no name would be written as code. The edits
    /// [`ops::lower`] lowers check the names they write there.
    fn check_names(&self) -> Result<(), QueryError> {
        match self {
            AstEdit::SetProp { prop: name, .. } | AstEdit::RenameProp { to: name, .. }
                if !is_attribute_name(name) =>
            {
                Err(QueryError::edit(format!("{name:?} is no name of a prop")))
            }
            AstEdit::Wrap { wrapper: name, .. } | AstEdit::RenameTag { to: name, .. }
                if !is_component_name(name) =>
            {
                Err(QueryError::edit(format!(
                    "{name:?} is no name of a component"
                )))
            }
            _ => Ok(()),
        }
    }
}

/// The node at `path` (its text form) in `tree`. A node's path starts with its parent's, so an
/// element `path` does not lead through is passed over with all it holds: a lookup reads the
/// siblings along the way, whatever else the document holds.
pub fn node_at<'n>(tree: &'n Node, path: &str) -> Option<&'n Node> {
    let own = tree.path.to_string();
    if own == path {
        return Some(tree);
    }
    let leads_here = |rest: &str| rest.starts_with('/');
    if !own.is_empty() && !path.strip_prefix(own.as_str()).is_some_and(leads_here) {
        return None;
    }
    tree.children.iter().find_map(|c| match c {
        Child::Node(n) => node_at(n, path),
        _ => None,
    })
}

/// The source text of a document file.
pub fn text<'f>(
    product: &dyn ProductLang,
    files: &'f Files,
    file: &str,
) -> Result<&'f str, QueryError> {
    // An element a library tree design drew is written in the design's module, which no
    // edit changes: the call's props are what an edit writes.
    if product.author().library.design_module(file).is_some() {
        return Err(QueryError::edit(format!(
            "{file} is a library design, which is no document source: edit the props of its call"
        )));
    }
    let bytes = files
        .get(file)
        .ok_or_else(|| QueryError::edit(format!("{file}: no such file in the document")))?;
    std::str::from_utf8(bytes).map_err(|_| QueryError::edit(format!("{file}: not UTF-8")))
}

/// Where the element `target` names starts, and its source ranges.
pub fn resolve(
    product: &dyn ProductLang,
    files: &Files,
    tree: Option<&Node>,
    target: &Target,
) -> Result<(Source, ElementRanges), QueryError> {
    let at = match target {
        Target::Path { element } => {
            let node = tree
                .and_then(|t| node_at(t, element))
                .ok_or_else(|| QueryError::edit(format!("no element is at {element}")))?;
            node.source
                .clone()
                .ok_or_else(|| QueryError::edit(format!("{element} was written in no source")))?
        }
        Target::At { file, line, column } => Source {
            file: file.clone(),
            line: *line,
            column: *column,
            end_line: *line,
            end_column: *column,
        },
    };
    let source = text(product, files, &at.file)?;
    let ranges = element_at(&at.file, source, &at)
        .map_err(|ds| {
            QueryError::edit(
                ds.iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; "),
            )
        })?
        .ok_or_else(|| QueryError::edit(format!("no JSX element starts at {at}")))?;
    Ok((at, ranges))
}

/// The source edit that makes `range` of `file` (whose text is `source`) `text`.
pub fn source_edit(file: &str, source: &str, range: Range<usize>, text: String) -> SourceEdit {
    let (line, column) = position(source, range.start);
    let (end_line, end_column) = position(source, range.end);
    SourceEdit {
        file: file.to_string(),
        line,
        column,
        end_line,
        end_column,
        text,
        create: false,
        delete: false,
    }
}

/// The range an attribute takes with the whitespace before it, so taking it out leaves
/// the tag as it would have been written without it.
pub fn with_leading_space(source: &str, range: &Range<usize>) -> Range<usize> {
    let start = source[..range.start].trim_end_matches([' ', '\t']).len();
    let start = if start < range.start {
        start
    } else {
        range.start
    };
    start..range.end
}

/// `edits` as source edits against `files`, the elements they name found in `tree` (the
/// document's evaluated tree) or at their source positions.
pub fn lower(
    product: &dyn ProductLang,
    files: &Files,
    tree: Option<&Node>,
    edits: &[AstEdit],
) -> Result<Vec<SourceEdit>, QueryError> {
    let mut out = Vec::new();
    // The pins of a request are written together, as the one patch of the configuration.
    let pins: Vec<LibraryPin> = edits
        .iter()
        .filter_map(|e| match e {
            AstEdit::SetLibraryPins { pins } => Some(pins.iter().cloned()),
            _ => None,
        })
        .flatten()
        .collect();
    let mut pins_lowered = pins.is_empty();
    if !pins_lowered {
        let together = AstEdit::SetLibraryPins { pins };
        out.extend(ops::lower(product, files, tree, &together)?);
        pins_lowered = true;
    }
    for edit in edits {
        if pins_lowered && matches!(edit, AstEdit::SetLibraryPins { .. }) {
            continue;
        }
        let Some(target) = edit.element() else {
            if let AstEdit::Insert { target, index, tsx } = edit {
                let (at, _) = resolve(product, files, tree, target)?;
                let tsx = product.designed(tsx);
                out.extend(tag_imports(
                    product,
                    &at.file,
                    text(product, files, &at.file)?,
                    &tsx,
                )?);
                let insert = AstEdit::Insert {
                    target: target.clone(),
                    index: *index,
                    tsx,
                };
                out.extend(ops::lower(product, files, tree, &insert)?);
                continue;
            }
            out.extend(ops::lower(product, files, tree, edit)?);
            continue;
        };
        edit.check_names()?;
        let (at, ranges) = resolve(product, files, tree, target)?;
        let source = text(product, files, &at.file)?;
        let file = at.file.as_str();
        let missing =
            |prop: &str| QueryError::edit(format!("{}: <{}> has no prop {prop}", at, ranges.name));
        match edit {
            AstEdit::SetProp { prop, value, .. } => match ranges.attribute(prop) {
                Some(a) => out.push(source_edit(
                    file,
                    source,
                    a.range.clone(),
                    jsx_attribute(prop, value),
                )),
                None => out.push(source_edit(
                    file,
                    source,
                    ranges.name_range.end..ranges.name_range.end,
                    format!(" {}", jsx_attribute(prop, value)),
                )),
            },
            AstEdit::RemoveProp { prop, .. } => {
                let a = ranges.attribute(prop).ok_or_else(|| missing(prop))?;
                out.push(source_edit(
                    file,
                    source,
                    with_leading_space(source, &a.range),
                    String::new(),
                ));
            }
            AstEdit::RenameProp { from, to, .. } => {
                let a = ranges.attribute(from).ok_or_else(|| missing(from))?;
                out.push(source_edit(
                    file,
                    source,
                    a.range.start..a.range.start + from.len(),
                    to.clone(),
                ));
            }
            AstEdit::SetValue { path, value, .. } => {
                let names: Vec<&str> = path.iter().map(String::as_str).collect();
                let found = ranges.value_at(&names).ok_or_else(|| {
                    QueryError::edit(format!(
                        "{at}: <{}> has no value written at {}",
                        ranges.name,
                        path.join(".")
                    ))
                })?;
                let range = found.range();
                out.push(source_edit(
                    file,
                    source,
                    range.clone(),
                    value_text(source, &range, value),
                ));
            }
            AstEdit::Wrap { wrapper, .. } => {
                let (line, column) = position(source, ranges.range.start);
                let (end_line, end_column) = position(source, ranges.range.end);
                let whole = Source {
                    file: file.to_string(),
                    line,
                    column,
                    end_line,
                    end_column,
                };
                out.extend(wrap_edits(&whole, wrapper).unwrap_or_default());
            }
            AstEdit::Replace { tsx, .. } => {
                let tsx = product.designed(tsx);
                out.extend(tag_imports(product, file, source, &tsx)?);
                out.push(source_edit(file, source, ranges.range.clone(), tsx))
            }
            AstEdit::Remove { .. } => out.push(source_edit(
                file,
                source,
                ranges.range.clone(),
                String::new(),
            )),
            AstEdit::RenameTag { to, .. } => {
                out.push(source_edit(
                    file,
                    source,
                    ranges.name_range.clone(),
                    to.clone(),
                ));
                // The closing tag, `</Name>`, ends the element.
                if ranges.children.is_some() {
                    let end = ranges.range.end - 1;
                    let start = end - ranges.name.len();
                    if source.get(start..end) != Some(ranges.name.as_str()) {
                        return Err(QueryError::edit(format!(
                            "{at}: <{}> has no closing tag of its name",
                            ranges.name
                        )));
                    }
                    out.push(source_edit(file, source, start..end, to.clone()));
                }
                out.extend(renamed_import(product, files, file, source, to)?);
            }
            AstEdit::Append { tsx, .. } => {
                let tsx = &product.designed(tsx);
                out.extend(tag_imports(product, file, source, tsx)?);
                match &ranges.children {
                    Some(children) => out.push(source_edit(
                        file,
                        source,
                        children.end..children.end,
                        tsx.clone(),
                    )),
                    None => {
                        // A self-closing element: `<X a/>` becomes `<X a>tsx</X>`.
                        let close = source[..ranges.range.end]
                            .rfind("/>")
                            .filter(|at| *at >= ranges.name_range.end)
                            .ok_or_else(|| {
                                QueryError::edit(format!("{at}: <{}> does not close", ranges.name))
                            })?;
                        out.push(source_edit(
                            file,
                            source,
                            close..ranges.range.end,
                            format!(">{tsx}</{}>", ranges.name),
                        ));
                    }
                }
            }
            AstEdit::Insert { .. }
            | AstEdit::Move { .. }
            | AstEdit::ArrayAdd { .. }
            | AstEdit::ArrayRemove { .. }
            | AstEdit::ArrayMove { .. }
            | AstEdit::ExtractProp { .. }
            | AstEdit::ExtractProps { .. }
            | AstEdit::InlineReference { .. }
            | AstEdit::Expand { .. }
            | AstEdit::MakeComponent { .. }
            | AstEdit::Rename { .. }
            | AstEdit::CreateVariable { .. }
            | AstEdit::SetVariable { .. }
            | AstEdit::UseVariable { .. }
            | AstEdit::SetLiteral { .. }
            | AstEdit::SetLibraryPins { .. } => out.extend(ops::lower(product, files, tree, edit)?),
        }
    }
    // Two edits of one module that each import the same name write one import.
    let mut seen = Vec::new();
    out.retain(|e| {
        let fresh = !seen.contains(e);
        if fresh {
            seen.push(e.clone());
        }
        fresh
    });
    Ok(out)
}

/// The import the module `file` needs for the tag `tag`, which one of its elements takes; none
/// for a tag the module imports already. A tag of the document's own component comes from the
/// document's module that exports it. The components package exports the library's tags too, so
/// an import of either package serves; a tag the module lacks comes from the one that declares
/// it.
fn renamed_import(
    product: &dyn ProductLang,
    files: &Files,
    file: &str,
    source: &str,
    tag: &str,
) -> Result<Option<SourceEdit>, QueryError> {
    let import = if let Some(module) = product.document_tag(files, tag) {
        let exports = |s: &str| {
            resolve_import(file, s, |c| files.contains_key(c)).as_deref() == Some(module.as_str())
        };
        import_name(
            file,
            source,
            tag,
            &relative_specifier(file, &module),
            &exports,
        )
    } else {
        let components = product.author().components;
        let (runtime, library) = (components.package, components.library);
        let specifier = match library {
            Some(library) if product.library_tag(tag) => library,
            _ => runtime,
        };
        import_name(file, source, tag, specifier, &|s| {
            Some(s) == library || s == runtime
        })
    };
    let import = import.map_err(|e| QueryError::edit(e.to_string()))?;
    Ok(import.map(|p| source_edit(&p.file, source, p.range, p.text)))
}

/// The imports the module `file` needs for the components the JSX `tsx` (of an `Append`, an
/// `Insert` or a `Replace`) opens that it does not bind: a library contract's tag from the
/// library package, any other registered component from its entry point, the one a
/// module in the file's own numbers takes where the module holds the import marker. A name
/// bound from any entry point of its component is bound.
///
/// # Errors
///
/// A module that does not parse.
pub fn tag_imports(
    product: &dyn ProductLang,
    file: &str,
    source: &str,
    tsx: &str,
) -> Result<Vec<SourceEdit>, QueryError> {
    let components = product.author().components;
    let (runtime, library) = (components.package, components.library);
    let file_units = is_marked(source);
    let mut names: Vec<&str> = Vec::new();
    let mut quoted = false;
    let mut at = 0;
    while let Some(c) = tsx[at..].chars().next() {
        let next = at + c.len_utf8();
        if c == '"' {
            quoted = !quoted;
        } else if c == '\\' && quoted {
            at = next + tsx[next..].chars().next().map_or(0, char::len_utf8);
            continue;
        } else if c == '<' && !quoted && tsx[next..].starts_with(|c: char| c.is_ascii_uppercase()) {
            let end = tsx[next..]
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .map_or(tsx.len(), |e| next + e);
            let name = &tsx[next..end];
            if !names.contains(&name) {
                names.push(name);
            }
        }
        at = next;
    }
    let mut out = Vec::new();
    for name in names {
        let specifier = match library {
            Some(library) if product.library_tag(name) => library.to_string(),
            _ => match product.entry_point(name, file_units) {
                Some(entry) => entry,
                None => continue,
            },
        };
        let entries = [
            product.entry_point(name, true),
            product.entry_point(name, false),
        ];
        let import = import_name(file, source, name, &specifier, &|s| {
            Some(s) == library || s == runtime || entries.iter().flatten().any(|e| e == s)
        })
        .map_err(|e| QueryError::edit(e.to_string()))?;
        if let Some(p) = import {
            out.push(source_edit(&p.file, source, p.range, p.text));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::*;

    /// `tree` and every node under it, in document order.
    fn all<'n>(tree: &'n Node, out: &mut Vec<&'n Node>) {
        out.push(tree);
        for child in tree.children.iter() {
            if let Child::Node(n) = child {
                all(n, out);
            }
        }
    }

    #[test]
    fn every_element_is_found_by_its_path() {
        let page = |key: &str, boxes: usize| {
            (0..boxes).fold(Node::new("Page").keyed(key), |page, _| {
                page.child(Node::new("Box").child(Node::new("Text")))
            })
        };
        // Keys that hold what a path is written with, and indexes that start alike.
        let mut tree = ["a", "a/Box[0]", "a\"]/Box[0]", "ab"]
            .iter()
            .fold(Node::new("Deck"), |deck, key| deck.child(page(key, 2)))
            .child(page("many", 12));
        tree.assign_paths_reusing();
        let mut nodes = Vec::new();
        all(&tree, &mut nodes);
        assert_eq!(nodes.len(), 1 + 5 + 2 * (4 * 2 + 12));
        for node in &nodes {
            let found = node_at(&tree, &node.path.to_string());
            assert!(found.is_some_and(|n| ptr::eq(n, *node)), "{}", node.path);
        }
        assert!(node_at(&tree, "Deck[0]/Page[\"c\"]").is_none());
        assert!(node_at(&tree, "Deck[0]/Page[\"many\"]/Box[12]").is_none());
        // What a call draws stands at the call's own path, around what the call was handed.
        let call = node_at(&tree, "Deck[0]/Page[\"ab\"]/Box[1]").expect("the box");
        let mut drawn = Node::new("Group").child(call.clone());
        drawn.path = call.path.clone();
        let text = format!("{}/Text[0]", call.path);
        assert_eq!(
            node_at(&drawn, &text).map(|n| n.component.as_str()),
            Some("Text")
        );
    }
}
