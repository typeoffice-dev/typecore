//! A held module index brought to the text a move of one written child made, without a parse:
//! the patches of [`move_written`](crate::edit::move_written) within one module take the
//! element out of the lines it stood on alone and put the same bytes at a place among the
//! children of an element in the same scope. Every range of the index moves with the text in
//! place, the element's own by one offset, the elements keep their order but the moved ones,
//! and only the text children around the two places are read again. Patches that take written
//! children out or put new ones in are followed by the splice of `spliced.rs`; any other patch
//! is answered with none, and its owner parses the module again.

use std::ops::Range;
use std::sync::Arc;

use super::IndexedModule;
use super::module::is_written;
use crate::edit::Patch;
use crate::find::{ChildPart, ElementRanges, Literal, LiteralRange, Value};

/// Whitespace a moved element's lines and its new place hold around it.
fn blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// Where a byte of the text before the move stands after it.
pub(super) struct Shift {
    /// The bytes taken out: the element's lines.
    removed: Range<usize>,
    /// The byte the new text is put at, in the text before the move.
    at: usize,
    /// The length of the text put there.
    inserted: usize,
    /// The element moved.
    element: Range<usize>,
    /// Where the element starts after the move.
    moved_to: usize,
}

impl Shift {
    /// The bytes `removed` taken out, nothing put in.
    pub(super) fn removal(removed: Range<usize>) -> Shift {
        Shift {
            at: removed.start,
            removed,
            inserted: 0,
            element: 0..0,
            moved_to: 0,
        }
    }

    /// `inserted` bytes put at `at`, nothing taken out.
    pub(super) fn insertion(at: usize, inserted: usize) -> Shift {
        Shift {
            removed: at..at,
            at,
            inserted,
            element: 0..0,
            moved_to: 0,
        }
    }

    /// The bytes from `from` on moved to start at `to`: a text parsed on its own put into a
    /// module.
    pub(super) fn from(from: usize, to: usize) -> Shift {
        Shift {
            removed: 0..0,
            at: usize::MAX,
            inserted: 0,
            element: from..usize::MAX,
            moved_to: to,
        }
    }

    /// `x` outside the moved element, before the insertion is counted: a byte inside the
    /// taken lines stands where they were.
    fn base(&self, x: usize) -> usize {
        let r = &self.removed;
        if x <= r.start {
            x
        } else if x >= r.end {
            x - (r.end - r.start)
        } else {
            r.start
        }
    }

    fn moved(&self, x: usize) -> usize {
        x - self.element.start + self.moved_to
    }

    /// The new place of a range's start: a start at the insertion point stands after the text
    /// put there.
    pub(super) fn start(&self, x: usize) -> usize {
        if self.element.start <= x && x < self.element.end {
            return self.moved(x);
        }
        self.base(x) + if x >= self.at { self.inserted } else { 0 }
    }

    /// The new place of a range's end: an end at the insertion point stands before the text
    /// put there.
    pub(super) fn end(&self, x: usize) -> usize {
        if self.element.start < x && x <= self.element.end {
            return self.moved(x);
        }
        self.base(x) + if x > self.at { self.inserted } else { 0 }
    }

    pub(super) fn range(&self, r: &mut Range<usize>) {
        if r.start >= r.end {
            let at = self.start(r.start);
            *r = at..at;
        } else {
            *r = self.start(r.start)..self.end(r.end);
        }
    }

    pub(super) fn value(&self, v: &mut Value) {
        match v {
            Value::Literal(l) => self.range(&mut l.range),
            Value::Object { range, entries } => {
                self.range(range);
                for (_, v) in entries {
                    self.value(v);
                }
            }
            Value::Array { range, items } => {
                self.range(range);
                for v in items {
                    self.value(v);
                }
            }
            Value::Element(range) | Value::Computed(range) => self.range(range),
        }
    }

    fn part(&self, p: &mut ChildPart) {
        match p {
            ChildPart::Text(t) => self.range(&mut t.range),
            ChildPart::Expression { range, value } => {
                self.range(range);
                self.value(value);
            }
            ChildPart::Element(range) => self.range(range),
        }
    }

    pub(super) fn ranges(&self, e: &mut ElementRanges) {
        self.range(&mut e.range);
        self.range(&mut e.name_range);
        for a in &mut e.attributes {
            self.range(&mut a.range);
            if let Some(v) = &mut a.value {
                self.value(v);
            }
        }
        if let Some(c) = &mut e.children {
            self.range(c);
        }
        for t in &mut e.texts {
            self.range(&mut t.range);
        }
        for p in &mut e.parts {
            self.part(p);
        }
    }
}

/// The patch that takes bytes out and the one that puts text in, of a move within `file`.
fn move_patches<'p>(file: &str, patches: &'p [Patch]) -> Option<(&'p Patch, &'p Patch)> {
    let [a, b] = patches else {
        return None;
    };
    if [a, b].iter().any(|p| p.file != file || p.create) {
        return None;
    }
    let is_removal = |p: &Patch| p.text.is_empty() && !p.range.is_empty();
    let is_insertion = |p: &Patch| p.range.is_empty() && !p.text.is_empty();
    if is_removal(a) && is_insertion(b) {
        Some((a, b))
    } else if is_removal(b) && is_insertion(a) {
        Some((b, a))
    } else {
        None
    }
}

/// What a move of one written child changes in a module's index, read before any of it
/// changes.
struct Move {
    shift: Shift,
    /// The moved element and the elements inside it: `first..end` of the elements.
    first: usize,
    end: usize,
    /// Where the moved elements start among the elements after the move.
    to_index: usize,
    /// The element the moved one was a child of, and the one it is a child of after.
    from: usize,
    to: usize,
    /// The text put in, with the byte it is put at.
    insertion: (usize, String),
}

impl IndexedModule {
    /// The index of the text `patches` make of this module's, when they are a move of one
    /// element written as a child of its own (the patches
    /// [`move_written`](crate::edit::move_written) answers within one module): the element's
    /// lines taken out, and the same bytes put among the children of an element that reaches
    /// the element's old parent through elements written as children (so every name in the
    /// element reads the same binding), or a splice: written children taken out of the lines
    /// they stood on alone, elements with none inside them put among an element's children,
    /// and import declarations put after the module's imports, each patch standing before the
    /// one before it. Equal to [`IndexedModule::new`] of that text; none for any other patches.
    /// [`IndexedModule::patch`] does the same to an index held alone, without a copy.
    #[must_use]
    pub fn patched(&self, patches: &[Patch]) -> Option<IndexedModule> {
        let Some(planned) = self.move_of(patches) else {
            return self.spliced(patches);
        };
        let mut out = self.clone();
        out.apply(planned);
        Some(out)
    }

    /// [`IndexedModule::patched`] in place: whether `patches` are such a move or splice, and
    /// the index was brought to their text. An index they are not is left as it was.
    pub fn patch(&mut self, patches: &[Patch]) -> bool {
        match self.move_of(patches) {
            Some(planned) => {
                self.apply(planned);
                true
            }
            None => self.splice(patches),
        }
    }

    /// The move `patches` make, when they are one this index can follow.
    fn move_of(&self, patches: &[Patch]) -> Option<Move> {
        let (removal, insertion) = move_patches(&self.file, patches)?;
        let text = &*self.text;
        let removed = removal.range.clone();
        let at = insertion.range.start;
        if removed.end > text.len() || at > text.len() || (removed.start < at && at < removed.end) {
            return None;
        }
        let elements = &self.index.elements;
        // The element: the outermost one the taken bytes hold, with nothing but whitespace
        // around it.
        let first = elements.partition_point(|e| e.ranges.range.start < removed.start);
        let moving = elements.get(first)?.ranges.range.clone();
        if moving.end > removed.end
            || text.get(removed.clone())?.trim_matches(blank) != text.get(moving.clone())?
        {
            return None;
        }
        let from = self.written_parent(first)?;
        let lead = insertion.text.len() - insertion.text.trim_start_matches(blank).len();
        if insertion.text.trim_matches(blank) != &text[moving.clone()] {
            return None;
        }
        let to = self.holder_of(at)?;
        if !self.same_scope(from, to) {
            return None;
        }
        // The element and the elements inside it, which stand together in source order.
        let end = first + elements[first..].partition_point(|e| e.ranges.range.start < moving.end);
        let at_new = if at >= removed.end {
            at - (removed.end - removed.start)
        } else {
            at
        };
        // The moved elements stand before the first other element that starts at the
        // insertion point or after it.
        let starting_before = elements.partition_point(|e| e.ranges.range.start < at);
        let to_index = if starting_before <= first {
            starting_before
        } else {
            starting_before - (end - first)
        };
        Some(Move {
            shift: Shift {
                removed,
                at,
                inserted: insertion.text.len(),
                element: moving,
                moved_to: at_new + lead,
            },
            first,
            end,
            to_index,
            from,
            to,
            insertion: (at, insertion.text.clone()),
        })
    }

    /// Brings the index to the text of `planned`.
    fn apply(&mut self, planned: Move) {
        let Move {
            ref shift,
            first,
            end,
            to_index,
            from,
            to,
            insertion: (at, ref inserted),
        } = planned;
        let removed = shift.removed.clone();
        let old_text = Arc::clone(&self.text);
        let mut text = String::with_capacity(old_text.len() + inserted.len());
        if at < removed.start {
            text.push_str(&old_text[..at]);
            text.push_str(inserted);
            text.push_str(&old_text[at..removed.start]);
            text.push_str(&old_text[removed.end..]);
        } else {
            text.push_str(&old_text[..removed.start]);
            text.push_str(&old_text[removed.end..at]);
            text.push_str(inserted);
            text.push_str(&old_text[at..]);
        }
        let text: Arc<str> = text.into();

        // The holders' text children around the two places are read again from the new text:
        // they and the moved element leave the holders' children before every range moves.
        let moving = shift.element.clone();
        let at_new = shift.base(at);
        let near = |holder: usize, r: &Range<usize>| {
            (holder == from && r.start <= removed.end && removed.start <= r.end)
                || (holder == to && r.start <= at && at <= r.end)
        };
        let mut zones_of: Vec<(usize, Vec<Range<usize>>)> = Vec::new();
        for holder in [from, to] {
            if zones_of.iter().any(|(h, _)| *h == holder) {
                continue;
            }
            let ranges = &mut self.index.elements[holder].ranges;
            let gone: Vec<Range<usize>> = ranges
                .parts
                .iter()
                .filter_map(|p| match p {
                    ChildPart::Text(t) if near(holder, &t.range) => Some(t.range.clone()),
                    _ => None,
                })
                .collect();
            let mut zones: Vec<Range<usize>> = gone
                .iter()
                .map(|r| {
                    let mut r = r.clone();
                    shift.range(&mut r);
                    r
                })
                .collect();
            if holder == to {
                zones.push(at_new..at_new + inserted.len());
            }
            ranges.parts.retain(|p| match p {
                ChildPart::Text(t) => !gone.contains(&t.range),
                ChildPart::Element(r) => *r != moving,
                ChildPart::Expression { .. } => true,
            });
            ranges.texts.retain(|t| !gone.contains(&t.range));
            self.written[holder].retain(|r| !gone.contains(r) && *r != moving);
            zones_of.push((holder, zones));
        }
        // The holder's children hold the text put at either of their ends.
        let to_children = self.index.elements[to]
            .ranges
            .children
            .as_ref()
            .map(|c| shift.end(c.start)..shift.start(c.end));

        for e in &mut self.index.elements {
            shift.ranges(&mut e.ranges);
        }
        for written in &mut self.written {
            for r in written.iter_mut() {
                shift.range(r);
            }
        }
        let mut moved_range = moving.clone();
        shift.range(&mut moved_range);
        for (holder, zones) in zones_of {
            let element = (holder == to).then(|| moved_range.clone());
            let mut added = texts_in(&text, &zones, element.as_slice());
            if let Some(element) = element {
                added.push(ChildPart::Element(element));
            }
            let ranges = &mut self.index.elements[holder].ranges;
            if holder == to {
                ranges.children.clone_from(&to_children);
            }
            let written = &mut self.written[holder];
            for part in added {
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

        // The moved elements take their new place in the order; every index named moves too.
        let n = end - first;
        if to_index < first {
            self.index.elements[to_index..end].rotate_right(n);
            self.written[to_index..end].rotate_right(n);
        } else if to_index > first {
            self.index.elements[first..to_index + n].rotate_left(n);
            self.written[first..to_index + n].rotate_left(n);
        }
        let moved_root = to_index;
        let to_new = planned_renumber(first, end, to_index, to);
        for (i, e) in self.index.elements.iter_mut().enumerate() {
            if i == moved_root {
                e.parent = Some(to_new);
            } else if let Some(p) = &mut e.parent {
                *p = planned_renumber(first, end, to_index, *p);
            }
        }
        for c in &mut self.index.components {
            shift.range(&mut c.range);
            if let Some(root) = &mut c.root {
                *root = planned_renumber(first, end, to_index, *root);
            }
            if let Some(children) = &mut c.children {
                *children = planned_renumber(first, end, to_index, *children);
            }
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
        self.set_text(text);
    }

    /// The element among whose children byte `at` stands, between two of them or at either
    /// end: none when `at` is inside an element's tag or inside a `{...}` child.
    pub(super) fn holder_of(&self, at: usize) -> Option<usize> {
        let elements = &self.index.elements;
        let mut candidate = elements
            .partition_point(|e| e.ranges.range.start < at)
            .checked_sub(1)?;
        loop {
            let e = &elements[candidate].ranges;
            if e.range.start < at && at < e.range.end {
                break;
            }
            candidate = elements[candidate].parent?;
        }
        let e = &elements[candidate].ranges;
        let children = e.children.as_ref()?;
        if at < children.start || children.end < at {
            return None;
        }
        // Inside a child element or expression is not among the children.
        let inside = e.parts.iter().any(|p| match p {
            ChildPart::Text(_) => false,
            ChildPart::Element(r) | ChildPart::Expression { range: r, .. } => {
                r.start < at && at < r.end
            }
        });
        (!inside).then_some(candidate)
    }

    /// Whether elements `a` and `b` reach one element through elements written as children
    /// of their own, so that names inside either read the same bindings.
    fn same_scope(&self, a: usize, b: usize) -> bool {
        let chain = |mut at: usize| {
            let mut out = vec![at];
            while let Some(parent) = self.written_parent(at) {
                out.push(parent);
                at = parent;
            }
            out
        };
        let from_a = chain(a);
        chain(b).iter().any(|x| from_a.contains(x))
    }
}

/// The new place of element `i` once the elements `first..end` stand at `to_index`.
fn planned_renumber(first: usize, end: usize, to_index: usize, i: usize) -> usize {
    let n = end - first;
    if (first..end).contains(&i) {
        i - first + to_index
    } else if to_index < first && (to_index..first).contains(&i) {
        i + n
    } else if to_index > first && (end..to_index + n).contains(&i) {
        i - n
    } else {
        i
    }
}

/// The text children the zones of `text` hold outside `covered`: each stretch of a zone that
/// no covered range takes.
pub(super) fn texts_in(
    text: &str,
    zones: &[Range<usize>],
    covered: &[Range<usize>],
) -> Vec<ChildPart> {
    let mut zones: Vec<Range<usize>> = zones.to_vec();
    zones.sort_by_key(|z| z.start);
    // Zones that touch are one stretch of text.
    let mut merged: Vec<Range<usize>> = Vec::new();
    for z in zones {
        match merged.last_mut() {
            Some(last) if z.start <= last.end => last.end = last.end.max(z.end),
            _ => merged.push(z),
        }
    }
    let mut out = Vec::new();
    for zone in merged {
        let mut from = zone.start;
        for c in covered
            .iter()
            .filter(|c| c.start < zone.end && zone.start < c.end)
        {
            if c.start > from {
                out.push(from..c.start);
            }
            from = from.max(c.end);
        }
        if zone.end > from {
            out.push(from..zone.end);
        }
    }
    out.into_iter()
        .map(|r| {
            ChildPart::Text(LiteralRange {
                value: Literal::String(text[r.clone()].to_string()),
                range: r,
            })
        })
        .collect()
}
