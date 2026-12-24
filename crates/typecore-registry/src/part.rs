//! Build units by kind and key, and the units two builds differ in.
//!
//! A product names the kinds of unit it builds (a page, a story, a section of a document) and
//! gives each unit the key its provenance makes. The shared code keys pictures, memos and answers by
//! [`PartId`] alone and never reads what a kind means.
//!
//! Bound of a lookup: [`PartChanges::contains`] and [`PartChanges::keys`] probe the set by a
//! kind and a borrowed key, so a reader asking once per unit of a document allocates nothing.

use std::borrow::Borrow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;
use std::sync::Arc;

/// What kind of build unit a product built, by the name the product gives it ("page",
/// "story").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartKind(pub &'static str);

/// A build unit: its kind and the key provenance gives it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartId {
    pub kind: PartKind,
    pub key: Arc<str>,
}

impl PartId {
    pub fn new(kind: PartKind, key: &str) -> Self {
        PartId {
            kind,
            key: Arc::from(key),
        }
    }
}

/// The units a build may have changed, against the build before it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartChanges {
    /// Every unit: a value all units read changed (a theme, a setting of the whole document).
    pub all: bool,
    pub parts: BTreeSet<PartId>,
}

impl PartChanges {
    /// Every unit.
    pub fn everything() -> Self {
        PartChanges {
            all: true,
            parts: BTreeSet::new(),
        }
    }

    /// The units of `kind` keyed `keys`.
    pub fn of<'a>(kind: PartKind, keys: impl IntoIterator<Item = &'a str>) -> Self {
        PartChanges {
            all: false,
            parts: keys.into_iter().map(|key| PartId::new(kind, key)).collect(),
        }
    }

    /// Whether the unit of `kind` keyed `key` is named. Says nothing of [`Self::all`].
    pub fn contains(&self, kind: PartKind, key: &str) -> bool {
        self.parts.contains(&(kind, key) as &dyn UnitKey)
    }

    /// Whether the unit of `kind` keyed `key` may have changed: every unit did, or it is named.
    pub fn changed(&self, kind: PartKind, key: &str) -> bool {
        self.all || self.contains(kind, key)
    }

    /// Names the unit of `kind` keyed `key`; its key is copied only when it is not named yet.
    pub fn insert(&mut self, kind: PartKind, key: &str) {
        if !self.contains(kind, key) {
            self.parts.insert(PartId::new(kind, key));
        }
    }

    /// The keys of the named units of `kind`, in key order.
    pub fn keys(&self, kind: PartKind) -> impl Iterator<Item = &str> {
        let from = (kind, "");
        self.parts
            .range::<dyn UnitKey, _>((Bound::Included(&from as &dyn UnitKey), Bound::Unbounded))
            .take_while(move |part| part.kind == kind)
            .map(|part| &*part.key)
    }

    /// Adds the units of `other`.
    pub fn merge(&mut self, other: PartChanges) {
        self.all |= other.all;
        if !self.all {
            self.parts.extend(other.parts);
        } else {
            self.parts.clear();
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.all && self.parts.is_empty()
    }
}

/// A unit's kind and key, owned ([`PartId`]) or borrowed (`(PartKind, &str)`), ordered as
/// [`PartId`] is so a set or a map of units is probed without making a key.
pub(crate) trait UnitKey {
    fn kind(&self) -> PartKind;
    fn key(&self) -> &str;
}

impl UnitKey for PartId {
    fn kind(&self) -> PartKind {
        self.kind
    }

    fn key(&self) -> &str {
        &self.key
    }
}

impl UnitKey for (PartKind, &str) {
    fn kind(&self) -> PartKind {
        self.0
    }

    fn key(&self) -> &str {
        self.1
    }
}

impl<'a> Borrow<dyn UnitKey + 'a> for PartId {
    fn borrow(&self) -> &(dyn UnitKey + 'a) {
        self
    }
}

impl PartialEq for dyn UnitKey + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.kind() == other.kind() && self.key() == other.key()
    }
}

impl Eq for dyn UnitKey + '_ {}

impl PartialOrd for dyn UnitKey + '_ {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for dyn UnitKey + '_ {
    fn cmp(&self, other: &Self) -> Ordering {
        self.kind()
            .cmp(&other.kind())
            .then_with(|| self.key().cmp(other.key()))
    }
}

/// The content hash of one built unit: equal hashes mean no element differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartHash(pub [u8; 32]);

/// The hashes in one run of [`HashRuns`].
const RUN: usize = 64;

/// The hashes of a build's units in runs of 64, shared between builds: a build that hashed
/// one unit again copies the run that holds it and shares every other run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct HashRuns(Arc<[Arc<[PartHash]>]>);

impl HashRuns {
    /// `hashes` in runs, sharing with `before` every run whose hashes are the same: a run
    /// `before` holds at the same place with the same hashes is taken, not copied.
    fn of(hashes: &[PartHash], before: Option<&HashRuns>) -> Self {
        HashRuns(
            hashes
                .chunks(RUN)
                .enumerate()
                .map(|(i, run)| match before.and_then(|b| b.0.get(i)) {
                    Some(same) if **same == *run => Arc::clone(same),
                    _ => Arc::from(run),
                })
                .collect(),
        )
    }

    /// The hash at `at`.
    fn get(&self, at: usize) -> Option<PartHash> {
        self.0.get(at / RUN)?.get(at % RUN).copied()
    }
}

/// The units of a build in document order and the position of each, shared between the
/// builds that keep every unit where it stands.
///
/// Bound: one entry per unit in the order and one in the positions, made once per order and
/// shared by every build that holds it.
#[derive(Debug, Clone, Default)]
pub struct PartOrder {
    ids: Arc<[PartId]>,
    positions: Arc<BTreeMap<PartId, usize>>,
}

impl PartOrder {
    /// The units `ids` in this order; a unit named twice stands at its first position.
    #[must_use]
    pub fn new(ids: Vec<PartId>) -> Self {
        let mut positions = BTreeMap::new();
        for (at, id) in ids.iter().enumerate() {
            positions.entry(id.clone()).or_insert(at);
        }
        PartOrder {
            ids: ids.into(),
            positions: Arc::new(positions),
        }
    }

    /// The units held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether no unit is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The unit at `at`.
    #[must_use]
    pub fn get(&self, at: usize) -> Option<&PartId> {
        self.ids.get(at)
    }

    /// The units, in order.
    pub fn iter(&self) -> impl Iterator<Item = &PartId> {
        self.ids.iter()
    }

    /// The position of the unit of `kind` keyed `key`, found without making a key.
    #[must_use]
    pub fn position(&self, kind: PartKind, key: &str) -> Option<usize> {
        self.positions.get(&(kind, key) as &dyn UnitKey).copied()
    }

    /// Whether `self` and `other` are one order, shared, not two equal ones.
    #[must_use]
    pub fn shares(&self, other: &PartOrder) -> bool {
        Arc::ptr_eq(&self.ids, &other.ids)
    }
}

impl PartialEq for PartOrder {
    /// The same units in the same order; the positions follow from them.
    fn eq(&self, other: &Self) -> bool {
        self.ids == other.ids
    }
}

/// The units of a build in document order, with their hashes, shared between builds. A build
/// that adds, removes or reorders no unit shares its order with the build before it
/// ([`PartIndex::rehashed`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartIndex {
    order: PartOrder,
    hashes: HashRuns,
}

impl PartIndex {
    /// The units `order` with their `hashes`, one each in the same order, taking from
    /// `before` (the index of the build before) every run of hashes that is the same.
    ///
    /// # Panics
    ///
    /// When `order` and `hashes` differ in length.
    #[must_use]
    pub fn new(order: PartOrder, hashes: &[PartHash], before: Option<&PartIndex>) -> Self {
        assert_eq!(order.len(), hashes.len(), "one hash per unit");
        PartIndex {
            order,
            hashes: HashRuns::of(hashes, before.map(|b| &b.hashes)),
        }
    }

    /// The same units in the same order with `hashes`: the order is shared with `self`, and so
    /// is every run of hashes that is the same.
    ///
    /// # Panics
    ///
    /// When `hashes` holds another number of units.
    #[must_use]
    pub fn rehashed(&self, hashes: &[PartHash]) -> Self {
        assert_eq!(self.order.len(), hashes.len(), "one hash per unit");
        PartIndex {
            order: self.order.clone(),
            hashes: HashRuns::of(hashes, Some(&self.hashes)),
        }
    }

    /// The same units in the same order, those of `changed` with the hash given with their
    /// position: the runs that hold one of them are copied, every other one is shared.
    ///
    /// # Panics
    ///
    /// When a position is past the last unit's.
    #[must_use]
    pub fn rehashed_at(&self, changed: &[(usize, PartHash)]) -> Self {
        let mut runs: Vec<Arc<[PartHash]>> = self.hashes.0.to_vec();
        for &(at, hash) in changed {
            assert!(at < self.order.len(), "one hash per unit");
            if runs[at / RUN][at % RUN] != hash {
                Arc::make_mut(&mut runs[at / RUN])[at % RUN] = hash;
            }
        }
        PartIndex {
            order: self.order.clone(),
            hashes: HashRuns(runs.into()),
        }
    }

    /// The units in document order and their positions.
    #[must_use]
    pub fn order(&self) -> &PartOrder {
        &self.order
    }

    /// The position of the unit of `kind` keyed `key`, found without making a key.
    #[must_use]
    pub fn position(&self, kind: PartKind, key: &str) -> Option<usize> {
        self.order.position(kind, key)
    }

    /// The units held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Whether no unit is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The unit at `at`, in document order.
    #[must_use]
    pub fn get(&self, at: usize) -> Option<&PartId> {
        self.order.get(at)
    }

    /// The hash of the unit at `at`, in document order.
    #[must_use]
    pub fn hash_at(&self, at: usize) -> Option<PartHash> {
        self.hashes.get(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hashes(n: usize) -> Vec<PartHash> {
        (0..n)
            .map(|i| PartHash([u8::try_from(i % 251).unwrap(); 32]))
            .collect()
    }

    /// The runs `a` and `b` hold as the same run, not copies.
    fn shared(a: &PartIndex, b: &PartIndex) -> usize {
        a.hashes
            .0
            .iter()
            .zip(b.hashes.0.iter())
            .filter(|(a, b)| Arc::ptr_eq(a, b))
            .count()
    }

    #[test]
    fn a_rehash_of_one_unit_copies_its_run_and_shares_the_others() {
        const UNIT: PartKind = PartKind("unit");
        let n = 200;
        let order: Vec<PartId> = (0..n)
            .map(|i| PartId::new(UNIT, &format!("u{i}")))
            .collect();
        let first = PartIndex::new(PartOrder::new(order), &hashes(n), None);
        let mut edited = hashes(n);
        edited[130] = PartHash([255; 32]);
        let second = first.rehashed(&edited);
        assert_eq!(shared(&first, &second), 3, "4 runs, one copied");
        assert!(first.order().shares(second.order()));
        assert_eq!(second.position(UNIT, "u130"), Some(130));
        assert_eq!(second.hash_at(130), Some(PartHash([255; 32])));
        assert_eq!(second.hash_at(129), first.hash_at(129));
        let told = first.rehashed_at(&[(7, first.hash_at(7).unwrap()), (130, edited[130])]);
        assert_eq!(told, second);
        assert_eq!(shared(&first, &told), 3, "a hash that stays copies no run");
        assert_eq!(second.get(7), Some(&PartId::new(UNIT, "u7")));
        assert_eq!(second.len(), n);
    }

    #[test]
    fn a_new_order_shares_the_runs_whose_hashes_stay() {
        const UNIT: PartKind = PartKind("unit");
        let n = 130;
        let order: Vec<PartId> = (0..n)
            .map(|i| PartId::new(UNIT, &format!("u{i}")))
            .collect();
        let first = PartIndex::new(PartOrder::new(order.clone()), &hashes(n), None);
        let mut renamed = order;
        renamed[0] = PartId::new(UNIT, "renamed");
        let second = PartIndex::new(PartOrder::new(renamed), &hashes(n), Some(&first));
        assert_eq!(shared(&first, &second), 3);
        assert_eq!(second.get(0), Some(&PartId::new(UNIT, "renamed")));
        assert_eq!(second.position(UNIT, "renamed"), Some(0));
        assert_eq!(second.position(UNIT, "u0"), None);
    }

    #[test]
    fn a_unit_named_twice_stands_at_its_first_position() {
        const UNIT: PartKind = PartKind("unit");
        let order = PartOrder::new(vec![
            PartId::new(UNIT, "a"),
            PartId::new(UNIT, "b"),
            PartId::new(UNIT, "a"),
        ]);
        assert_eq!(order.position(UNIT, "a"), Some(0));
        assert_eq!(order.position(UNIT, "b"), Some(1));
        assert_eq!(order.position(PartKind("other"), "a"), None);
    }

    const SLIDE: PartKind = PartKind("slide");
    const LAYOUT: PartKind = PartKind("layout");
    const MASTER: PartKind = PartKind("master");

    fn mixed() -> PartChanges {
        let mut changes = PartChanges::default();
        for (kind, key) in [
            (SLIDE, "a"),
            (SLIDE, "ab"),
            (SLIDE, "a-1"),
            (SLIDE, ""),
            (LAYOUT, "a"),
            (LAYOUT, "title"),
            (MASTER, "ab"),
            (SLIDE, "b"),
        ] {
            changes.insert(kind, key);
        }
        changes
    }

    #[test]
    fn a_borrowed_lookup_finds_what_a_scan_of_the_units_finds() {
        let changes = mixed();
        for kind in [SLIDE, LAYOUT, MASTER, PartKind("notes")] {
            for key in ["", "a", "ab", "a-1", "b", "title", "abc", "A"] {
                let scanned = changes
                    .parts
                    .iter()
                    .any(|p| p.kind == kind && &*p.key == key);
                assert_eq!(changes.contains(kind, key), scanned, "{kind:?} {key:?}");
            }
        }
    }

    #[test]
    fn the_keys_of_a_kind_are_those_a_scan_finds_in_key_order() {
        let changes = mixed();
        for kind in [SLIDE, LAYOUT, MASTER, PartKind("notes")] {
            let mut scanned: Vec<&str> = changes
                .parts
                .iter()
                .filter(|p| p.kind == kind)
                .map(|p| &*p.key)
                .collect();
            scanned.sort_unstable();
            assert_eq!(changes.keys(kind).collect::<Vec<_>>(), scanned, "{kind:?}");
        }
        assert_eq!(
            changes.keys(SLIDE).collect::<Vec<_>>(),
            ["", "a", "a-1", "ab", "b"]
        );
    }

    #[test]
    fn a_unit_named_twice_is_held_once_and_every_unit_clears_the_names() {
        let mut changes = mixed();
        let held = changes.parts.len();
        changes.insert(SLIDE, "ab");
        assert_eq!(changes.parts.len(), held);
        assert!(changes.changed(SLIDE, "ab") && !changes.changed(SLIDE, "c"));
        changes.merge(PartChanges::of(SLIDE, ["c"]));
        assert!(changes.contains(SLIDE, "c"));
        changes.merge(PartChanges::everything());
        assert!(changes.all && changes.parts.is_empty() && changes.changed(SLIDE, "z"));
        assert!(!changes.is_empty() && PartChanges::default().is_empty());
    }
}
