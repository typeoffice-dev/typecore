//! Whether an element holds content kept as written.

use slideglance_ooxml::Unknown;

/// A model value's `walk`: it calls its argument with the undeclared content of the value
/// and of every descendant.
pub(crate) type Walk<'w> = &'w dyn Fn(&mut dyn FnMut(&'static str, &Unknown));

/// Whether the value `walk` walks, or anything inside it, holds an element the schema does
/// not declare there, kept as written: the content a document module writes as `Preserved`, and
/// alternate content the model keeps whole.
pub(crate) fn preserved(walk: Walk<'_>) -> bool {
    let mut found = false;
    walk(&mut |_, unknown| found |= !unknown.children.is_empty());
    found
}
