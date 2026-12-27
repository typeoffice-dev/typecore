//! Element identity and links: which deck element a group draws, and where
//! a click on a group or a glyph run goes.
//!
//! A [`NodeKey`] is made by `typeslides-render` from the element's
//! provenance (the source file, the JSX element path, an explicit key, or
//! for a read deck the part name and element path), never from the order
//! the list was built in, so a key names the same element after an undo,
//! a copy or an insertion elsewhere. The raster backend keys its per-node
//! cache by it and a hit test answers with it.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU32;
use std::ops::Deref;
use std::sync::Arc;

use crate::error::DrawError;

/// The identity of the deck element a group draws.
///
/// Invariant, checked by [`NodeKey::new`]: the key is not empty. Whether a
/// key is used once in a display list is checked by its `validate`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeKey(Arc<str>);

impl NodeKey {
    /// The key `key`.
    ///
    /// # Errors
    ///
    /// [`DrawError::EmptyKey`] when `key` is empty.
    pub fn new(key: impl Into<Arc<str>>) -> Result<Self, DrawError> {
        let key = key.into();
        if key.is_empty() {
            return Err(DrawError::EmptyKey);
        }
        Ok(Self(key))
    }

    /// The key as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A move between the units of a document a link asks for. A product reads
/// its own link targets into one: TypeSlides a slide jump.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Jump {
    /// The build unit with this 1-based number in the document's order: a
    /// slide.
    Part(NonZeroU32),
    /// The unit after the one shown.
    Next,
    /// The unit before the one shown.
    Previous,
    /// The document's first unit.
    First,
    /// The document's last unit.
    Last,
    /// The end of the presentation of the document (a slide show's end).
    End,
    /// The unit shown before the one shown.
    LastViewed,
    /// A move only the product's viewer runs, by the product's own kind and
    /// number, which no backend writes: TypeSlides' custom show, played from
    /// its first slide and, with `back`, returning to the slide that held the
    /// link once it ends.
    Product {
        kind: &'static str,
        id: u32,
        back: bool,
    },
}

/// The address a link leads to, as the document states it. All that is drawn with one link shares its
/// text, so an address costs the same however many words carry it; whether it runs code is read once.
#[derive(Clone, PartialEq, Eq)]
pub struct Address {
    text: Arc<str>,
    runs_code: bool,
}

/// Schemes a viewer runs or opens as a document when a link is followed.
const UNSAFE_SCHEMES: [&str; 3] = ["javascript:", "vbscript:", "data:"];

impl Address {
    /// Whether its scheme runs code or carries a document when followed (`javascript:`,
    /// `vbscript:`, `data:`). The scheme is read as a browser reads it: spaces and control
    /// characters dropped, case ignored.
    #[must_use]
    pub fn runs_code(&self) -> bool {
        self.runs_code
    }

    /// The address as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

// Whether an address runs code follows from its text, so the text alone is shown and hashed.
impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.text, f)
    }
}

impl Hash for Address {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

impl From<Arc<str>> for Address {
    fn from(text: Arc<str>) -> Self {
        let scheme: String = text
            .chars()
            .filter(|c| !c.is_whitespace() && !c.is_control())
            .take(16)
            .collect::<String>()
            .to_ascii_lowercase();
        let runs_code = UNSAFE_SCHEMES.iter().any(|s| scheme.starts_with(s));
        Self { text, runs_code }
    }
}

impl From<&str> for Address {
    fn from(text: &str) -> Self {
        Self::from(Arc::<str>::from(text))
    }
}

impl From<String> for Address {
    fn from(text: String) -> Self {
        Self::from(Arc::<str>::from(text))
    }
}

impl Deref for Address {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

/// An action a link asks the viewer to run rather than to open. A viewer
/// never runs one: it tells the person what the link asked for. A backend
/// writes no link for it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Run {
    /// A program at this path or URL, with its arguments as the deck states
    /// them (`ppaction://program`).
    Program(Address),
    /// A macro of the deck's VBA project by name (`ppaction://macro?name=`).
    Macro(Arc<str>),
    /// An OLE verb of the object the link is on, by number
    /// (`ppaction://ole?verb=`).
    OleVerb(i32),
}

/// Where a click goes: a document's `a:hlinkClick`, resolved by render.
///
/// A move inside the document names its target as the product states it (a
/// slide part path, `../slides/slide3.xml`), which no viewer can follow;
/// render turns it into a [`Jump`] once, so the SVG writer writes a fragment
/// and the PDF writer a go-to action without reading the document.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Link {
    /// A URL as the deck states it: a web page, a file, a mail address.
    /// The display list's `validate` refuses an empty one.
    Url(Address),
    /// A move inside the document.
    Internal(Jump),
    /// A file to open in the program the system gives it, as the deck
    /// states its path (`ppaction://hlinkfile`). The display list's
    /// `validate` refuses an empty one.
    File(Address),
    /// Another document, opened at its unit `part` (1-based) when given: a
    /// presentation shown from a slide (`ppaction://hlinkpres?slideindex=`).
    /// The display list's `validate` refuses an empty path.
    Document {
        path: Address,
        part: Option<NonZeroU32>,
    },
    /// An action to run.
    Run(Run),
    /// A named place in the document: a bookmark. The display list's
    /// `validate` refuses an empty name.
    Anchor(Arc<str>),
}

impl Link {
    /// True when the link is a URL, a file or a document path that runs code
    /// or carries a document when followed ([`Address::runs_code`]), which a
    /// backend refuses to write. An action to run ([`Link::Run`]) is never
    /// written as a link at all, so it is not counted here.
    #[must_use]
    pub fn runs_code(&self) -> bool {
        let (Self::Url(url) | Self::File(url) | Self::Document { path: url, .. }) = self else {
            return false;
        };
        url.runs_code()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_carries_an_address_shares_its_text() {
        let address = Address::from("https://example.com/");
        let (word, next) = (Link::Url(address.clone()), Link::Url(address.clone()));
        let (Link::Url(a), Link::Url(b)) = (word.clone(), next) else {
            panic!("an address");
        };
        assert!(Arc::ptr_eq(&a.text, &b.text) && Arc::ptr_eq(&a.text, &address.text));
        assert_eq!(word, Link::Url("https://example.com/".into()));
    }

    #[test]
    fn a_link_that_runs_code_is_told_apart_however_it_is_spelt() {
        let url = |s: &str| Link::Url(s.into());
        assert!(url("javascript:alert(1)").runs_code());
        assert!(url("  JavaScript:alert(1)").runs_code());
        assert!(url("java\tscript:x").runs_code());
        assert!(url("data:text/html,x").runs_code());
        assert!(url("VBScript:x").runs_code());
        assert!(!url("https://example.com/javascript:").runs_code());
        assert!(!url("mailto:someone@example.com").runs_code());
        assert!(!Link::Internal(Jump::Next).runs_code());
        assert!(!Link::Anchor("javascript:x".into()).runs_code());
        assert!(Link::File("javascript:x".into()).runs_code());
        assert!(
            Link::Document {
                path: "data:x".into(),
                part: None
            }
            .runs_code()
        );
        assert!(!Link::Run(Run::Program("javascript:x".into())).runs_code());
    }

    #[test]
    fn a_key_has_some_text() {
        assert_eq!(NodeKey::new(""), Err(DrawError::EmptyKey));
        let key = NodeKey::new("slides/cover.tsx#0.2").expect("valid");
        assert_eq!(key.as_str(), "slides/cover.tsx#0.2");
        assert_eq!(
            key,
            NodeKey::new(String::from("slides/cover.tsx#0.2")).expect("valid")
        );
    }
}
