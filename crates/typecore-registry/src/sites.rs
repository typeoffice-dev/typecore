//! Where a build's elements were written ([`Sites`]): every element of every part's shape
//! tree, each unit's own element, and the lookups that read one part, not the document.
//!
//! The units of the build ([`crate::part::PartIndex`]) hold their sites in document order,
//! one run each, and are found by position or through the order's positions by kind and key.
//! A part the product builds outside the units, with the parts it holds, holds its run
//! under each part it was written for. A run is shared, so a part taken from the build before
//! brings its run with it and the lookups cost one pointer per part.
//!
//! The unit table ([`UnitTable`]) is taken from the build before while every unit keeps its
//! position, its key and the element that lists it; an edit of the unit list (a unit inserted,
//! removed, moved, keyed again or listed by another element) makes it again from every unit,
//! keeping the order itself when the units stand as they stood.
//!
//! Bound: one run per unit and per part outside the units, shared with the builds that took the
//! part, and one entry per unit in each map of the unit table; released with the build.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::Runs;
use crate::diagnostic::Site;
use crate::node::Source;
use crate::part::{PartId, PartKind, PartOrder, UnitKey};

/// Where a build's elements were written, for the checks over the build to place their
/// diagnostics with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sites {
    /// Each unit's own element, by the unit's position, shared with the builds that kept it.
    pub units: Vec<Arc<Site>>,
    /// The theme each part states, by the part; a part whose theme no source states has none.
    pub themes: BTreeMap<PartId, Site>,
    /// The own element of each part outside the units (a template the units are built on), by
    /// the part: where a command that copies or removes the part reads and writes it.
    pub roots: BTreeMap<PartId, Site>,
    /// Each library call: the source every node of its expansion stands at, and the
    /// component called.
    pub library_calls: Runs<(Source, String)>,
    /// Each part's shape sites and the units by key, for lookups that read one part.
    pub parts: PartSites,
}

/// Where a shape-tree element was written: its part, its location (indices into the shape
/// tree's children, then into a group's) and the node it was built from.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeSite {
    pub part: PartId,
    pub location: Vec<usize>,
    pub site: Site,
    /// The component the element was written as.
    pub component: String,
}

impl ShapeSite {
    /// Whether the element belongs to the part of `kind` keyed `key`.
    #[must_use]
    pub fn of(&self, kind: PartKind, key: &str) -> bool {
        self.part.kind == kind && *self.part.key == *key
    }
}

/// Each part's shape sites, for lookups that read one part.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartSites {
    /// Each unit's shape sites, by the unit's position.
    pub units: Vec<Arc<[ShapeSite]>>,
    /// The shape sites of the parts outside the units, by part: a run written for several
    /// parts at once (one part with the parts it holds) is held under each of them. Shared with
    /// the builds that kept every such part.
    pub outside: Arc<BTreeMap<PartId, Arc<[ShapeSite]>>>,
    /// The units by key and by the element that lists them.
    pub table: Arc<UnitTable>,
}

/// The units of a build by key and by the element that lists them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UnitTable {
    /// The units in document order and the position of each.
    pub order: PartOrder,
    /// The source of the element that lists each unit ([`listed_at`]), by the unit's position.
    pub listed_by: Vec<Option<Source>>,
    /// How many units each element lists.
    pub listed: BTreeMap<Source, usize>,
}

impl UnitTable {
    /// The table of the units `ids`, each listed by the element `listed_by` holds at its
    /// position. The order of `before`, the table of the build before, is kept when it holds
    /// the same units in the same order.
    #[must_use]
    pub fn of(
        ids: Vec<PartId>,
        listed_by: Vec<Option<Source>>,
        before: Option<&UnitTable>,
    ) -> Self {
        count(|w| w.tables_built += 1);
        let order = match before {
            Some(before) if before.order.iter().eq(ids.iter()) => before.order.clone(),
            _ => PartOrder::new(ids),
        };
        let mut listed = BTreeMap::new();
        for at in listed_by.iter().flatten() {
            *listed.entry(at.clone()).or_insert(0) += 1;
        }
        UnitTable {
            order,
            listed_by,
            listed,
        }
    }

    /// Puts `listed_by`, the source of the element that lists the unit at `at` now
    /// ([`listed_at`]), in place of the one that listed it.
    pub fn relist(&mut self, at: usize, listed_by: Option<Source>) {
        let Some(held) = self.listed_by.get_mut(at) else {
            return;
        };
        if let Some(now) = &listed_by {
            *self.listed.entry(now.clone()).or_insert(0) += 1;
        }
        if let Some(was) = std::mem::replace(held, listed_by)
            && let Some(count) = self.listed.get_mut(&was)
        {
            *count -= 1;
            if *count == 0 {
                self.listed.remove(&was);
            }
        }
    }
}

/// The source of the element that lists a unit written at `site` in the unit list: the
/// outermost call it was built through, or the unit's element itself.
#[must_use]
pub fn listed_at(site: &Site) -> Option<&Source> {
    site.call_stack.last().or(site.source.as_ref())
}

impl Sites {
    /// Where the own element of the part outside the units of `kind` keyed `key` was written;
    /// `None` for a part the build did not make.
    #[must_use]
    pub fn root(&self, kind: PartKind, key: &str) -> Option<&Site> {
        self.roots.get(&(kind, key) as &dyn UnitKey)
    }

    /// Where the theme the part of `kind` keyed `key` states was written; `None` for a part
    /// that states none or that the build did not make.
    #[must_use]
    pub fn theme(&self, kind: PartKind, key: &str) -> Option<&Site> {
        self.themes.get(&(kind, key) as &dyn UnitKey)
    }

    /// The shape sites of the unit at position `at`. Empty for a position the build lacks.
    #[must_use]
    pub fn unit_run(&self, at: usize) -> &[ShapeSite] {
        self.parts.units.get(at).map_or(&[], |r| &r[..])
    }

    /// The shape sites of the build of the part of `kind` keyed `key`: a unit's own, or the
    /// run written with the part outside the units (filter by [`ShapeSite::of`]). Empty for a
    /// part the build did not make.
    #[must_use]
    pub fn run(&self, kind: PartKind, key: &str) -> &[ShapeSite] {
        if let Some(at) = self.parts.table.order.position(kind, key) {
            return self.unit_run(at);
        }
        self.parts
            .outside
            .get(&(kind, key) as &dyn UnitKey)
            .map_or(&[], |r| &r[..])
    }

    /// The element of the unit at position `at` at `location` in its shape tree, reading that
    /// unit's sites only.
    #[must_use]
    pub fn unit_shape_at(&self, at: usize, location: &[usize]) -> Option<&ShapeSite> {
        shape_in(self.unit_run(at), |_| true, location)
    }

    /// The element of the part of `kind` keyed `key` at `location` in its shape tree, reading
    /// that part's sites only.
    #[must_use]
    pub fn shape_at(&self, kind: PartKind, key: &str, location: &[usize]) -> Option<&ShapeSite> {
        shape_in(self.run(kind, key), |s| s.of(kind, key), location)
    }

    /// How many elements of the unit at position `at` were written at `source`, reading that
    /// unit's sites only.
    #[must_use]
    pub fn unit_written_at(&self, at: usize, source: &Source) -> usize {
        written_in(self.unit_run(at), |_| true, source, None)
    }

    /// How many elements of the part of `kind` keyed `key` were written at `source`, reading
    /// that part's sites only.
    #[must_use]
    pub fn written_at(&self, kind: PartKind, key: &str, source: &Source) -> usize {
        written_in(self.run(kind, key), |s| s.of(kind, key), source, None)
    }

    /// How many elements of the unit at position `at` were written at `source` through the
    /// calls `call_stack` (innermost first, as [`Site::call_stack`] holds them): the copies one
    /// element made in one run of the function components around it, such as the items of a
    /// `map`. Reads that unit's sites only.
    #[must_use]
    pub fn unit_written_through(&self, at: usize, source: &Source, call_stack: &[Source]) -> usize {
        written_in(self.unit_run(at), |_| true, source, Some(call_stack))
    }

    /// How many elements of the part of `kind` keyed `key` were written at `source` through
    /// the calls `call_stack`, as [`Sites::unit_written_through`] counts them. Reads that
    /// part's sites only.
    #[must_use]
    pub fn written_through(
        &self,
        kind: PartKind,
        key: &str,
        source: &Source,
        call_stack: &[Source],
    ) -> usize {
        written_in(
            self.run(kind, key),
            |s| s.of(kind, key),
            source,
            Some(call_stack),
        )
    }

    /// Every element's site, each once: the units' in order, then those of the parts outside
    /// them. It meets every part of the document, so nothing an edit runs asks it.
    pub fn shapes(&self) -> impl Iterator<Item = &ShapeSite> {
        let units = self.parts.units.iter().flat_map(|run| run.iter());
        let outside = self.parts.outside.iter();
        units.chain(outside.flat_map(|(id, run)| run.iter().filter(move |s| s.part == *id)))
    }

    /// The source of the element that lists the unit at position `at` in the unit list
    /// ([`listed_at`]), read from the unit table.
    #[must_use]
    pub fn listed_source(&self, at: usize) -> Option<&Source> {
        self.parts.table.listed_by.get(at)?.as_ref()
    }

    /// The position of the unit of `kind` keyed `key`; with two units on one key, the first.
    #[must_use]
    pub fn unit_keyed(&self, kind: PartKind, key: &str) -> Option<usize> {
        self.parts.table.order.position(kind, key)
    }

    /// How many units the element written at `source` lists in the unit list ([`listed_at`]).
    #[must_use]
    pub fn units_listed_at(&self, source: &Source) -> usize {
        self.parts.table.listed.get(source).copied().unwrap_or(0)
    }
}

/// The element of `run` that `belongs` takes at `location`.
fn shape_in<'s>(
    run: &'s [ShapeSite],
    belongs: impl Fn(&ShapeSite) -> bool,
    location: &[usize],
) -> Option<&'s ShapeSite> {
    let mut read = 0;
    let found = run.iter().find(|s| {
        read += 1;
        belongs(s) && s.location == location
    });
    count(|w| w.sites_read += read);
    found
}

/// How many elements of `run` that `belongs` takes were written at `source`, through the
/// calls `call_stack` when it is given.
fn written_in(
    run: &[ShapeSite],
    belongs: impl Fn(&ShapeSite) -> bool,
    source: &Source,
    call_stack: Option<&[Source]>,
) -> usize {
    count(|w| w.sites_read += run.len() as u64);
    run.iter()
        .filter(|s| {
            belongs(s)
                && s.site.source.as_ref() == Some(source)
                && call_stack.is_none_or(|calls| s.site.call_stack == calls)
        })
        .count()
}

/// The work the lookups over sites did on one thread: the shape sites read and the unit
/// tables made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SitesWork {
    /// Shape sites read by the lookups of one element or of one source.
    pub sites_read: u64,
    /// Unit tables made from every unit ([`UnitTable::of`]).
    pub tables_built: u64,
}

thread_local! {
    static WORK: Cell<SitesWork> = const {
        Cell::new(SitesWork { sites_read: 0, tables_built: 0 })
    };
}

/// The work of the lookups over sites on the calling thread so far: a caller counts what one
/// edit or one lookup cost by the difference of two readings. Nothing in the build reads it.
#[must_use]
pub fn sites_work() -> SitesWork {
    WORK.with(Cell::get)
}

fn count(work: impl FnOnce(&mut SitesWork)) {
    WORK.with(|cell| {
        let mut now = cell.get();
        work(&mut now);
        cell.set(now);
    });
}
