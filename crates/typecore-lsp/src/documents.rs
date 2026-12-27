//! A document as its queries read it: the files with the open buffers over them, each module's
//! structure index moved over its edits, and the last builds the answers come from. It holds no
//! connection and starts no thread: the server drives one per document from the client's
//! notifications and its build thread, and a program in the same process drives its own with
//! [`Documents::write`] and [`Documents::take_built`].

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use typecore_author::{StructureIndex, index};
use typecore_doc::{Files, is_module};
use typecore_lang::ProductLang;
use typecore_registry::Diagnostic;

use crate::snapshot::Snapshot;
use crate::text::{Edit, LineIndex};
use crate::{LspProduct, shifted};

/// The edits kept since the last build that built, while the document does not build: past them
/// the queries answer from the latest build instead.
const EDITS_KEPT: usize = 4096;

/// One open file.
pub(crate) struct Open {
    /// The protocol's number of the buffer, which only the server reads.
    #[cfg_attr(
        not(feature = "server"),
        expect(dead_code, reason = "only the protocol server reads it")
    )]
    pub version: i32,
    pub text: String,
    pub lines: LineIndex,
    /// The structure index of the text as it is now: parsed from it, or, while it does not
    /// parse, the last index parsed moved over the edits since ([`stale`](crate::shifted)).
    pub index: Option<Arc<StructureIndex>>,
    /// The text's syntax diagnostics; empty where it parses.
    pub syntax: Vec<Diagnostic>,
    /// The last index parsed, and the edits made since it.
    parsed: Option<Arc<StructureIndex>>,
    since_parse: Vec<Edit>,
    /// The edits since the document's last build, by the edit count each brought the document to.
    pub edits: Vec<(u64, Edit)>,
}

impl Open {
    pub(crate) fn new(version: i32, text: String) -> Self {
        Open {
            version,
            lines: LineIndex::new(&text),
            text,
            index: None,
            syntax: Vec::new(),
            parsed: None,
            since_parse: Vec::new(),
            edits: Vec::new(),
        }
    }

    /// Replaces the bytes `range` with `with`, recording the edit as the one that brought the
    /// document to `generation`.
    pub(crate) fn replace(&mut self, range: Range<usize>, with: &str, generation: u64) {
        let start = range.start;
        let end = range.end.max(start);
        self.text.replace_range(start..end, with);
        self.lines = LineIndex::new(&self.text);
        let edit = Edit {
            start,
            end,
            len: with.len(),
        };
        self.edits.push((generation, edit));
        self.since_parse.push(edit);
    }

    /// Parses the text again: its structure index and syntax diagnostics, the last index
    /// moved over the edits since it where the text does not parse. A file that is not a
    /// module has neither.
    pub(crate) fn reparse(&mut self, lang: &dyn ProductLang, path: &str) {
        if !is_module(path) {
            return;
        }
        match index(path, &self.text, lang.author()) {
            Ok(i) => {
                let i = Arc::new(i);
                self.index = Some(Arc::clone(&i));
                self.parsed = Some(i);
                self.since_parse.clear();
                self.syntax.clear();
            }
            Err(syntax) => {
                self.syntax = syntax;
                self.index = self
                    .parsed
                    .as_ref()
                    .map(|p| Arc::new(shifted(p, &self.since_parse)));
            }
        }
    }
}

/// One document: its files with the open buffers over them, and its last builds.
pub struct Documents<P: LspProduct> {
    /// The product the document's modules are written for.
    pub(crate) lang: &'static dyn ProductLang,
    pub(crate) files: Files,
    pub(crate) open: BTreeMap<String, Open>,
    /// Structure indexes of modules that are not open, parsed when a request needs one.
    pub(crate) indexes: BTreeMap<String, Option<Arc<StructureIndex>>>,
    /// The count of the changes made to the files.
    pub(crate) generation: u64,
    pub(crate) snapshot: Option<Arc<Snapshot<P>>>,
    /// The last build of the document that built: what completion, hover, definition and the
    /// reports answer from while the document does not build.
    pub(crate) good: Option<Arc<Snapshot<P>>>,
}

impl<P: LspProduct> Documents<P> {
    /// The document of `files`, written for `lang`, with no build yet.
    pub fn new(lang: &'static dyn ProductLang, files: Files) -> Self {
        Documents {
            lang,
            files,
            open: BTreeMap::new(),
            indexes: BTreeMap::new(),
            generation: 0,
            snapshot: None,
            good: None,
        }
    }

    /// The count of the changes made to the files: what a build of them as they are now is
    /// marked with ([`Snapshot::generation`]).
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Sets the text of the file at `path` as it is now, `None` for a file removed. The bytes
    /// that differ become one edit, over which the positions of the builds made before move.
    pub fn write(&mut self, path: &str, text: Option<&str>) {
        let Some(text) = text else {
            self.files.remove(path);
            self.open.remove(path);
            self.indexes.remove(path);
            self.generation += 1;
            return;
        };
        if self.text(path).as_deref() == Some(text) {
            return;
        }
        // The index of the text held before places the elements of a text that does not parse:
        // the one parsed already, or one parsed below, only when it is needed.
        let mut unread = None;
        if !self.open.contains_key(path) {
            let held = self
                .text(path)
                .map(Cow::into_owned)
                .unwrap_or_else(|| text.to_owned());
            let mut open = Open::new(0, held);
            open.parsed = self.indexes.get(path).cloned().flatten();
            if open.parsed.is_none() {
                unread = Some(open.text.clone());
            }
            self.open.insert(path.to_owned(), open);
        }
        self.generation += 1;
        let Some(open) = self.open.get_mut(path) else {
            return;
        };
        let (range, with) = changed(&open.text, text);
        open.replace(range, with, self.generation);
        open.reparse(self.lang, path);
        if let Some(before) = unread.filter(|_| open.index.is_none() && is_module(path))
            && let Ok(before) = index(path, &before, self.lang.author())
        {
            open.index = Some(Arc::new(shifted(&before, &open.since_parse)));
            open.parsed = Some(Arc::new(before));
        }
        self.files.insert(path.to_owned(), text.as_bytes().to_vec());
        self.indexes.remove(path);
    }

    /// The text of the module at `path`: its open buffer, or the file.
    pub fn text(&self, path: &str) -> Option<Cow<'_, str>> {
        match self.open.get(path) {
            Some(o) => Some(Cow::Borrowed(o.text.as_str())),
            None => self.files.get(path).map(|b| String::from_utf8_lossy(b)),
        }
    }

    /// The structure index of the module at `path` as it is now.
    pub fn index(&mut self, path: &str) -> Option<Arc<StructureIndex>> {
        if let Some(o) = self.open.get(path) {
            return o.index.clone();
        }
        if let Some(i) = self.indexes.get(path) {
            return i.clone();
        }
        let parsed = self
            .files
            .get(path)
            .and_then(|b| str::from_utf8(b).ok())
            .and_then(|t| index(path, t, self.lang.author()).ok())
            .map(Arc::new);
        self.indexes.insert(path.to_string(), parsed.clone());
        parsed
    }

    /// The edits made to `path` after the document's edit count `generation`: those since the
    /// build that saw it.
    pub(crate) fn edits_since(&self, path: &str, generation: u64) -> Vec<Edit> {
        self.open
            .get(path)
            .map(|o| {
                o.edits
                    .iter()
                    .filter(|(g, _)| *g > generation)
                    .map(|(_, e)| *e)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The last build that built, or the last build where none has.
    pub fn good(&self) -> Option<Arc<Snapshot<P>>> {
        self.good.clone().or_else(|| self.snapshot.clone())
    }

    /// Takes a build of the document: kept as the latest, and as the one answered from when it
    /// built. The edits since the oldest build a request still reads are kept to place its
    /// positions; a document broken for longer than the edits kept forgets its last good build.
    pub fn take_built(&mut self, snapshot: Arc<Snapshot<P>>) {
        let generation = snapshot.generation;
        if snapshot.built {
            self.good = Some(Arc::clone(&snapshot));
        }
        let since_good: usize = self
            .good
            .as_ref()
            .map(|g| {
                self.open
                    .values()
                    .map(|o| o.edits.iter().filter(|(e, _)| *e > g.generation).count())
                    .sum()
            })
            .unwrap_or(0);
        if since_good > EDITS_KEPT {
            self.good = None;
        }
        let oldest = self.good.as_ref().map_or(generation, |g| g.generation);
        for open in self.open.values_mut() {
            open.edits.retain(|(g, _)| *g > oldest);
        }
        self.snapshot = Some(snapshot);
    }
}

/// The one replacement that turns `before` into `after`: the bytes of `before` it replaces and
/// the text in their place, the common start and end left.
fn changed<'a>(before: &str, after: &'a str) -> (Range<usize>, &'a str) {
    let mut start = before
        .bytes()
        .zip(after.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !before.is_char_boundary(start) || !after.is_char_boundary(start) {
        start -= 1;
    }
    let rest = before.len().min(after.len()) - start;
    let mut end = before
        .bytes()
        .rev()
        .zip(after.bytes().rev())
        .take(rest)
        .take_while(|(a, b)| a == b)
        .count();
    while !before.is_char_boundary(before.len() - end) || !after.is_char_boundary(after.len() - end)
    {
        end -= 1;
    }
    (start..before.len() - end, &after[start..after.len() - end])
}

#[cfg(test)]
mod tests {
    use super::changed;

    #[test]
    fn a_change_is_the_bytes_between_the_common_start_and_end() {
        assert_eq!(changed("abc", "abXc"), (2..2, "X"));
        assert_eq!(changed("aaaa", "aaa"), (3..4, ""));
        assert_eq!(changed("가나다", "가라다"), (3..6, "라"));
        assert_eq!(changed("", "x"), (0..0, "x"));
    }
}
