//! The module copies a variant build evaluates: each module with its replaced literals, the
//! position map from the copy back to the source as written (`OverlayMap`), and the document's
//! files with the copies in place of their modules.

use std::collections::BTreeMap;
use std::ops::Range;

use typecore_model::assets::{AssetError, AssetId, Assets, DocumentFiles, FileBytes};
use typecore_registry::{Child, Diagnostic, Node, Source};

use typecore_script::{Evaluated, Renewed};

/// One replaced range of a module: where it stands in the source and in the copy, and the
/// places inside it that the copy carries over from the source (a translated paragraph's runs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Replaced {
    pub source: Range<usize>,
    pub copy: Range<usize>,
    /// `(copy offset, source offset)` pairs inside the range, in order.
    pub anchors: Vec<(usize, usize)>,
}

/// A source range, the text that replaces it, and the anchors inside it (`(offset in the text,
/// source offset)`).
pub(crate) type Replacement = (Range<usize>, String, Vec<(usize, usize)>);

/// The line starts of a text, for positions to offsets and back without scanning the text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Lines {
    starts: Vec<usize>,
}

impl Lines {
    fn of(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Lines { starts }
    }

    /// The byte offset of `(line, column)`, both from 1, the column in UTF-16 code units.
    fn offset(&self, text: &str, line: u32, column: u32) -> Option<usize> {
        let start = *self
            .starts
            .get(usize::try_from(line).ok()?.checked_sub(1)?)?;
        let mut units = column.checked_sub(1)?;
        for (i, c) in text[start..].char_indices() {
            if units == 0 {
                return Some(start + i);
            }
            if c == '\n' {
                return None;
            }
            units = units.checked_sub(u32::try_from(c.len_utf16()).ok()?)?;
        }
        (units == 0).then_some(text.len())
    }

    /// `(line, column)` of a byte offset, as [`typecore_author::position`] gives it.
    fn position(&self, text: &str, offset: usize) -> (u32, u32) {
        let mut at = offset.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let line = self.starts.partition_point(|s| *s <= at);
        let start = self.starts[line - 1];
        let column = text[start..at].encode_utf16().count() + 1;
        (
            u32::try_from(line).unwrap_or(u32::MAX),
            u32::try_from(column).unwrap_or(u32::MAX),
        )
    }
}

/// A module's copy and how its positions map back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OverlayMap {
    source: String,
    copy: String,
    replaced: Vec<Replaced>,
    source_lines: Lines,
    copy_lines: Lines,
}

impl OverlayMap {
    /// The copy of `source` with `replacements` (`(range, text, anchors)`, the ranges apart and
    /// the anchors' offsets relative to the text and to the source) made, and `appended` after
    /// its end.
    pub(crate) fn new(source: &str, mut replacements: Vec<Replacement>, appended: &str) -> Self {
        replacements.sort_by_key(|(r, ..)| r.start);
        let mut copy = String::with_capacity(source.len());
        let mut replaced = Vec::with_capacity(replacements.len());
        let mut at = 0;
        for (range, text, anchors) in replacements {
            copy.push_str(&source[at..range.start]);
            let start = copy.len();
            copy.push_str(&text);
            replaced.push(Replaced {
                source: range.clone(),
                copy: start..copy.len(),
                anchors: anchors.into_iter().map(|(c, s)| (start + c, s)).collect(),
            });
            at = range.end;
        }
        copy.push_str(&source[at..]);
        copy.push_str(appended);
        OverlayMap {
            source_lines: Lines::of(source),
            copy_lines: Lines::of(&copy),
            source: source.to_string(),
            copy,
            replaced,
        }
    }

    pub(crate) fn copy(&self) -> &str {
        &self.copy
    }

    /// The source offset a copy offset stands for: the same text before and after each replaced
    /// range, an anchor inside one, the range's start for any other place inside one, and the
    /// source's end for what the copy appends.
    fn source_offset(&self, copy: usize) -> usize {
        let mut delta: isize = 0;
        for r in &self.replaced {
            if copy < r.copy.start {
                break;
            }
            if let Some((_, s)) = r.anchors.iter().find(|(c, _)| *c == copy) {
                return *s;
            }
            if copy < r.copy.end {
                return r.source.start;
            }
            delta = r.source.end as isize - r.copy.end as isize;
        }
        let mapped = copy as isize + delta;
        usize::try_from(mapped).unwrap_or(0).min(self.source.len())
    }

    /// Whether a copy offset lies inside a replaced range.
    fn replaced_at(&self, copy: usize) -> bool {
        self.replaced
            .iter()
            .any(|r| r.copy.start <= copy && copy < r.copy.end)
    }

    /// A copy position moved to where it stands in the source.
    fn position(&self, line: u32, column: u32) -> (u32, u32) {
        match self.copy_lines.offset(&self.copy, line, column) {
            Some(copy) => self
                .source_lines
                .position(&self.source, self.source_offset(copy)),
            None => (line, column),
        }
    }

    fn source(&self, s: &mut Source) {
        let (line, column) = self.position(s.line, s.column);
        let (end_line, end_column) = self.position(s.end_line, s.end_column);
        s.line = line;
        s.column = column;
        s.end_line = end_line;
        s.end_column = end_column.max(if end_line == line { column } else { 1 });
    }
}

/// The overlay of every module a selection replaces literals in, by its path in the document
/// folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overlays {
    pub(crate) maps: BTreeMap<String, OverlayMap>,
}

impl Overlays {
    pub(crate) fn is_empty(&self) -> bool {
        self.maps.is_empty()
    }

    /// A position moved to where it was written.
    pub(crate) fn source(&self, s: &mut Source) {
        if let Some(map) = self.maps.get(&s.file) {
            map.source(s);
        }
    }

    /// Every position of a node and its tree moved to where it was written.
    fn node(&self, node: &mut Node) {
        if let Some(s) = &mut node.source {
            self.source(s);
        }
        for s in &mut node.call_stack {
            self.source(s);
        }
        for child in &mut node.children {
            if let Child::Node(n) = child {
                self.node(n);
            }
        }
    }

    /// A diagnostic's positions moved to where they were written; a fix whose edits fall in a
    /// replaced range (a value the variant file holds) is left out, since the source holds
    /// another text there.
    pub(crate) fn diagnostic(&self, d: &mut Diagnostic) {
        if let Some(s) = &mut d.source {
            self.source(s);
        }
        for s in &mut d.call_stack {
            self.source(s);
        }
        d.fixes.retain(|fix| {
            fix.edits.iter().all(|e| {
                let Some(map) = self.maps.get(&e.file) else {
                    return true;
                };
                let at = |line, column| map.copy_lines.offset(&map.copy, line, column);
                match (at(e.line, e.column), at(e.end_line, e.end_column)) {
                    (Some(a), Some(b)) => !map.replaced_at(a) && !map.replaced_at(b),
                    _ => false,
                }
            })
        });
        for fix in &mut d.fixes {
            for e in &mut fix.edits {
                if let Some(map) = self.maps.get(&e.file) {
                    let (line, column) = map.position(e.line, e.column);
                    let (end_line, end_column) = map.position(e.end_line, e.end_column);
                    e.line = line;
                    e.column = column;
                    e.end_line = end_line;
                    e.end_column = end_column;
                }
            }
        }
    }

    /// What the copies evaluated to, with every position moved to the source as written.
    pub(crate) fn evaluated(&self, mut evaluated: Evaluated) -> Evaluated {
        if self.is_empty() {
            return evaluated;
        }
        self.node(&mut evaluated.root);
        evaluated.renewed = Renewed::whole();
        for d in &mut evaluated.diagnostics {
            self.diagnostic(d);
        }
        evaluated
    }
}

/// A document's files with each overlaid module read as its copy.
pub struct OverlayFiles<'f> {
    pub base: &'f dyn DocumentFiles,
    pub overlays: &'f Overlays,
}

impl DocumentFiles for OverlayFiles<'_> {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        self.base.paths()
    }

    fn paths_under<'a>(&'a self, prefix: &'a str) -> Box<dyn Iterator<Item = &'a str> + 'a> {
        self.base.paths_under(prefix)
    }

    fn contains(&self, path: &str) -> bool {
        self.base.contains(path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        match self.overlays.maps.get(path) {
            Some(map) => Ok(FileBytes::Borrowed(map.copy().as_bytes())),
            None => self.base.read(path),
        }
    }

    fn id(&self, path: &str) -> Result<AssetId, AssetError> {
        match self.overlays.maps.get(path) {
            Some(map) => Ok(AssetId::of(map.copy().as_bytes())),
            None => self.base.id(path),
        }
    }

    fn assets(&self) -> Assets {
        self.base.assets()
    }

    fn put(&self, path: &str, assets: &mut Assets) -> Result<AssetId, AssetError> {
        self.base.put(path, assets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_author::position;

    #[test]
    fn a_copy_position_maps_back_to_the_source_around_and_inside_replaced_ranges() {
        let source = "<A gap=\"1\" />\n<B x=\"2\" />\n";
        let gap = source.find("\"1\"").unwrap();
        let map = OverlayMap::new(
            source,
            vec![(
                gap..gap + 3,
                "{\"a much\\nlonger value\"}".to_string(),
                vec![],
            )],
            "\nimport x from \"y\";",
        );
        let copy = map.copy().to_string();
        let b_copy = copy.find("<B").unwrap();
        let b_source = source.find("<B").unwrap();
        let lines = Lines::of(&copy);
        let (line, column) = lines.position(&copy, b_copy);
        assert_eq!(
            map.position(line, column),
            Lines::of(source).position(source, b_source)
        );
        // Inside the replaced range: its start.
        let inside = copy.find("longer").unwrap();
        let (line, column) = lines.position(&copy, inside);
        assert_eq!(map.position(line, column), (1, 8));
        // Before it: unchanged.
        assert_eq!(map.position(1, 1), (1, 1));
        // What the copy appends: the source's end.
        let appended = copy.find("import").unwrap();
        let (line, column) = lines.position(&copy, appended);
        assert_eq!(
            map.position(line, column),
            Lines::of(source).position(source, source.len())
        );
    }

    #[test]
    fn lines_answer_as_the_position_function_does() {
        let text = "a𝒳b\n\n가나\r\nend";
        let lines = Lines::of(text);
        for (offset, _) in text.char_indices().chain([(text.len(), ' ')]) {
            let p = lines.position(text, offset);
            assert_eq!(p, position(text, offset), "{offset}");
            assert_eq!(lines.offset(text, p.0, p.1), Some(offset), "{offset}");
        }
    }
}
