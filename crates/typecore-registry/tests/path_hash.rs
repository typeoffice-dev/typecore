//! Element paths spread over a hash table by the low bits of their hash, so a lookup by path
//! probes as few slots in a deck of a thousand slides as in a deck of fifty.

use std::collections::HashMap;
use std::hash::BuildHasher;

use typecore_registry::{ElementPath, FastBuild, PathStep};

/// The most paths that share one slot of a table sized as `std`'s map sizes one for them
/// (a power of two holding them at seven eighths full), picked by the hash's low bits.
fn most_in_one_slot(paths: &[ElementPath]) -> usize {
    let mut slots = 1usize;
    while slots * 7 / 8 < paths.len() {
        slots *= 2;
    }
    let build = FastBuild::default();
    let mut by_slot: HashMap<u64, usize> = HashMap::new();
    for path in paths {
        *by_slot
            .entry(build.hash_one(path) & (slots as u64 - 1))
            .or_default() += 1;
    }
    by_slot.into_values().max().unwrap_or(0)
}

fn slides(count: usize, keyed: bool) -> Vec<ElementPath> {
    (0..count)
        .map(|i| {
            ElementPath(vec![
                PathStep::new("Presentation", None, 0),
                PathStep::new("Slide", keyed.then(|| format!("s{i}")), i),
            ])
        })
        .collect()
}

#[test]
fn slide_paths_share_no_more_slots_in_a_deck_twenty_times_larger() {
    for keyed in [true, false] {
        let small = most_in_one_slot(&slides(50, keyed));
        let large = most_in_one_slot(&slides(1000, keyed));
        // Spread at random, the fullest slot of either table holds about four paths.
        assert!(
            small <= 6 && large <= 6,
            "keyed {keyed}: {small} at 50, {large} at 1000"
        );
    }
}
