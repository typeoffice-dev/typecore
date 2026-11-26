//! Identifiers made from provenance: the same seed (a key, a source position, an item
//! path) gives the same identifier on every write, so nothing on an output path depends
//! on a clock or a random source.

/// The 32-bit FNV-1a hash of `seed`, started from `salt` mixed into the offset basis.
fn fnv1a(seed: &str, salt: u32) -> u32 {
    let mut h: u32 = 0x811c_9dc5 ^ salt;
    for b in seed.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// A model element's identifier: 128 bits made from its provenance (for an authored deck the
/// element's path through the deck's sources, with its explicit key in place of its sibling
/// index), so it stays put when other elements come and go. The four 32-bit words are FNV-1a
/// hashes of the provenance string under four salts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u128);

impl NodeId {
    /// The identifier of the element whose provenance is `seed`.
    pub fn of(seed: &str) -> Self {
        let w: [u32; 4] = [0, 1, 2, 3].map(|salt| fnv1a(seed, salt));
        NodeId(
            (u128::from(w[0]) << 96)
                | (u128::from(w[1]) << 64)
                | (u128::from(w[2]) << 32)
                | u128::from(w[3]),
        )
    }

    fn word(self, i: u32) -> u32 {
        (self.0 >> (96 - 32 * i)) as u32
    }

    /// The identifier as a braced GUID (`{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`).
    pub fn guid(self) -> String {
        let w: [u32; 4] = [0, 1, 2, 3].map(|i| self.word(i));
        format!(
            "{{{:08X}-{:04X}-{:04X}-{:04X}-{:04X}{:08X}}}",
            w[0],
            w[1] >> 16,
            w[1] & 0xffff,
            w[2] >> 16,
            w[2] & 0xffff,
            w[3]
        )
    }

    /// The identifier's first 32 bits.
    pub fn id32(self) -> u32 {
        self.word(0)
    }

    /// A shape number (`p:cNvPr@id`) made from the identifier: its first 32 bits folded into
    /// 2 to 2^31 - 1, since 1 is the shape tree's own number.
    pub fn shape_number(self) -> u32 {
        self.id32() % 0x7fff_fffe + 2
    }
}

/// A braced GUID (`{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`) made from `seed`.
pub fn guid(seed: &str) -> String {
    NodeId::of(seed).guid()
}

/// A 32-bit identifier (`p14:creationId`) made from `seed`.
pub fn id32(seed: &str) -> u32 {
    NodeId::of(seed).id32()
}

/// The extension URI of a drawing element's `a16:creationId` (`p:cNvPr/a:extLst`).
pub const ELEMENT_CREATION_ID_URI: &str = "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}";

/// The largest number of an identifier that is an `xsd:unsignedInt` (a shape number, a slide
/// layout identifier, a time node identifier).
pub const UNSIGNED_INT_MAX: u64 = 4_294_967_295;

/// A number of `lo..=hi` that `used` does not hold, for a new identifier taken from the ones a
/// deck already states: the one past the largest used number of the range, else the smallest
/// unused one. A deck may state any number its attribute can hold, so the largest used number
/// is never taken plus one without this check; numbers outside the range count for nothing.
/// `None` when the range is full.
pub fn next_free(used: &std::collections::BTreeSet<u64>, lo: u64, hi: u64) -> Option<u64> {
    if lo > hi {
        return None;
    }
    let past = used
        .range(lo..=hi)
        .next_back()
        .map_or(Some(lo), |largest| largest.checked_add(1))
        .filter(|n| *n <= hi);
    if past.is_some() {
        return past;
    }
    let mut candidate = lo;
    for taken in used.range(lo..=hi) {
        if *taken != candidate {
            return Some(candidate);
        }
        candidate = candidate.checked_add(1)?;
    }
    (candidate <= hi).then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_follow_their_seed() {
        assert_eq!(guid("a"), guid("a"));
        assert_ne!(guid("a"), guid("b"));
        let g = guid("slide:cover");
        assert_eq!(g.len(), 38);
        assert!(g.starts_with('{') && g.ends_with('}'));
        assert_eq!(id32("a"), id32("a"));
        assert_ne!(id32("a"), id32("b"));
    }

    #[test]
    fn node_identifiers_hold_the_words_guids_and_numbers_are_made_of() {
        // The values the writer has always given, so written decks do not move.
        assert_eq!(id32(""), 0x811c_9dc5);
        assert_eq!(id32("a"), 0xe40c_292c);
        assert_eq!(guid("a"), "{E40C292C-E50C-2ABF-E60C-2C52E70C2DE5}");
        let id = NodeId::of("a");
        assert_eq!(id.guid(), guid("a"));
        assert_eq!(id.id32(), id32("a"));
        assert_eq!(id.shape_number(), 0xe40c_292c % 0x7fff_fffe + 2);
        assert_ne!(NodeId::of("slide:one/sp[a]"), NodeId::of("slide:one/sp[b]"));
        assert!((2..=0x7fff_ffff).contains(&NodeId::of("x").shape_number()));
    }
}

#[cfg(test)]
mod free_number_tests {
    use super::*;
    use std::collections::BTreeSet;

    fn set(items: &[u64]) -> BTreeSet<u64> {
        items.iter().copied().collect()
    }

    #[test]
    fn a_number_follows_the_largest_used_one_of_the_range() {
        assert_eq!(next_free(&set(&[]), 5, 9), Some(5));
        assert_eq!(next_free(&set(&[5, 6, 8]), 5, 9), Some(9));
        assert_eq!(next_free(&set(&[1, 2]), 5, 9), Some(5));
    }

    #[test]
    fn numbers_outside_the_range_count_for_nothing() {
        assert_eq!(next_free(&set(&[u64::MAX, 3]), 5, 9), Some(5));
        assert_eq!(next_free(&set(&[u64::MAX]), 0, u64::MAX), Some(0));
    }

    #[test]
    fn the_largest_number_of_the_range_leaves_the_smallest_unused_one() {
        assert_eq!(next_free(&set(&[9, 5, 6]), 5, 9), Some(7));
        assert_eq!(
            next_free(&set(&[UNSIGNED_INT_MAX]), 2_147_483_648, UNSIGNED_INT_MAX),
            Some(2_147_483_648)
        );
        assert_eq!(next_free(&set(&[u64::MAX]), 1, u64::MAX), Some(1));
    }

    #[test]
    fn a_full_range_has_no_number() {
        assert_eq!(next_free(&set(&[5, 6, 7]), 5, 7), None);
        assert_eq!(next_free(&set(&[]), 7, 5), None);
    }
}
