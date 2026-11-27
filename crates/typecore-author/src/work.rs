//! What the parses of module text cost on one thread: a caller counts what one command or one
//! lookup parsed by the difference of two readings. Counted where a module's text is parsed
//! for its structure ([`index`](crate::index)) and for an edit ([`edit`](crate::edit)); nothing
//! in the build reads it.

use std::cell::Cell;

/// The parses counted on one thread so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParseWork {
    /// Module texts parsed.
    pub parses: u64,
    /// The bytes of the texts parsed.
    pub bytes: u64,
}

thread_local! {
    static WORK: Cell<ParseWork> = const { Cell::new(ParseWork { parses: 0, bytes: 0 }) };
}

/// The parses counted on the calling thread so far.
#[must_use]
pub fn parse_work() -> ParseWork {
    WORK.with(Cell::get)
}

/// Counts one parse of `source`.
pub(crate) fn parsing(source: &str) {
    WORK.with(|w| {
        let mut work = w.get();
        work.parses += 1;
        work.bytes += source.len() as u64;
        w.set(work);
    });
}
