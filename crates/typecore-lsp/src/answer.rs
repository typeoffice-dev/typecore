//! What a query answers: places as document paths and byte ranges of the text as it is now, and
//! why a query gives none. The server turns them into protocol positions and error codes; a
//! program in the same process reads them as they are.

use std::ops::Range;

use typecore_model::language::Said;

/// A range of a module of the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub path: String,
    pub range: Range<usize>,
}

/// The bytes `range` of a text replaced with `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChange {
    pub range: Range<usize>,
    pub text: String,
}

/// Why a query has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusalKind {
    /// The position or the request holds nothing the query answers.
    Invalid,
    /// The document changed or is not built yet: asking again may answer.
    Changed,
    /// The document cannot answer it as it is.
    Failed,
}

/// Why a query has no answer, and the words that say it.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub kind: RefusalKind,
    pub said: Said,
}

impl Refusal {
    pub fn new(kind: RefusalKind, said: Said) -> Self {
        Refusal { kind, said }
    }
}
