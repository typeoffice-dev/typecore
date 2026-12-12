//! The requests that show what the last build made of the files as they are now
//! (`docs/design/agent-authoring.md`, language server, features): hover, inlay hints, code
//! lenses, and folding over the structure index.

use std::sync::Arc;

use lsp_server::ErrorCode;
use lsp_types::{
    CodeLens, CodeLensParams, Command, FoldingRange, FoldingRangeParams, Hover, HoverContents,
    HoverParams, InlayHint, InlayHintLabel, InlayHintParams, MarkupContent, MarkupKind,
};
use typecore_author::Tag;

use super::LspProduct;
use super::Server;
use super::complete::attribute_text;
use super::navigate::{at, built_start};
use crate::LineIndex;

/// What the build made of the element whose tag the position is on.
pub(crate) fn hover<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: HoverParams,
) -> Result<Option<Hover>, (ErrorCode, String)> {
    let pos = p.text_document_position_params;
    let language = server.language();
    let Some(at) = at(server, &pos.text_document.uri, pos.position) else {
        return Ok(None);
    };
    let Some(deck) = server.decks.get_mut(&at.root) else {
        return Ok(None);
    };
    let Some(snapshot) = deck.good() else {
        return Ok(None);
    };
    let Some(index) = deck.index(&at.path) else {
        return Ok(None);
    };
    let Some(i) = index.element_named_at(at.offset) else {
        return Ok(None);
    };
    let element = &index.elements[i].ranges;
    let Some((line, column)) = built_start(deck, &snapshot, &at.path, element.range.start) else {
        return Ok(None);
    };
    let Some(layout) = &snapshot.layout else {
        return Ok(None);
    };
    let Some(lines) = server
        .product
        .hover(layout, &element.name, &at.path, line, column)
    else {
        return Ok(None);
    };
    let lines: Vec<String> = lines.iter().map(|l| l.text(language)).collect();
    Ok(Some(Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: lines.join("\n\n"),
        }),
        range: Some(at.lines.range(&at.text, element.name_range.clone())),
    }))
}

/// Each element's box and lines after its opening tag, and how many elements a function
/// component's root made at its declaration.
pub(crate) fn inlay_hints<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: InlayHintParams,
    frames: bool,
) -> Result<Option<Vec<InlayHint>>, (ErrorCode, String)> {
    let product = Arc::clone(&server.product);
    let language = server.language();
    let Some((root, path)) = server.locate(&p.text_document.uri) else {
        return Ok(None);
    };
    let Some(deck) = server.decks.get_mut(&root) else {
        return Ok(None);
    };
    let Some(snapshot) = deck.good() else {
        return Ok(None);
    };
    let Some(index) = deck.index(&path) else {
        return Ok(None);
    };
    let Some(text) = deck.text(&path).map(|t| t.into_owned()) else {
        return Ok(None);
    };
    let lines = LineIndex::new(&text);
    let window = lines.offset(&text, p.range.start)..lines.offset(&text, p.range.end);
    let mut out = Vec::new();
    if frames {
        for e in &index.elements {
            let r = &e.ranges;
            if r.range.start < window.start || r.range.start > window.end {
                continue;
            }
            let Some((line, column)) = built_start(deck, &snapshot, &path, r.range.start) else {
                continue;
            };
            let Some(label) = snapshot
                .layout
                .as_ref()
                .and_then(|layout| product.inlay(layout, &path, line, column))
            else {
                continue;
            };
            let end = r.children.as_ref().map_or(r.range.end, |c| c.start);
            out.push(InlayHint {
                position: lines.position(&text, end),
                label: InlayHintLabel::String(label.text(language)),
                kind: None,
                text_edits: None,
                tooltip: None,
                padding_left: Some(true),
                padding_right: None,
                data: None,
            });
        }
    }
    for c in &index.components {
        let Some(root_element) = c.root else { continue };
        if c.range.start < window.start || c.range.start > window.end {
            continue;
        }
        let start = index.elements[root_element].ranges.range.start;
        let Some((line, column)) = built_start(deck, &snapshot, &path, start) else {
            continue;
        };
        let made = snapshot.nodes_at(&path, line, column).len();
        if made > 1 {
            out.push(InlayHint {
                position: lines.position(&text, c.range.start),
                label: InlayHintLabel::String(format!("×{made}")),
                kind: None,
                text_edits: None,
                tooltip: None,
                padding_left: None,
                padding_right: Some(true),
                data: None,
            });
        }
    }
    Ok(Some(out))
}

/// The product's code lenses over every page element of the file.
pub(crate) fn code_lenses<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: CodeLensParams,
) -> Result<Option<Vec<CodeLens>>, (ErrorCode, String)> {
    let product = Arc::clone(&server.product);
    let language = server.language();
    let (commands, argument) = product.lenses();
    let commands: Vec<(String, &str)> = commands
        .iter()
        .map(|(title, command)| (title.text(language), *command))
        .collect();
    let page = product.lang().page_component();
    let Some((root, path)) = server.locate(&p.text_document.uri) else {
        return Ok(None);
    };
    let Some(deck) = server.decks.get_mut(&root) else {
        return Ok(None);
    };
    let Some(index) = deck.index(&path) else {
        return Ok(None);
    };
    let Some(text) = deck.text(&path).map(|t| t.into_owned()) else {
        return Ok(None);
    };
    let lines = LineIndex::new(&text);
    let root_text = root.to_string_lossy().into_owned();
    let mut out = Vec::new();
    for (i, e) in index.elements.iter().enumerate() {
        if e.tag != Tag::Runtime(page.to_string()) {
            continue;
        }
        let Some(key) = attribute_text(&index, i, "key") else {
            continue;
        };
        let range = lines.range(&text, e.ranges.name_range.clone());
        let mut args = serde_json::Map::new();
        args.insert("root".into(), root_text.clone().into());
        args.insert(argument.into(), key.into());
        let args = serde_json::Value::Object(args);
        for (title, command) in &commands {
            out.push(CodeLens {
                range,
                command: Some(Command::new(
                    title.clone(),
                    command.to_string(),
                    Some(vec![args.clone()]),
                )),
                data: None,
            });
        }
    }
    Ok(Some(out))
}

/// Every element written over more than one line folds, from its opening tag's line to the
/// line before its closing tag.
pub(crate) fn folding_ranges<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: FoldingRangeParams,
) -> Result<Option<Vec<FoldingRange>>, (ErrorCode, String)> {
    let Some((root, path)) = server.locate(&p.text_document.uri) else {
        return Ok(None);
    };
    let Some(deck) = server.decks.get_mut(&root) else {
        return Ok(None);
    };
    let Some(index) = deck.index(&path) else {
        return Ok(None);
    };
    let Some(text) = deck.text(&path).map(|t| t.into_owned()) else {
        return Ok(None);
    };
    let lines = LineIndex::new(&text);
    let mut out = Vec::new();
    for e in &index.elements {
        let start = lines.position(&text, e.ranges.range.start).line;
        let end = lines.position(&text, e.ranges.range.end).line;
        if end > start + 1 {
            out.push(FoldingRange {
                start_line: start,
                end_line: end - 1,
                ..FoldingRange::default()
            });
        }
    }
    Ok(Some(out))
}
