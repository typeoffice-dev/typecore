//! The faces an SVG picture's text is drawn in, chosen as PowerPoint chooses them.
//!
//! PowerPoint 16.114 draws an SVG picture's text in the first family of its `font-family`
//! list that the machine has; a list naming none of them, no family at all and the generic
//! `sans-serif` draw Arial, the generic `serif` draws Times New Roman, `monospace` Courier
//! New, `cursive` Comic Sans MS and `fantasy` Gabriola, and `system-ui` is passed over (pixel
//! for pixel against the same text in those families: `testing/powerpoint-probes/frames-and-pictures`,
//! `svg-fonts`). The renderer stands in for the machine with the document's font resolver: a
//! family is available when the resolver answers for its name.
//!
//! The backends set an SVG picture's text in the faces of the display list's face table
//! (`typecore-image`'s `SvgFonts`), by the families those faces name. So each family list
//! is rewritten to the one face family it resolves to, the faces it resolves to are added to
//! the face table, and a document holding text gets that default on its root, where every
//! element without a family of its own inherits it. Family lists are read from the
//! `font-family` attribute, from `font-family` declarations in `style` attributes and in
//! `<style>` elements; the `font` shorthand is not read.

use std::borrow::Cow;
use std::ops::Range;

use typecore_image::with_svg_document;

/// The family a document draws text in when it names none it has.
pub const DEFAULT_FAMILY: &str = "Arial";
/// The family the generic `serif` draws in.
pub const SERIF_FAMILY: &str = "Times New Roman";
/// The family the generic `monospace` draws in.
pub const MONOSPACE_FAMILY: &str = "Courier New";
/// The family the generic `cursive` draws in.
pub const CURSIVE_FAMILY: &str = "Comic Sans MS";
/// The family the generic `fantasy` draws in.
pub const FANTASY_FAMILY: &str = "Gabriola";

/// The most families of one list that are looked at, far past any list a program writes.
const FAMILIES: usize = 64;

/// The longest name of a reference to a character, `#x10FFFF`, with room to spare.
const REFERENCE_BYTES: usize = 16;

/// One `font-family` value of a document: where its text stands, and its families in order,
/// unquoted.
#[derive(Debug, PartialEq, Eq)]
struct FamilyList {
    range: Range<usize>,
    families: Vec<String>,
}

/// `svg` with every `font-family` value replaced by the family `choose` answers for its
/// families, and, where the document holds a `<text>`, the root given `choose`'s answer for
/// no family at all as its own `font-family` when it states none; the bytes themselves when
/// nothing changes, when the document does not parse, declares a document type or is past what
/// a picture is read within ([`with_svg_document`]). A value whose answer `choose` does not
/// give, or whose answer cannot be written unquoted, is kept.
pub fn with_families(svg: &[u8], choose: impl FnMut(&[String]) -> Option<String>) -> Cow<'_, [u8]> {
    let Ok(text) = std::str::from_utf8(svg) else {
        return Cow::Borrowed(svg);
    };
    if text.contains("<!DOCTYPE") {
        return Cow::Borrowed(svg);
    }
    with_svg_document(text, |doc| rewritten(text, doc, choose))
        .ok()
        .flatten()
        .map_or(Cow::Borrowed(svg), |text| Cow::Owned(text.into_bytes()))
}

/// `text`, the document `doc` was read from, with the families `choose` answers; `None` when
/// nothing changes.
fn rewritten(
    text: &str,
    doc: &roxmltree::Document<'_>,
    mut choose: impl FnMut(&[String]) -> Option<String>,
) -> Option<String> {
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for list in family_lists(doc) {
        if let Some(family) = choose(&list.families).filter(|f| writable(f)) {
            edits.push((list.range, family));
        }
    }
    let root = doc.root_element();
    let holds_text = doc.descendants().any(|n| {
        n.tag_name().name() == "text"
            && n.descendants()
                .any(|d| d.is_text() && d.text().is_some_and(|t| !t.trim().is_empty()))
    });
    if holds_text
        && root.attribute("font-family").is_none()
        && let Some(family) = choose(&[]).filter(|f| writable(f))
    {
        let at = after_name(text, root.range().start);
        edits.push((at..at, format!(" font-family=\"{family}\"")));
    }
    if edits.is_empty() {
        return None;
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = String::with_capacity(text.len() + 64);
    let mut copied = 0;
    for (range, with) in edits {
        if range.start < copied {
            continue;
        }
        out.push_str(&text[copied..range.start]);
        out.push_str(&with);
        copied = range.end;
    }
    out.push_str(&text[copied..]);
    Some(out)
}

/// Where the name of the start tag at `start` (a `<`) ends, before its first attribute.
fn after_name(text: &str, start: usize) -> usize {
    let tag = &text[start + 1..];
    start
        + 1
        + tag
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .unwrap_or(tag.len())
}

/// Whether `family` can stand in a `font-family` value unquoted, so it needs no quote that
/// could close the attribute it stands in.
fn writable(family: &str) -> bool {
    !family.is_empty()
        && family.split(' ').all(|word| {
            !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        && !family.starts_with(|c: char| c.is_ascii_digit() || c == '-')
}

/// Every `font-family` value of `doc`, in document order.
fn family_lists(doc: &roxmltree::Document<'_>) -> Vec<FamilyList> {
    let mut out = Vec::new();
    for node in doc.descendants() {
        if node.is_element() {
            for attr in node.attributes() {
                match attr.name() {
                    "font-family" => out.push(FamilyList {
                        range: attr.range_value(),
                        families: families(attr.value()),
                    }),
                    "style" => {
                        let start = attr.range_value().start;
                        let raw = &doc.input_text()[attr.range_value()];
                        out.extend(declarations(raw, start));
                    }
                    _ => {}
                }
            }
            if node.tag_name().name() == "style" {
                for child in node.children().filter(roxmltree::Node::is_text) {
                    let range = child.range();
                    let raw = &doc.input_text()[range.clone()];
                    out.extend(declarations(raw, range.start));
                }
            }
        }
    }
    out
}

/// The `font-family` declarations of CSS `css`, which stands at `offset` of the document.
fn declarations(css: &str, offset: usize) -> Vec<FamilyList> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = css[from..].find("font-family") {
        let name_end = from + found + "font-family".len();
        from = name_end;
        // A longer property name (`font-family-x`) or one ending here (`-font-family`).
        let before = css[..name_end - "font-family".len()].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-') {
            continue;
        }
        let rest = &css[name_end..];
        let trimmed = rest.trim_start();
        let Some(value) = trimmed.strip_prefix(':') else {
            continue;
        };
        let value_start = name_end + (rest.len() - trimmed.len()) + 1;
        // An entity is one character: `&quot;` and `&apos;` quote, and the `;` closing an
        // entity ends no declaration (a `style` attribute stands here as written).
        let mut end = value.len();
        let mut quote: Option<char> = None;
        let mut i = 0;
        while i < value.len() {
            let rest = &value[i..];
            let (c, len) = if rest.starts_with("&quot;") {
                ('"', 6)
            } else if rest.starts_with("&apos;") {
                ('\'', 6)
            } else if rest.starts_with('&') {
                ('&', reference(rest))
            } else {
                let c = rest.chars().next().unwrap_or(' ');
                (c, c.len_utf8())
            };
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c == ';' || c == '}' => {
                    end = i;
                    break;
                }
                None => {}
            }
            i += len;
        }
        let raw = &value[..end];
        // The value without the space around it and an `!important`.
        let lead = raw.len() - raw.trim_start().len();
        let kept = raw.trim().trim_end_matches("!important").trim_end();
        out.push(FamilyList {
            range: offset + value_start + lead..offset + value_start + lead + kept.len(),
            families: families(&unescaped(kept)),
        });
        from = value_start + end;
    }
    out
}

/// How long the reference to a character `text` starts with is, its `&` and its `;` included; the
/// `&` alone where it starts none.
fn reference(text: &str) -> usize {
    let name = text
        .bytes()
        .skip(1)
        .take(REFERENCE_BYTES)
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'#')
        .count();
    match text.as_bytes().get(1 + name) {
        Some(b';') if name > 0 => name + 2,
        _ => 1,
    }
}

/// `raw` with the character entities XML defines and numeric ones replaced by their
/// characters.
fn unescaped(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        let Some(semi) = after.find(';') else {
            out.push_str(after);
            return out;
        };
        let name = &after[1..semi];
        let decoded = match name {
            "quot" => Some('"'),
            "apos" => Some('\''),
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            _ => name
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => out.push(c),
            None => out.push_str(&after[..=semi]),
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    out
}

/// The families of a `font-family` value, in order, unquoted, the first [`FAMILIES`].
fn families(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for c in value.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => current.push(c),
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == ',' => {
                out.push(std::mem::take(&mut current));
                if out.len() == FAMILIES {
                    break;
                }
            }
            None => current.push(c),
        }
    }
    out.push(current);
    out.into_iter()
        .map(|f| f.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|f| !f.is_empty())
        .collect()
}

/// The family PowerPoint draws a `font-family` list in: the first `available` answers for,
/// each generic family standing for the face PowerPoint draws it in (`serif` Times New Roman,
/// `sans-serif` Arial, `monospace` Courier New, `cursive` Comic Sans MS, `fantasy` Gabriola),
/// and Arial when no family of the list is available. `system-ui` names no face PowerPoint
/// draws and is passed over.
pub fn chosen(families: &[String], mut available: impl FnMut(&str) -> bool) -> &str {
    for family in families {
        let named = match entry(family) {
            Entry::Own(name) => name,
            Entry::Generic(face) => face,
            Entry::Skipped => continue,
        };
        if available(named) {
            return named;
        }
    }
    DEFAULT_FAMILY
}

/// What one entry of a family list names.
enum Entry<'a> {
    /// A family of its own.
    Own(&'a str),
    /// A generic family, by the face PowerPoint draws it in.
    Generic(&'static str),
    /// `system-ui`, which names no face PowerPoint draws.
    Skipped,
}

fn entry(family: &str) -> Entry<'_> {
    match family.to_ascii_lowercase().as_str() {
        "serif" => Entry::Generic(SERIF_FAMILY),
        "sans-serif" => Entry::Generic(DEFAULT_FAMILY),
        "monospace" => Entry::Generic(MONOSPACE_FAMILY),
        "cursive" => Entry::Generic(CURSIVE_FAMILY),
        "fantasy" => Entry::Generic(FANTASY_FAMILY),
        "system-ui" => Entry::Skipped,
        _ => Entry::Own(family),
    }
}

/// The family a picture's list asks for first, which a face of another family then stands in
/// for: its first entry, unless that is a generic family or `system-ui`, which name no family
/// of their own.
pub fn requested_family(families: &[String]) -> Option<&str> {
    match entry(families.first()?) {
        Entry::Own(name) => Some(name),
        Entry::Generic(_) | Entry::Skipped => None,
    }
}

#[cfg(test)]
mod tests;
