//! What the solids of one page may be made of.
//!
//! A solid has a plane for each edge of its flattened outline, and a bevel seen in depth one for
//! each part of its profile: a letter of a word takes hundreds. So the planes are counted before
//! they are made and taken from the ones the page has; a solid past them is its lit face alone. The
//! outline is cut into lines before its edges can be counted, so the cutting is held to what the
//! planes left are worth and takes its share of them, and once none is left no outline is cut.

use typecore_draw::MAX_SOLID_PLANES;

use super::outline::Cut;
use crate::fill::Notes;
use crate::page_work::PageWork;
use crate::polygons::{Cutting, Polygon, looks};

/// The planes the solids of a page are made of together, about eight hundred characters of
/// bevelled text.
pub(crate) const PAGE_PLANES: u64 = 1 << 19;

/// The steps of cutting an outline, and of looking for the outlines around another one, that take
/// as long as making a plane.
const STEPS_A_PLANE: u64 = 1 << 10;

pub(super) const SOLID_TOO_LARGE: &str =
    "a 3D shape or 3D text past the page's budget of planes, drawn without its depth";

/// The planes left for the page's solids, and what the drawing says of one drawn without them.
pub struct Solids<'a> {
    pub work: &'a mut PageWork,
    pub notes: &'a mut Notes,
}

impl Solids<'_> {
    /// Takes `planes`: whether they were left. A solid they were not left for is noted.
    pub(super) fn take(&mut self, planes: u64) -> bool {
        let left = self.work.take(planes);
        if !left {
            self.note();
        }
        left
    }

    /// Takes the `planes` of a solid drawn as one item: whether an item holds as many and they
    /// were left.
    pub(super) fn take_item(&mut self, planes: u64) -> bool {
        if planes > MAX_SOLID_PLANES as u64 {
            self.note();
            return false;
        }
        self.take(planes)
    }

    fn note(&mut self) {
        if !self.notes.contains(&SOLID_TOO_LARGE) {
            self.notes.push(SOLID_TOO_LARGE);
        }
    }

    /// What cutting the outline of one solid may take; `None`, noted, where no plane is left.
    pub(crate) fn cutting(&mut self) -> Option<Cutting> {
        if self.work.left() == 0 {
            self.refuse();
            return None;
        }
        let steps = self.work.left().saturating_mul(STEPS_A_PLANE);
        Some(Cutting::new(steps))
    }

    /// Takes what `cutting`, given by [`Solids::cutting`] of the planes left now, has spent.
    pub(crate) fn cut(&mut self, cutting: &Cutting) {
        let left = cutting.left().div_ceil(STEPS_A_PLANE);
        self.take(self.work.left().saturating_sub(left));
    }

    /// Takes all that is left, for an outline whose cutting takes more.
    pub(crate) fn refuse(&mut self) {
        self.take(u64::MAX);
    }
}

fn edges(of: &[Polygon]) -> u64 {
    of.iter().map(|p| p.len() as u64).sum()
}

/// The planes of a solid that lie along no edge of its outline: its face, and past it the light of
/// one that lies on the page.
const FACES: u64 = 2;

/// The planes of a solid a flat drawing lies over, `across` of them along each edge of its
/// `outlines`.
pub(super) fn laid(outlines: &[Polygon], across: usize) -> u64 {
    edges(outlines)
        .saturating_mul(across as u64)
        .saturating_add(FACES + looks(outlines) / STEPS_A_PLANE)
}

/// The planes of a solid seen straight on, which `cut` holds the outline of: the strips of its
/// bevel.
pub(super) fn flat(cut: &Cut) -> u64 {
    edges(&cut.fine).saturating_add(looks(&cut.fine) / STEPS_A_PLANE)
}
