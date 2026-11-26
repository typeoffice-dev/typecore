//! What a host that draws the same text again and again keeps from one drawing to the next:
//! the answers of the faces ([`MeasureMemo`]) and the lines of each paragraph laid out
//! ([`WrapMemo`]), so a drawing after an edit measures and lays out again only what the edit
//! changed.

use std::sync::Arc;

use slideglance_font::MeasureMemo;

use crate::text_wrap::incremental::{WrapMemo, WrapWork};

/// The memo of one font chain's drawings: a measurer sharing [`Self::measure`]
/// ([`slideglance_font::MemoisingMeasurer::sharing`]) answers from it and lays its paragraphs
/// out through [`Self::wraps`]. What it draws is what a drawing without the memo draws.
///
/// The holder keeps one beside the font chain it draws with and calls [`Self::clear`] when the
/// chain's answers can change ([`MeasureMemo`]). Held: the bounds of [`MeasureMemo`] and of
/// [`WrapMemo`], released with the memo or by [`Self::clear`].
pub struct LayoutMemo {
    measure: MeasureMemo,
    wraps: Arc<WrapMemo>,
}

/// The work of the drawings made through a [`LayoutMemo`], counted since it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutWork {
    /// Questions asked of the faces through the memo.
    pub asked: u64,
    /// Of them, the ones that reached a face: runs measured or shaped.
    pub measured: u64,
    /// The paragraphs wrapped, and what their lines took.
    pub wrap: WrapWork,
}

impl Default for LayoutMemo {
    fn default() -> Self {
        let wraps = Arc::new(WrapMemo::default());
        Self {
            measure: MeasureMemo::with_lines(Box::new(Arc::clone(&wraps))),
            wraps,
        }
    }
}

impl LayoutMemo {
    /// The answers of the faces.
    #[must_use]
    pub fn measure(&self) -> &MeasureMemo {
        &self.measure
    }

    /// The lines of the paragraphs laid out.
    #[must_use]
    pub fn wraps(&self) -> &WrapMemo {
        &self.wraps
    }

    /// The work counted so far.
    #[must_use]
    pub fn work(&self) -> LayoutWork {
        let (asked, measured) = self.measure.work();
        LayoutWork {
            asked,
            measured,
            wrap: self.wraps.work(),
        }
    }

    /// The bytes held.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.measure.bytes() + self.wraps.bytes()
    }

    /// Lets go of everything held: the font chain's answers changed.
    pub fn clear(&self) {
        self.measure.clear();
        self.wraps.clear();
    }
}

/// The lines a measurer's memo keeps, where it shares a [`LayoutMemo`]'s.
pub(crate) fn wraps_of(memo: &MeasureMemo) -> Option<&WrapMemo> {
    memo.lines()
        .downcast_ref::<Arc<WrapMemo>>()
        .map(AsRef::as_ref)
}
