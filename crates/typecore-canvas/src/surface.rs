//! What the canvas shows, as a product lends it: the pages, their keys, how they are arranged.
//! The canvas reads a document through [`Surface`] for what any product has (how many pages,
//! a page's size and key); what it draws a page with is the product's (a presentation's deck,
//! which the slide cache draws).

use std::borrow::Borrow;
use std::sync::Arc;

use crate::reading::Reading;
use crate::transform::{Arrangement, PageBox};

/// A page's identity across builds, for the canvas's picture cache: a presentation gives the
/// slide's key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(pub Arc<str>);

impl Borrow<str> for PageId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<&str> for PageId {
    fn from(key: &str) -> Self {
        PageId(Arc::from(key))
    }
}

/// Where the mark of a page shown otherwise than the build has it begins in its key. Such a page (a
/// slide without the ink that is replayed over it) goes under the key of the build's page, this
/// character and a mark of its own: what is drawn of it is not taken for the build's page, stands
/// in for it while that is drawn and the other way round, and goes when the build changes it. A
/// canvas that shows it on the drawing threads names what they draw it from
/// ([`Canvas::ahead_from`](crate::Canvas::ahead_from)).
pub const SHOWN_OTHERWISE: char = '\0';

/// The key of the build's page `key` names, its own or the one it shows otherwise.
#[must_use]
pub fn build_key(key: &str) -> &str {
    key.split_once(SHOWN_OTHERWISE)
        .map_or(key, |(page, _)| page)
}

/// What a product lays out for the canvas.
pub trait Surface {
    /// How many pages there are.
    fn page_count(&self) -> usize;
    /// The size of `page` at 100 %, in px; `None` past the last page.
    fn page_box(&self, page: usize) -> Option<PageBox>;
    /// The key of `page`'s [`PageId`], borrowed; `None` past the last page.
    fn page_key(&self, page: usize) -> Option<&str>;
    /// How the pages are arranged.
    fn arrangement(&self) -> Arrangement;
    /// What a screen reader reads of `page`, an entry for each element read in the order the
    /// product walks the page's elements; empty past the last page.
    fn reading(&self, page: usize) -> Vec<Reading>;

    /// The identity of `page`.
    fn page_id(&self, page: usize) -> Option<PageId> {
        self.page_key(page).map(|key| PageId(Arc::from(key)))
    }
}
