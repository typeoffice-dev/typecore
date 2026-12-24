//! Where a value of an evaluated node was written and what editing it there changes, and the
//! props of a document's own component (`docs/design/agent-authoring.md`, 「원문 편집 질의」).

use std::collections::BTreeMap;
use std::ops::Range;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_author::{
    Form, Hop, PropType, ProvenanceKey, ValuePath, ValueStep, element_steps, position,
};
use typecore_author::{index, literal_of, offset, prop_types};
use typecore_doc::variants::Override;
use typecore_doc::{Files, ModuleText};
use typecore_registry::{Child, Node, Prop, Source};

use crate::source_index::SourceIndex;
use crate::{ProductLang, QueryError, StructureValue};

/// What editing a value where it was written changes, as a panel shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Chip {
    /// Written on the element itself, outside every function component it was built in
    /// below its page: a literal, or the prop's name alone (`<Box group>`), which has none to
    /// name.
    Set,
    /// Not written: the component's default or an inherited value.
    Default,
    /// Written at the call of the function component the element was built in: editing it
    /// changes this one call.
    ThisOnly,
    /// Written in the item of an array a `map` ran over: editing it changes this item.
    ListItem,
    /// Written inside a function component's definition, in a `const` several places read,
    /// or in a `map` callback outside its item, which every item the callback drew shows:
    /// editing it changes every one of `uses`.
    Shared { uses: usize },
    /// Computed: no literal to edit.
    Automatic,
    /// Computed from what the document holds, for the reason given: no literal to edit.
    Computed { reason: ComputedReason },
}

/// What a computed value was computed from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ComputedReason {
    /// The document's structure: a number or a reference's text that a structure component
    /// writes from it (`docs/design/deck-inputs.md`, 「덱 구조를 읽는 컴포넌트」).
    Structure,
}

/// How the literal is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LiteralForm {
    Quoted,
    JsxAttribute,
    Template,
    JsxText,
    Plain,
}

impl From<Form> for LiteralForm {
    fn from(f: Form) -> Self {
        match f {
            Form::Quoted => LiteralForm::Quoted,
            Form::JsxAttribute => LiteralForm::JsxAttribute,
            Form::Template => LiteralForm::Template,
            Form::JsxText => LiteralForm::JsxText,
            Form::Plain => LiteralForm::Plain,
        }
    }
}

/// Where a value came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ValueSource {
    pub chip: Chip,
    /// The literal's range, when the value was written as one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<Source>,
    /// The literal's byte range in `written`'s file, as [`literal_of`] finds it: a string with
    /// its quotes, a template literal with its backticks, a JSX text as it stands between its
    /// tags; a variant file's entry, the range of the literal it replaced.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Range<usize>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<LiteralForm>,
    /// The variant file and key the value came from, in a variant build that replaced the
    /// literal (`docs/design/deck-inputs.md`, 「빌드」).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<VariantValue>,
}

/// A variant file's entry a value came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct VariantValue {
    /// The variant file's path in the document folder.
    pub file: String,
    /// The entry's provenance key.
    pub key: String,
}

/// Whether the node has a value at `path`: a prop leaf or a text child.
fn has_value(node: &Node, path: &[String]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return false;
    };
    if first == "children" {
        return rest
            .first()
            .and_then(|i| i.parse::<usize>().ok())
            .is_some_and(|i| matches!(node.children.get(i), Some(Child::Text(_))));
    }
    let mut at = node.props.get(first);
    for key in rest {
        at = match at {
            Some(Prop::Object(m)) => m.get(key),
            Some(Prop::List(l)) => key.parse::<usize>().ok().and_then(|i| l.get(i)),
            _ => None,
        };
    }
    at.is_some()
}

/// Whether the element `node` was written as gives the prop at `path` by its name alone
/// (`<Box group>`), which is `true`.
fn written_bare(
    product: &dyn ProductLang,
    files: &dyn ModuleText,
    node: &Node,
    path: &[String],
) -> bool {
    let ([prop], Some(at)) = (path, &node.source) else {
        return false;
    };
    if node.props.get(prop) != Some(&Prop::Bool(true)) {
        return false;
    }
    let Some(text) = files.text(&at.file) else {
        return false;
    };
    let Ok(index) = index(&at.file, &text, product.author()) else {
        return false;
    };
    offset(&text, at.line, at.column)
        .and_then(|start| index.element_starting_at(start))
        .and_then(|element| index.elements[element].ranges.attribute(prop))
        .is_some_and(|attribute| attribute.value.is_none())
}

/// Where the value at `path` (the prop's name, then object keys and list indexes, or
/// `children` and a text child's index) of the node at element path `element` was written,
/// and the chip that says what editing it there changes.
pub fn value_source(
    product: &'static dyn ProductLang,
    files: &dyn ModuleText,
    tree: &Node,
    element: &str,
    path: &[String],
) -> Result<ValueSource, QueryError> {
    SourceIndex::new(product).value_source(files, tree, element, path)
}

/// [`value_source`] of a tree a variant build evaluated, given the values and translations it
/// applied by module ([`VariantEvaluated::overrides`](typecore_doc::variants::VariantEvaluated)): a
/// value whose literal one of them replaced names the variant file and key beside the literal.
pub fn value_source_in(
    product: &'static dyn ProductLang,
    files: &dyn ModuleText,
    tree: &Node,
    element: &str,
    path: &[String],
    overrides: &BTreeMap<String, Vec<Override>>,
) -> Result<ValueSource, QueryError> {
    SourceIndex::new(product).value_source_in(files, tree, element, path, overrides)
}

impl SourceIndex {
    /// [`value_source`] read through the index: the element found by the piece of the tree
    /// it stands in, the uses of a function component and of a binding counted from the
    /// index's parts, filled on first need and kept between edits.
    pub fn value_source(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
        element: &str,
        path: &[String],
    ) -> Result<ValueSource, QueryError> {
        self.value_source_in(files, tree, element, path, &BTreeMap::new())
    }

    /// [`value_source_in`] read through the index.
    pub fn value_source_in(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
        element: &str,
        path: &[String],
        overrides: &BTreeMap<String, Vec<Override>>,
    ) -> Result<ValueSource, QueryError> {
        let (node, page) =
            self.locate(files, tree, element)
                .ok_or_else(|| QueryError::NoElement {
                    element: element.to_string(),
                })?;
        let node: &Node = &node;
        let answer = |chip| ValueSource {
            chip,
            written: None,
            range: None,
            form: None,
            variant: None,
        };
        if let Some(found) = self.structure_value(files, tree, node, path, overrides)? {
            return Ok(found);
        }
        if !has_value(node, path) {
            return Ok(answer(Chip::Default));
        }
        if let Some(given) = variant_given(self.product, files, node, path, overrides) {
            return Ok(given);
        }
        let read = |p: &str| files.text(p);
        let site = literal_of(node, &path.join("."), read, self.product.author().library).map_err(
            |ds| QueryError::Edit {
                message: ds.first().map(ToString::to_string).unwrap_or_default(),
            },
        )?;
        if site.is_none() && !written_bare(self.product, files, node, path) {
            return Ok(answer(Chip::Automatic));
        }
        // A literal of a library design module is the design's default, no document source.
        let library = self.product.author().library;
        if site
            .as_ref()
            .is_some_and(|site| library.design_module(&site.file).is_some())
        {
            return Ok(answer(Chip::Default));
        }
        let frame = site.as_ref().map_or(0, |site| site.frame);
        let hops: &[Hop] = site.as_ref().map_or(&[], |site| site.hops.as_slice());
        let reads = match hops.last() {
            Some(Hop::Binding { file, range }) => self.binding_uses(files, file, range.start),
            _ => 1,
        };
        let written = WrittenAt {
            frame,
            hops,
            home: 0,
            // The element (frame 0) or the call (frame `n`, the call `call_stack[n - 1]`) the
            // literal reached the node through is written in a `map` callback.
            in_callback: node
                .map_items
                .get(frame)
                .is_some_and(|items| !items.is_empty()),
            reads,
            makes: 1,
        };
        let chip = self.chip_of(files, tree, node, page, &written);
        let Some(site) = site else {
            return Ok(answer(chip));
        };
        let text = read(&site.file).unwrap_or_default();
        let text = &*text;
        let (line, column) = position(text, site.range.start);
        let (end_line, end_column) = position(text, site.range.end);
        let variant = overrides.get(&site.file).and_then(|applied| {
            applied
                .iter()
                .find(|o| o.range.start <= site.range.start && site.range.end <= o.range.end)
                .map(|o| VariantValue {
                    file: o.file.clone(),
                    key: o.key.clone(),
                })
        });
        Ok(ValueSource {
            chip,
            written: Some(Source {
                file: site.file,
                line,
                column,
                end_line,
                end_column,
            }),
            range: Some(site.range),
            form: Some(site.form.into()),
            variant,
        })
    }

    /// What editing a literal `node` took changes, for where it is written: `page` is how
    /// many calls the page that holds the node was built through.
    pub(crate) fn chip_of(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
        node: &Node,
        page: usize,
        at: &WrittenAt<'_>,
    ) -> Chip {
        // The calls the node's page was built through (a page module's own component) are
        // outside: a literal inside a function component the node was built in below its page
        // is shared by every run of that component.
        let inside = node.call_stack.len() - page.min(node.call_stack.len());
        let runs = (at.frame < inside)
            .then(|| self.function_uses(files, tree, &node.call_stack[at.frame]));
        let in_map = at.hops.iter().any(|h| matches!(h, Hop::MapItem { .. }));
        // The literal took no item on its way: every item the callback drew shows it.
        let template = !in_map && at.in_callback;
        let makes = at.makes.max(1);
        match (runs, at.reads) {
            // A literal in a function component's definition is drawn by every run of it, and
            // by every item of a `map` the definition writes it in.
            (Some(_), _) if template => Chip::Shared {
                uses: self
                    .copies_in_runs(files, tree, node, at.frame)
                    .div_ceil(makes),
            },
            (Some(uses), _) => Chip::Shared { uses },
            (None, _) if in_map => Chip::ListItem,
            (None, uses) if uses > 1 => Chip::Shared { uses },
            (None, _) => match template
                .then(|| self.copies(files, tree, node).div_ceil(makes))
                .filter(|uses| *uses > 1)
            {
                Some(uses) => Chip::Shared { uses },
                None if at.frame == at.home => Chip::Set,
                None => Chip::ThisOnly,
            },
        }
    }
}

/// Where a literal a node took is written, for the chip that says what editing it changes.
pub(crate) struct WrittenAt<'a> {
    /// The call site it is written at, as `LiteralSite::frame` counts them.
    pub frame: usize,
    /// What it went through on its way to the node.
    pub hops: &'a [Hop],
    /// The call site that counts as the node's own: written there, it is set at the node.
    pub home: usize,
    /// Whether it is written in a `map` callback other than one that runs over it.
    pub in_callback: bool,
    /// How many places read the binding it was read from last; 1 when read from none.
    pub reads: usize,
    /// How many nodes one reading of it makes.
    pub makes: usize,
}

/// The value at `path` of `node` where a variant file's entry wrote it on the element itself:
/// the entry whose key is the element's key with `path` (a text child's, its paragraph's
/// `$text`), written where the source holds the literal it replaced.
fn variant_given(
    product: &dyn ProductLang,
    files: &dyn ModuleText,
    node: &Node,
    path: &[String],
    overrides: &BTreeMap<String, Vec<Override>>,
) -> Option<ValueSource> {
    let at = node.source.as_ref()?;
    let applied = overrides.get(&at.file)?;
    let text = files.text(&at.file)?;
    let text = &*text;
    let index = index(&at.file, text, product.author()).ok()?;
    let start = offset(text, at.line, at.column)?;
    let element = index.element_starting_at(start)?;
    let (declaration, steps) = element_steps(&index, element)?;
    let value = match path.first().map(String::as_str) {
        Some("children") => ValuePath::Text,
        _ => ValuePath::Path(
            path.iter()
                .map(|p| match p.parse::<usize>() {
                    Ok(i) => ValueStep::Index(i),
                    Err(_) => ValueStep::Name(p.clone()),
                })
                .collect(),
        ),
    };
    let key = ProvenanceKey {
        module: at.file.clone(),
        declaration,
        steps,
        value,
    }
    .to_string();
    let o = applied.iter().find(|o| o.key == key)?;
    let (line, column) = position(text, o.range.start);
    let (end_line, end_column) = position(text, o.range.end);
    Some(ValueSource {
        chip: Chip::Set,
        written: Some(Source {
            file: at.file.clone(),
            line,
            column,
            end_line,
            end_column,
        }),
        range: Some(o.range.clone()),
        form: None,
        variant: Some(VariantValue {
            file: o.file.clone(),
            key,
        }),
    })
}

impl SourceIndex {
    /// The source of a value one of the product's structure components writes from the
    /// document's structure ([`ProductLang::structure_value`]); `None` for any other value.
    fn structure_value(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
        node: &Node,
        path: &[String],
        overrides: &BTreeMap<String, Vec<Override>>,
    ) -> Result<Option<ValueSource>, QueryError> {
        let answer = |chip| ValueSource {
            chip,
            written: None,
            range: None,
            form: None,
            variant: None,
        };
        Ok(match self.product.structure_value(tree, node, path) {
            None => None,
            Some(StructureValue::Computed) => Some(answer(Chip::Computed {
                reason: ComputedReason::Structure,
            })),
            Some(StructureValue::Unwritten) => Some(answer(Chip::Default)),
            Some(StructureValue::At { element, path }) => {
                Some(self.value_source_in(files, tree, &element, &path, overrides)?)
            }
        })
    }
}

/// The props of the function component `component` of the document module `file`, read from
/// the TypeScript annotation of its parameter and the defaults its pattern gives.
pub fn component_props(
    product: &dyn ProductLang,
    files: &Files,
    file: &str,
    component: &str,
) -> Result<Vec<PropType>, QueryError> {
    let text = crate::ast::text(product, files, file)?;
    prop_types(file, text, component, product.author().components)
        .map_err(|e| QueryError::Edit { message: e.0 })?
        .ok_or_else(|| QueryError::UnknownComponent {
            name: component.to_string(),
            nearest: Vec::new(),
        })
}
