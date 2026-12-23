//! A source position of the last build placed in the files as they are now: moved over the
//! edits made since, and dropped where an edit went through it.

use std::ops::Range;
use std::sync::Arc;

use typecore_author::StructureIndex;
use typecore_registry::{Diagnostic, Source};

use crate::snapshot::Snapshot;
use crate::{Documents, LspProduct, shift, source_range};

/// The file a diagnostic is shown in: where it was written, or the entry module `entry` for
/// one no source states.
pub(crate) fn file_of<'d>(d: &'d Diagnostic, entry: &'d str) -> &'d str {
    d.source.as_ref().map_or(entry, |s| s.file.as_str())
}

/// Where a source of the last build is in the text of its file now: its byte range, moved
/// over the edits since the build; none where an edit went through it.
pub fn current<P: LspProduct>(
    docs: &Documents<P>,
    snapshot: &Snapshot<P>,
    source: &Source,
) -> Option<Range<usize>> {
    let edits = docs.edits_since(&source.file, snapshot.generation);
    let range = match snapshot.text(&source.file) {
        Some(built) => source_range(built, source)?,
        // A file that is not a module (the document's declarations) is not built from; its
        // positions count in it as it is.
        None => source_range(&docs.text(&source.file)?, source)?,
    };
    let start = shift(&edits, range.start)?;
    let end = shift(&edits, range.end)?;
    Some(start..end.max(start))
}

/// The element a source of the last build starts, in its file now: its whole range and its
/// tag name range, where the same tag still starts there.
pub(crate) fn element_now<P: LspProduct>(
    docs: &mut Documents<P>,
    snapshot: &Snapshot<P>,
    source: &Source,
) -> Option<(usize, Arc<StructureIndex>)> {
    let range = current(docs, snapshot, source)?;
    let index = docs.index(&source.file)?;
    let i = index.element_starting_at(range.start)?;
    // The tag must be the one the build saw: an edit before it may have moved another
    // element to the same place.
    let built = snapshot.text(&source.file)?;
    let built_start = source_range(built, source)?.start;
    let name = &index.elements[i].ranges.name;
    built[built_start..]
        .strip_prefix('<')
        .is_some_and(|rest| rest.starts_with(name.as_str()))
        .then_some((i, index))
}

/// Where a record is shown in its file now: the attribute of its prop or its element's tag
/// name, where its element still starts where the build put it; its own range for a record
/// that is not about an element (a syntax error, the declarations file); none where an edit
/// went through it.
pub(crate) fn range_of<P: LspProduct>(
    docs: &mut Documents<P>,
    snapshot: &Snapshot<P>,
    d: &Diagnostic,
) -> Option<Range<usize>> {
    let Some(source) = &d.source else {
        return Some(0..0);
    };
    if d.element.is_none() || snapshot.text(&source.file).is_none() {
        return current(docs, snapshot, source);
    }
    if let Some((i, index)) = element_now(docs, snapshot, source) {
        let e = &index.elements[i].ranges;
        let attribute = d.prop.as_deref().and_then(|p| e.attribute(p));
        return Some(attribute.map_or(e.name_range.clone(), |a| a.range.clone()));
    }
    // A record of an element in a file that does not parse now waits there for the next
    // build; in a file that parses, its element is gone.
    let range = current(docs, snapshot, source)?;
    let broken = docs
        .open
        .get(&source.file)
        .is_some_and(|o| !o.syntax.is_empty());
    broken.then_some(range)
}
