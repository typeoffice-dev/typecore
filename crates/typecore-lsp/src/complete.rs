//! Completion and the product's children request (`allowedChildren` under its method prefix;
//! `docs/design/agent-authoring.md`, language server, features): the components a parent takes
//! at a child position, and the values a document gives a prop (the product's own values, keys,
//! theme colors and fonts). Prop names, enumerations and units are tsserver's.

use std::sync::Arc;

use lsp_server::ErrorCode;
use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionList, CompletionParams, CompletionResponse,
    CompletionTextEdit, InsertTextFormat, TextDocumentPositionParams, TextEdit,
};
use lsp_types::{Position, Range};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_author::{Literal, StructureIndex, Tag, Value, index, resolve_import};

use super::{Deck, Server, invalid};
use super::{LspProduct, TagSnippet};
use crate::{LineIndex, lsp_words};
use typecore_model::language::Language;

/// The children a position takes (the product's `allowedChildren` request).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChildrenAt {
    /// The component the children go to; none where the parent is not followed.
    pub parent: Option<String>,
    /// The components it takes there, in completion order.
    pub children: Vec<ChildOption>,
    /// Whether it takes text.
    pub text: bool,
    /// Why there is no list: no element holds the position, the position is a prop value,
    /// or the parent's tag is not followed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// A component a position takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChildOption {
    pub name: String,
    /// `authoring`, `primitive` or `preserved`.
    pub tier: String,
    /// How many more the parent takes, where a slot bounds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining: Option<u32>,
}

/// The index a completion reads: the text with the tag being typed blanked out, so a
/// half-written `<Sh` still parses; the open file's own index otherwise.
fn index_for<P: LspProduct>(
    deck: &mut Deck<P>,
    path: &str,
    offset: usize,
) -> Option<(Arc<StructureIndex>, String)> {
    let text = deck.text(path)?.into_owned();
    let start = typed_tag(&text, offset).map(|(s, _)| s);
    if let Some(start) = start {
        let mut blank = text.clone();
        blank.replace_range(start..offset, &" ".repeat(offset - start));
        if let Ok(i) = index(path, &blank, deck.lang.author()) {
            return Some((Arc::new(i), text));
        }
    }
    deck.index(path).map(|i| (i, text))
}

/// The `<` and the name typed after it, ending at `offset`: the start of the `<` and of
/// the name.
fn typed_tag(text: &str, offset: usize) -> Option<(usize, usize)> {
    let before = &text[..offset];
    let name_start = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == '.')
        .last()
        .map_or(offset, |(i, _)| i);
    before[..name_start]
        .ends_with('<')
        .then(|| (name_start - 1, name_start))
}

/// The component a tag names, followed through the document's function components to the
/// element that holds their `{children}`.
pub fn component_of<P: LspProduct>(
    deck: &mut Deck<P>,
    path: &str,
    index: &StructureIndex,
    element: usize,
    product: &P,
) -> Result<String, String> {
    let mut path = path.to_string();
    let mut index = Arc::new(index.clone());
    let mut element = element;
    for _ in 0..8 {
        let e = &index.elements[element];
        let (file, name, exported) = match &e.tag {
            Tag::Runtime(name) => {
                return product
                    .component_named(name)
                    .ok_or_else(|| format!("{name} is not a component"));
            }
            Tag::Local(name) => (path.clone(), name.clone(), false),
            Tag::Imported { specifier, name } => {
                let file = resolve_import(&path, specifier, |c| deck.files.contains_key(c))
                    .ok_or_else(|| format!("{specifier} is not a module of the document"))?;
                (
                    file,
                    name.clone().unwrap_or_else(|| "default".to_string()),
                    true,
                )
            }
            Tag::Intrinsic(name) => return Err(format!("<{name}> is not a component")),
            Tag::Opaque => {
                return Err(format!(
                    "<{}> is not a name bound to a component the server can follow",
                    e.ranges.name
                ));
            }
        };
        let other = if file == path {
            Arc::clone(&index)
        } else {
            deck.index(&file)
                .ok_or_else(|| format!("{file} does not parse"))?
        };
        let component = other
            .component(&name, exported)
            .ok_or_else(|| format!("{name} is not a function component of {file}"))?;
        element = component.children.ok_or_else(|| {
            format!(
                "{name} does not pass its children to one element, so what it takes is not known"
            )
        })?;
        path = file;
        index = other;
    }
    Err("the function components nest too deep to follow".to_string())
}

/// What the position at byte `offset` of `path` takes as children.
fn children_at<P: LspProduct>(
    deck: &mut Deck<P>,
    product: &P,
    path: &str,
    index: &StructureIndex,
    offset: usize,
) -> ChildrenAt {
    let none = |reason: String| ChildrenAt {
        parent: None,
        children: Vec::new(),
        text: false,
        reason: Some(reason),
    };
    let Some(parent) = index.parent_at(offset) else {
        return none("no element holds the position as a child".to_string());
    };
    let component = match component_of(deck, path, index, parent, product) {
        Ok(c) => c,
        Err(reason) => return none(reason),
    };
    // The components the parent's element children are written as.
    let siblings: Vec<String> = index
        .elements
        .iter()
        .filter(|e| e.parent == Some(parent))
        .filter_map(|e| match &e.tag {
            Tag::Runtime(n) => Some(n.clone()),
            _ => None,
        })
        .collect();
    let Some(options) = product.child_options(&component, &siblings) else {
        return none(format!("{component} is not a component"));
    };
    ChildrenAt {
        parent: Some(component),
        children: options.children,
        text: options.text,
        reason: None,
    }
}

/// the product's `allowedChildren` request.
pub(crate) fn allowed_children_at<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: TextDocumentPositionParams,
) -> Result<ChildrenAt, (ErrorCode, String)> {
    let (root, path) = server
        .locate(&p.text_document.uri)
        .ok_or_else(|| invalid("the file is not in a document"))?;
    let Server { decks, product, .. } = server;
    let deck = decks.get_mut(&root).ok_or_else(|| invalid("no document"))?;
    let text = deck
        .text(&path)
        .ok_or_else(|| invalid("no such file"))?
        .into_owned();
    let offset = LineIndex::new(&text).offset(&text, p.position);
    let (index, _) = index_for(deck, &path, offset).ok_or_else(|| {
        (
            ErrorCode::ContentModified,
            "the file does not parse".to_string(),
        )
    })?;
    Ok(children_at(deck, product.as_ref(), &path, &index, offset))
}

/// Where a completion is asked: the document, the file and its parse, and the offset.
pub struct CompletionContext<'a, P: LspProduct> {
    pub deck: &'a mut Deck<P>,
    pub product: &'a P,
    pub path: &'a str,
    pub index: &'a StructureIndex,
    pub text: &'a str,
    pub lines: &'a LineIndex,
    pub offset: usize,
    /// The language the items' words are made in.
    pub language: Language,
}

/// Where a component is offered: the module, its parse and lines, the range the item replaces
/// and the language of its words.
#[derive(Clone, Copy)]
struct ItemAt<'a> {
    index: &'a StructureIndex,
    text: &'a str,
    lines: &'a LineIndex,
    replace: Range,
    language: Language,
}

/// The completion items a product offers for a prop value its documents decide.
pub struct ProductCompletion<P: LspProduct> {
    pub complete: fn(CompletionContext<'_, P>) -> Option<Vec<CompletionItem>>,
}

impl<P: LspProduct> Clone for ProductCompletion<P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: LspProduct> Copy for ProductCompletion<P> {}

/// Completion at a child position or in a prop value the document decides.
pub(crate) fn completion<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: CompletionParams,
) -> Result<Option<CompletionResponse>, (ErrorCode, String)> {
    let at = p.text_document_position;
    let Some((root, path)) = server.locate(&at.text_document.uri) else {
        return Ok(None);
    };
    let language = server.language();
    let Server { decks, product, .. } = server;
    let Some(deck) = decks.get_mut(&root) else {
        return Ok(None);
    };
    let Some(text) = deck.text(&path).map(|t| t.into_owned()) else {
        return Ok(None);
    };
    let lines = LineIndex::new(&text);
    let offset = lines.offset(&text, at.position);
    let Some((index, _)) = index_for(deck, &path, offset) else {
        return Ok(None);
    };
    let asked = CompletionContext {
        deck,
        product: product.as_ref(),
        path: &path,
        index: &index,
        text: &text,
        lines: &lines,
        offset,
        language,
    };
    if let Some(items) = (product.completion().complete)(asked) {
        return Ok(Some(CompletionResponse::List(CompletionList {
            is_incomplete: false,
            items,
        })));
    }
    let Some((lt, name_start)) = typed_tag(&text, offset) else {
        return Ok(None);
    };
    let found = children_at(deck, product.as_ref(), &path, &index, lt + 1);
    let replace = lines.range(&text, name_start..offset);
    let items = found
        .children
        .iter()
        .filter_map(|c| {
            let at = ItemAt {
                index: &index,
                text: &text,
                lines: &lines,
                replace,
                language,
            };
            tag_item(product.as_ref(), &at, c)
        })
        .collect();
    Ok(Some(CompletionResponse::List(CompletionList {
        is_incomplete: found.reason.is_some(),
        items,
    })))
}

/// One component offered at a child position: a snippet with its required props, and the
/// import that brings it into scope where the module lacks it.
fn tag_item<P: LspProduct>(
    product: &P,
    at: &ItemAt<'_>,
    child: &ChildOption,
) -> Option<CompletionItem> {
    let ItemAt {
        index,
        text,
        lines,
        replace,
        language,
    } = *at;
    let TagSnippet { snippet, source } = product.tag_snippet(&child.name)?;
    let imported = index.imports.iter().any(|i| {
        i.local == child.name || (i.specifier == source && i.imported.as_deref() == Some("*"))
    });
    let import = (!imported).then(|| import_edit(index, text, lines, &child.name, &source));
    Some(CompletionItem {
        label: child.name.clone(),
        kind: Some(CompletionItemKind::CLASS),
        detail: Some({
            let tier = product.tier_name(&child.tier).text(language);
            match child.remaining {
                Some(r) => lsp_words().say(
                    language,
                    "lsp-completion-more",
                    &[("tier", &tier), ("count", &r.to_string())],
                ),
                None => tier,
            }
        }),
        sort_text: Some(format!("{}{}", product.tier_rank(&child.tier), child.name)),
        filter_text: Some(child.name.clone()),
        insert_text_format: Some(InsertTextFormat::SNIPPET),
        text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(replace, snippet))),
        additional_text_edits: import.map(|e| vec![e]),
        ..CompletionItem::default()
    })
}

/// The edit that imports `name` from `source`: into the module's named import from it, or
/// as a new import at the top.
fn import_edit(
    index: &StructureIndex,
    text: &str,
    lines: &LineIndex,
    name: &str,
    source: &str,
) -> TextEdit {
    let existing = index
        .imports
        .iter()
        .find(|i| i.specifier == source && i.imported.as_deref().is_some_and(|n| n != "*"));
    if let Some(i) = existing
        && let Some(close) = text[i.range.clone()].rfind('}')
    {
        let at = i.range.start + close;
        let before = text[..at].trim_end();
        let sep = if before.ends_with(',') || before.ends_with('{') {
            " "
        } else {
            ", "
        };
        let pos = lines.position(text, before.len());
        return TextEdit::new(Range::new(pos, pos), format!("{sep}{name}"));
    }
    let start = Position::new(0, 0);
    TextEdit::new(
        Range::new(start, start),
        format!("import {{ {name} }} from \"{source}\";\n"),
    )
}

/// The text an element's attribute is written as, where it is a string literal.
pub fn attribute_text(index: &StructureIndex, element: usize, name: &str) -> Option<String> {
    match index.elements[element]
        .ranges
        .attribute(name)?
        .value
        .as_ref()?
    {
        Value::Literal(l) => match &l.value {
            Literal::String(s) => Some(s.clone()),
            Literal::Number(n) => Some(n.to_string()),
            _ => None,
        },
        _ => None,
    }
}
