//! Element identity and links: which deck element a group draws, and where
//! a click on a group or a glyph run goes.
//!
//! A [`NodeKey`] is made by `slideglance-render` from the element's
//! provenance (the source file, the JSX element path, an explicit key, or
//! for a read deck the part name and element path), never from the order
//! the list was built in, so a key names the same element after an undo,
//! a copy or an insertion elsewhere. The raster backend keys its per-node
//! cache by it and a hit test answers with it.

use std::num::NonZeroU32;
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

/// A move through the slide show a link asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SlideJump {
    /// The slide with this 1-based number in the deck.
    Number(NonZeroU32),
    /// The slide after the one shown.
    Next,
    /// The slide before the one shown.
    Previous,
    /// The deck's first slide.
    First,
    /// The deck's last slide.
    Last,
    /// The end of the show.
    EndShow,
}

/// Where a click goes: a deck's `a:hlinkClick`, resolved by render.
///
/// A slide jump names its target as a part path in the deck
/// (`../slides/slide3.xml`), which no viewer can follow; render turns it
/// into a [`SlideJump`] once, so the SVG writer writes a fragment and the
/// PDF writer a go-to action without reading the deck.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Link {
    /// A URL as the deck states it: a web page, a file, a mail address.
    /// The display list's `validate` refuses an empty one.
    Url(String),
    /// A move through the show.
    Slide(SlideJump),
}

/// Schemes a viewer runs or opens as a document when a link is followed.
const UNSAFE_SCHEMES: [&str; 3] = ["javascript:", "vbscript:", "data:"];

impl Link {
    /// True when the link is a URL whose scheme runs code or carries a
    /// document when followed (`javascript:`, `vbscript:`, `data:`), which
    /// a backend refuses to write. The scheme is read as a browser reads
    /// it: leading spaces and control characters dropped, case ignored.
    #[must_use]
    pub fn runs_code(&self) -> bool {
        let Self::Url(url) = self else {
            return false;
        };
        let scheme: String = url
            .chars()
            .filter(|c| !c.is_whitespace() && !c.is_control())
            .take(16)
            .collect::<String>()
            .to_ascii_lowercase();
        UNSAFE_SCHEMES.iter().any(|s| scheme.starts_with(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_that_runs_code_is_told_apart_however_it_is_spelt() {
        let url = |s: &str| Link::Url(s.to_owned());
        assert!(url("javascript:alert(1)").runs_code());
        assert!(url("  JavaScript:alert(1)").runs_code());
        assert!(url("java\tscript:x").runs_code());
        assert!(url("data:text/html,x").runs_code());
        assert!(url("VBScript:x").runs_code());
        assert!(!url("https://example.com/javascript:").runs_code());
        assert!(!url("mailto:someone@example.com").runs_code());
        assert!(!Link::Slide(SlideJump::Next).runs_code());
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
