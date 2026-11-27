//! A held module index brought to the text of a page list edit that takes written children out
//! or puts new ones in, without a parse of the module: each patch takes one element written as
//! a child of its own out of the lines it stood on alone, puts one element written with no
//! element inside it among the children of an element, or adds an import declaration after
//! the module's imports. The patches stand from the module's end back, each against the text
//! the ones before it left, as a command hands them to the session; every range of the index
//! moves with the text, only the text children around each place are read again, and only the
//! text a patch puts in is parsed (an element with the import that binds its name, or the
//! import alone). Any other patch is answered with none, and its owner parses the module again.

use std::ops::Range;
use std::sync::Arc;

use super::module::is_written;
use super::patched::{Shift, texts_in};
use super::{ImportBinding, IndexedElement, IndexedModule};
use crate::edit::Patch;
use crate::find::ChildPart;

/// Whitespace around a taken or a put element.
fn blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// One patch of a splice, checked against the index before any of them changes it.
enum Step {
    /// The element `first` and the `count` elements inside it taken out with `removed`, the
    /// lines it stood on alone; `holder` wrote it as a child.
    Remove {
        removed: Range<usize>,
        first: usize,
        end: usize,
        holder: usize,
    },
    /// `text` put at `at` among the children of `holder`, holding the one element `element`
    /// (made from the parse of the put text) after `lead` bytes of whitespace.
    Insert {
        at: usize,
        text: String,
        lead: usize,
        holder: usize,
        element: Box<IndexedElement>,
        written: Vec<Range<usize>>,
    },
    /// An import declaration `text` put at `at`, between the module's statements, binding
    /// `bindings` (ranges counted from the put text's start).
    Import {
        at: usize,
        text: String,
        bindings: Vec<ImportBinding>,
    },
}

impl Step {
    /// The byte the step's patch starts at.
    fn start(&self) -> usize {
        match self {
            Step::Remove { removed, .. } => removed.start,
            Step::Insert { at, .. } | Step::Import { at, .. } => *at,
        }
    }
}

/// The local name an element's tag starts with (`C` of `<C.Shape>`).
fn tag_local(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

impl IndexedModule {
    /// The index of the text `patches` make of this module's, when they are a splice it can
    /// follow (see the module's documentation); none for any other patches. Equal to
    /// [`IndexedModule::new`] of that text.
    pub(super) fn spliced(&self, patches: &[Patch]) -> Option<IndexedModule> {
        let steps = self.splice_of(patches)?;
        let mut out = self.clone();
        out.apply_splice(steps);
        Some(out)
    }

    /// [`IndexedModule::spliced`] in place: whether the patches were such a splice, the index
    /// brought to their text. An index they are not is left as it was.
    pub(super) fn splice(&mut self, patches: &[Patch]) -> bool {
        match self.splice_of(patches) {
            Some(steps) => {
                self.apply_splice(steps);
                true
            }
            None => false,
        }
    }

    /// The steps of `patches`, checked against the index as it is. Each patch stands before
    /// the one before it, so its range reads the text as it is now and the elements it names
    /// keep their places while the patches after it in the text are applied.
    fn splice_of(&self, patches: &[Patch]) -> Option<Vec<Step>> {
        if patches.is_empty() {
            return None;
        }
        let text = &*self.text;
        let mut steps = Vec::with_capacity(patches.len());
        let mut imported: Vec<usize> = Vec::new();
        for (i, patch) in patches.iter().enumerate() {
            if patch.file != self.file || patch.create || patch.range.end > text.len() {
                return None;
            }
            if let Some(Patch { range, .. }) = i.checked_sub(1).map(|j| &patches[j])
                && patch.range.end > range.start
            {
                return None;
            }
            let step = match (patch.range.is_empty(), patch.text.is_empty()) {
                (false, true) => self.removal(&patch.range)?,
                (true, false) if patch.text.trim_start_matches(blank).starts_with("import ") => {
                    imported.push(i);
                    self.import_step(patch)?
                }
                (true, false) => self.insertion(patch, patches)?,
                _ => return None,
            };
            steps.push(step);
        }
        // An import put in must bind no name an element of the module already names: that
        // element's tag would change with it.
        let bound: Vec<&str> = imported
            .iter()
            .filter_map(|&i| match &steps[i] {
                Step::Import { bindings, .. } => Some(bindings),
                _ => None,
            })
            .flatten()
            .map(|b| b.local.as_str())
            .collect();
        if !bound.is_empty()
            && self
                .index
                .elements
                .iter()
                .any(|e| bound.contains(&tag_local(&e.ranges.name)))
        {
            return None;
        }
        Some(steps)
    }

    /// The step that takes out `removed`: the lines one written child stands on alone.
    fn removal(&self, removed: &Range<usize>) -> Option<Step> {
        let text = &*self.text;
        let elements = &self.index.elements;
        let first = elements.partition_point(|e| e.ranges.range.start < removed.start);
        let taken = elements.get(first)?.ranges.range.clone();
        if taken.end > removed.end
            || text.get(removed.clone())?.trim_matches(blank) != text.get(taken.clone())?
        {
            return None;
        }
        let holder = self.written_parent(first)?;
        let end = first + elements[first..].partition_point(|e| e.ranges.range.start < taken.end);
        // A component whose root or `{children}` holder goes with the element is not a page
        // list's child.
        let gone = |i: usize| (first..end).contains(&i);
        if self
            .index
            .components
            .iter()
            .any(|c| c.root.is_some_and(gone) || c.children.is_some_and(gone))
        {
            return None;
        }
        Some(Step::Remove {
            removed: removed.clone(),
            first,
            end,
            holder,
        })
    }

    /// The step that puts `patch`'s text, one element with nothing but whitespace around it,
    /// among the children of the element its place stands in. The element is parsed with the
    /// import declaration that binds its tag's name, from the module or from the import
    /// `patches` put in.
    fn insertion(&self, patch: &Patch, patches: &[Patch]) -> Option<Step> {
        let at = patch.range.start;
        let holder = self.holder_of(at)?;
        let element_text = patch.text.trim_matches(blank);
        let lead = patch.text.len() - patch.text.trim_start_matches(blank).len();
        let name = element_text
            .strip_prefix('<')?
            .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .next()?;
        let local = tag_local(name);
        let binding = self
            .index
            .imports
            .iter()
            .find(|i| i.local == local)
            .map(|i| self.text.get(i.range.clone()).map(str::to_string))
            .or_else(|| {
                patches.iter().find_map(|p| {
                    let put = p.text.trim_matches(blank);
                    (put.starts_with("import ") && put.contains(local))
                        .then(|| Some(put.to_string()))
                })
            })??;
        let prefix = format!("{binding}\nexport default (\n");
        let snippet = format!("{prefix}{element_text}\n);\n");
        let parsed =
            IndexedModule::new("splice.tsx", Arc::from(snippet.as_str()), self.product).ok()?;
        // One element and none inside it, starting where the put element does, bound by the
        // import parsed with it.
        let [element] = parsed.index.elements.as_slice() else {
            return None;
        };
        if element.ranges.range != (prefix.len()..prefix.len() + element_text.len())
            || element.in_prop
            || matches!(element.tag, super::Tag::Opaque | super::Tag::Local(_))
        {
            return None;
        }
        // Where the element stands in the text once put: its bytes move by `delta`.
        let start = at + lead;
        let mut element = element.clone();
        let shift = Shift::from(prefix.len(), start);
        shift.ranges(&mut element.ranges);
        element.parent = Some(holder);
        let mut written = parsed.written_children(0).to_vec();
        for r in &mut written {
            shift.range(r);
        }
        Some(Step::Insert {
            at,
            text: patch.text.clone(),
            lead,
            holder,
            element: Box::new(element),
            written,
        })
    }

    /// The step that puts the import declaration `patch` writes after an import of the module
    /// (or at its start, when it has none).
    fn import_step(&self, patch: &Patch) -> Option<Step> {
        let at = patch.range.start;
        let imports = &self.index.imports;
        let after_import = imports.iter().any(|i| i.range.end == at);
        if !(after_import || (imports.is_empty() && at == 0)) {
            return None;
        }
        let put = patch.text.trim_matches(blank);
        let lead = patch.text.len() - patch.text.trim_start_matches(blank).len();
        let parsed = super::index("splice.tsx", put, self.product).ok()?;
        if !parsed.elements.is_empty()
            || !parsed.components.is_empty()
            || !parsed.declarations.is_empty()
            || parsed.imports.is_empty()
        {
            return None;
        }
        let bindings = parsed
            .imports
            .into_iter()
            .map(|mut b| {
                b.range = b.range.start + lead..b.range.end + lead;
                b
            })
            .collect();
        Some(Step::Import {
            at,
            text: patch.text.clone(),
            bindings,
        })
    }

    /// Applies the steps in order, each to the text the ones before it left.
    fn apply_splice(&mut self, steps: Vec<Step>) {
        for step in steps {
            debug_assert!(step.start() <= self.text.len());
            match step {
                Step::Remove {
                    removed,
                    first,
                    end,
                    holder,
                } => self.take_out(&removed, first, end, holder),
                Step::Insert {
                    at,
                    text,
                    lead,
                    holder,
                    element,
                    written,
                } => self.put_in(at, &text, lead, holder, *element, written),
                Step::Import { at, text, bindings } => self.import_in(at, &text, bindings),
            }
        }
    }

    /// The text with `range` replaced by `put`.
    fn replaced(&self, range: &Range<usize>, put: &str) -> Arc<str> {
        let old = &*self.text;
        let mut text = String::with_capacity(old.len() + put.len() - range.len().min(old.len()));
        text.push_str(&old[..range.start]);
        text.push_str(put);
        text.push_str(&old[range.end..]);
        text.into()
    }

    /// Moves every range of the index by `shift`.
    fn shift_all(&mut self, shift: &Shift) {
        for e in &mut self.index.elements {
            shift.ranges(&mut e.ranges);
        }
        for written in &mut self.written {
            for r in written.iter_mut() {
                shift.range(r);
            }
        }
        for c in &mut self.index.components {
            shift.range(&mut c.range);
        }
        for i in &mut self.index.imports {
            shift.range(&mut i.range);
        }
        for d in &mut self.index.declarations {
            shift.range(&mut d.range);
            if let Some(v) = &mut d.value {
                shift.value(v);
            }
        }
    }

    /// Takes the text children of `holder` that touch `place` out of it; answers their
    /// ranges, which [`IndexedModule::read_texts`] reads again once every range moved.
    fn texts_touching(&mut self, holder: usize, place: &Range<usize>) -> Vec<Range<usize>> {
        let ranges = &mut self.index.elements[holder].ranges;
        let gone: Vec<Range<usize>> = ranges
            .parts
            .iter()
            .filter_map(|p| match p {
                ChildPart::Text(t) if t.range.start <= place.end && place.start <= t.range.end => {
                    Some(t.range.clone())
                }
                _ => None,
            })
            .collect();
        ranges.parts.retain(|p| match p {
            ChildPart::Text(t) => !gone.contains(&t.range),
            _ => true,
        });
        ranges.texts.retain(|t| !gone.contains(&t.range));
        self.written[holder].retain(|r| !gone.contains(r));
        gone
    }

    /// Reads the text children of `holder` in `zones` of the new text, outside `covered`, and
    /// puts them and the parts `added` among its children in source order.
    fn read_texts(
        &mut self,
        holder: usize,
        zones: &[Range<usize>],
        covered: &[Range<usize>],
        added: Vec<ChildPart>,
    ) {
        let mut parts = texts_in(&self.text, zones, covered);
        parts.extend(added);
        let ranges = &mut self.index.elements[holder].ranges;
        let written = &mut self.written[holder];
        for part in parts {
            let start = part.range().start;
            if is_written(&part) {
                let i = written.partition_point(|r| r.start < start);
                written.insert(i, part.range());
            }
            if let ChildPart::Text(t) = &part {
                let i = ranges.texts.partition_point(|l| l.range.start < start);
                ranges.texts.insert(i, t.clone());
            }
            let i = ranges.parts.partition_point(|p| p.range().start < start);
            ranges.parts.insert(i, part);
        }
    }

    /// Takes the element `first` (and the elements `first + 1..end` inside it) out with the
    /// lines `removed`.
    fn take_out(&mut self, removed: &Range<usize>, first: usize, end: usize, holder: usize) {
        let taken = self.index.elements[first].ranges.range.clone();
        let text = self.replaced(removed, "");
        let gone = self.texts_touching(holder, removed);
        {
            let ranges = &mut self.index.elements[holder].ranges;
            ranges
                .parts
                .retain(|p| !matches!(p, ChildPart::Element(r) if *r == taken));
            self.written[holder].retain(|r| *r != taken);
        }
        let shift = Shift::removal(removed.clone());
        let zones: Vec<Range<usize>> = gone
            .iter()
            .map(|r| {
                let mut r = r.clone();
                shift.range(&mut r);
                r
            })
            .collect();
        self.index.elements.drain(first..end);
        self.written.drain(first..end);
        let n = end - first;
        let renumber = |i: &mut usize| {
            if *i >= end {
                *i -= n;
            }
        };
        for e in &mut self.index.elements {
            if let Some(p) = &mut e.parent {
                renumber(p);
            }
        }
        for c in &mut self.index.components {
            if let Some(root) = &mut c.root {
                renumber(root);
            }
            if let Some(children) = &mut c.children {
                renumber(children);
            }
        }
        self.shift_all(&shift);
        self.set_text(text);
        self.read_texts(holder, &zones, &[], Vec::new());
    }

    /// Puts `put` at `at`, its element `element` (with the children it writes, `written`)
    /// standing `lead` bytes into it, among the children of `holder`.
    fn put_in(
        &mut self,
        at: usize,
        put: &str,
        lead: usize,
        holder: usize,
        element: IndexedElement,
        written: Vec<Range<usize>>,
    ) {
        let text = self.replaced(&(at..at), put);
        let gone = self.texts_touching(holder, &(at..at));
        let shift = Shift::insertion(at, put.len());
        let mut zones: Vec<Range<usize>> = gone
            .iter()
            .map(|r| {
                let mut r = r.clone();
                shift.range(&mut r);
                r
            })
            .collect();
        zones.push(at..at + put.len());
        // The holder's children take the text put at either of their ends.
        let children = self.index.elements[holder]
            .ranges
            .children
            .as_ref()
            .map(|c| shift.end(c.start)..shift.start(c.end));
        let index = self
            .index
            .elements
            .partition_point(|e| e.ranges.range.start < at);
        self.shift_all(&shift);
        let renumber = |i: &mut usize| {
            if *i >= index {
                *i += 1;
            }
        };
        for e in &mut self.index.elements {
            if let Some(p) = &mut e.parent {
                renumber(p);
            }
        }
        for c in &mut self.index.components {
            if let Some(root) = &mut c.root {
                renumber(root);
            }
            if let Some(c) = &mut c.children {
                renumber(c);
            }
        }
        let range = element.ranges.range.clone();
        debug_assert_eq!(range.start, at + lead);
        self.index.elements.insert(index, element);
        self.written.insert(index, written);
        self.index.elements[holder].ranges.children = children;
        self.set_text(text);
        self.read_texts(
            holder,
            &zones,
            std::slice::from_ref(&range),
            vec![ChildPart::Element(range.clone())],
        );
    }

    /// Puts the import declaration `put` at `at`, binding `bindings`.
    fn import_in(&mut self, at: usize, put: &str, bindings: Vec<ImportBinding>) {
        let text = self.replaced(&(at..at), put);
        let shift = Shift::insertion(at, put.len());
        self.shift_all(&shift);
        let i = self.index.imports.partition_point(|b| b.range.start < at);
        for (k, mut b) in bindings.into_iter().enumerate() {
            b.range = b.range.start + at..b.range.end + at;
            self.index.imports.insert(i + k, b);
        }
        self.set_text(text);
    }
}
