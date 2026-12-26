//! What reading an SVG document takes, counted before it is read.
//!
//! The document is untrusted, and `usvg` reads what an element refers to anew for each element
//! that refers to it: an element used many times, a marker at each point of a line, a pattern
//! under each shape. A few kilobytes can so ask for any number of elements, and a chain of
//! references for any depth. Both are counted on the document itself, where each element stands
//! once, and a document past [`STEPS`] or [`MAX_DEPTH`] is refused before anything follows a
//! reference.
//!
//! What is counted is read by the parsers `usvg` reads with, and an element is found by an id as
//! `usvg` finds it (`names`): a count that read a reference another way would let through what
//! it did not see. The rules are those of `usvg` 0.48.

mod count;
mod names;
mod nesting;
mod sheet;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use roxmltree::{Document, ParsingOptions};

use count::{Count, deep};
use nesting::deeper_than;

/// The most steps the reading of a picture's document takes, those of the documents it embeds
/// included. A step is about a byte of markup read, once for each time a reference leads to it.
pub(crate) const STEPS: u64 = 64 << 20;

/// The most elements that stand one inside another, an element referred to standing inside the
/// one that refers to it. Reading, drawing and dropping what was read all go one call deeper
/// for each.
pub(super) const MAX_DEPTH: usize = 64;

/// The most attributes an element has. The XML parser compares each with those before it.
const ATTRIBUTES: usize = 256;

/// The most namespace prefixes a document declares. The XML parser compares those in scope at
/// each element that declares one.
const PREFIXES: usize = 32;

/// The most tags a document holds, both of an element counted, and the most nodes the XML parser
/// makes of it: elements, texts and comments, those an entity stands for each time it is named.
/// `usvg` refuses a document of a million elements.
const TAGS: u32 = 2_000_000;

/// The most bytes the entities of a document stand for, each as often as it is named. A drawing
/// program names one for each namespace it declares.
const EXPANDED: u64 = 4 << 20;

fn past() -> String {
    String::from("reading it takes more steps than it may")
}

/// What is left to a picture's document and those it embeds, which `usvg` reads through a
/// resolver that threads may share.
pub(super) struct Budget {
    /// The most steps they take together.
    most: u64,
    taken: AtomicU64,
    depth: AtomicUsize,
}

impl Budget {
    /// A budget of `most` steps, [`STEPS`] at most.
    pub(super) fn new(most: u64) -> Self {
        Self {
            most: most.min(STEPS),
            taken: AtomicU64::new(0),
            depth: AtomicUsize::new(MAX_DEPTH),
        }
    }

    /// The steps taken so far.
    pub(super) fn taken(&self) -> u64 {
        self.taken.load(Ordering::Relaxed)
    }

    /// What `then` makes of `text` parsed, when reading it takes no more than is left. Its steps
    /// are taken, and while `then` runs only the depth inside its deepest element is left. A
    /// document that is refused takes what was gone through before it was.
    pub(super) fn read<R>(
        &self,
        text: &str,
        then: impl FnOnce(&Document<'_>) -> R,
    ) -> Result<R, String> {
        let left = self.most.saturating_sub(self.taken());
        let depth = self.depth.load(Ordering::Relaxed);
        let mut taken = 0;
        let counted = counted(text, left, depth, &mut taken);
        self.taken.fetch_add(taken, Ordering::Relaxed);
        let (doc, height) = counted?;
        self.depth
            .store(depth.saturating_sub(height + 1), Ordering::Relaxed);
        let out = then(&doc);
        self.depth.store(depth, Ordering::Relaxed);
        Ok(out)
    }
}

/// `text` parsed, and how many elements stand inside its first one, each in the one before, when
/// reading it takes no more than `left` steps and goes no deeper than `depth`. `taken` is what was
/// taken either way.
fn counted<'t>(
    text: &'t str,
    left: u64,
    depth: usize,
    taken: &mut u64,
) -> Result<(Document<'t>, usize), String> {
    let bytes = text.len() as u64;
    if bytes > left {
        return Err(past());
    }
    *taken = bytes;
    let expanded = flat(text, left)?;
    *taken += bytes + expanded;
    if deeper_than(text, depth) {
        return Err(deep());
    }
    let options = ParsingOptions {
        allow_dtd: true,
        nodes_limit: TAGS,
        ..ParsingOptions::default()
    };
    let doc = Document::parse_with_options(text, options).map_err(|e| e.to_string())?;
    let mut counting = 0;
    let cost = Count::of(&doc, left, depth, &mut counting);
    *taken += counting;
    let cost = cost?;
    // Counting goes through a document once, which the steps of reading it hold already.
    *taken = cost.steps.max(bytes);
    Ok((doc, cost.height))
}

/// Refuses a document the XML parser itself would take past `steps` over: by the attributes of
/// one element, the namespaces declared, or entities named many times. Reads the bytes once; a
/// tag in a comment counts as one. Gives the bytes its entities stand for.
fn flat(text: &str, steps: u64) -> Result<u64, String> {
    let bytes = text.as_bytes();
    let mut prefixes: HashSet<&[u8]> = HashSet::new();
    let mut entities: HashMap<&[u8], u64> = HashMap::new();
    let (mut tags, mut declared, mut looked, mut expanded) = (0u32, 0u64, 0u64, 0u64);
    let mut at = 0;
    while let Some(next) = bytes.get(at..).and_then(|rest| {
        rest.iter()
            .position(|b| matches!(b, b'<' | b'&'))
            .map(|i| at + i)
    }) {
        at = next + 1;
        let rest = &bytes[at..];
        if bytes[next] == b'&' {
            let named = name(rest);
            // It is compared with each name of its length that is declared.
            looked += 1 + (named.len() as u64 >> 6);
            expanded += entities.get(named).copied().unwrap_or(0);
            continue;
        }
        tags += 1;
        let tag = tag(rest);
        if let Some(entity) = tag.bytes.strip_prefix(b"!ENTITY") {
            // An entity made of entities would name each of them as often as it is named, and one
            // that opens elements would do so wherever it is named.
            if entity.iter().any(|b| matches!(b, b'&' | b'<')) {
                return Err("an entity that names another or holds elements".into());
            }
            // The parser takes one for the document type alone, `% e`, for the entity `e` as well.
            let named = entity.trim_ascii_start();
            let named = named.strip_prefix(b"%").unwrap_or(named);
            let held = entities.entry(name(named.trim_ascii_start())).or_default();
            *held = (*held).max(entity.len() as u64);
            declared += 1;
        } else if tag.attributes > ATTRIBUTES && !matches!(rest.first(), Some(b'!' | b'?')) {
            return Err(format!("an element of more than {ATTRIBUTES} attributes"));
        }
        prefixes.extend(tag.prefixes);
    }
    // The parser looks for each entity named among all declarations, those of one name included.
    if looked.saturating_mul(declared) > steps {
        return Err(past());
    }
    if expanded > EXPANDED {
        return Err(format!("entities of more than {EXPANDED} bytes"));
    }
    if tags > TAGS {
        return Err(format!("more than {TAGS} tags"));
    }
    if prefixes.len() > PREFIXES {
        return Err(format!("more than {PREFIXES} namespace prefixes"));
    }
    Ok(expanded)
}

/// The name `bytes` start with: that of an entity, declared or referred to.
fn name(bytes: &[u8]) -> &[u8] {
    let end = bytes.iter().position(|b| {
        b.is_ascii_whitespace() || matches!(b, b';' | b'&' | b'<' | b'>' | b'"' | b'\'')
    });
    &bytes[..end.unwrap_or(bytes.len())]
}

struct Tag<'a> {
    bytes: &'a [u8],
    attributes: usize,
    prefixes: Vec<&'a [u8]>,
}

/// The tag `bytes` starts with, up to the first `>` outside a quoted value, or to the next `<`
/// past a tag that never ends: no value holds one.
fn tag(bytes: &[u8]) -> Tag<'_> {
    let (mut quote, mut name, mut attributes) = (None, 0, 0);
    let mut prefixes = Vec::new();
    let mut end = bytes.len();
    for (i, &b) in bytes.iter().enumerate() {
        match (quote, b) {
            (Some(q), _) if b == q => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(b),
            (None, b'>' | b'<') => {
                end = i;
                break;
            }
            (None, b'=') => {
                attributes += 1;
                if let Some(prefix) = bytes[name..i].strip_prefix(b"xmlns:") {
                    prefixes.push(prefix.trim_ascii_end());
                }
            }
            // The name before an equals sign may stand apart from it.
            (None, _)
                if b.is_ascii_whitespace()
                    && bytes
                        .get(i + 1)
                        .is_some_and(|b| !b.is_ascii_whitespace() && *b != b'=') =>
            {
                name = i + 1;
            }
            _ => {}
        }
    }
    Tag {
        bytes: &bytes[..end],
        attributes,
        prefixes,
    }
}
