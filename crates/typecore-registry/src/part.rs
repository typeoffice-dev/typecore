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
use std::collections::BTreeSet;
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
/// [`PartId`] is so the set is probed without making a key.
trait UnitKey {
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

#[cfg(test)]
mod tests {
    use super::*;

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
