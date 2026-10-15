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

#[cfg(test)]
mod tests {
    use super::*;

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
