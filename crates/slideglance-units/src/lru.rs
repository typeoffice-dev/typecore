//! A map bounded by the bytes its entries take, letting go of the least
//! recently read entries first.
//!
//! The measurement caches a layout keeps are bounded this way: a deck's
//! open lays out every slide and fills them with what the whole deck
//! asked, while an edit reads back only the blocks and runs of the slide
//! it changed. A bound in entries says nothing about memory (one block is
//! a line, another a page of text), and clearing the whole map when it
//! fills throws away the slide being edited along with everything else.

use std::borrow::Borrow;
use std::collections::BTreeMap;

/// One entry: the value, what it was counted as taking, and when it was
/// last read or written.
#[derive(Debug)]
struct Slot<V> {
    value: V,
    bytes: usize,
    used: u64,
}

/// A map holding at most `budget` bytes of entries, as each insert
/// counts them, by letting go of the least recently read.
///
/// Going over the budget lets go of entries until a quarter of the budget
/// is free again, so eviction is a walk of the map now and then rather
/// than on every insert.
#[derive(Debug)]
pub struct BytesLru<K, V> {
    map: BTreeMap<K, Slot<V>>,
    budget: usize,
    bytes: usize,
    clock: u64,
    evicted: u64,
}

impl<K: Ord, V> BytesLru<K, V> {
    /// An empty map holding at most `budget` bytes.
    #[must_use]
    pub fn new(budget: usize) -> Self {
        Self {
            map: BTreeMap::new(),
            budget,
            bytes: 0,
            clock: 0,
            evicted: 0,
        }
    }

    /// The value under `key`, noted as read now.
    pub fn get<Q>(&mut self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        self.clock += 1;
        let now = self.clock;
        self.map.get_mut(key).map(|slot| {
            slot.used = now;
            &slot.value
        })
    }

    /// Hold `value` under `key`, counted as taking `bytes`, letting go of
    /// the least recently read entries where the map then holds more
    /// than its budget. A value larger than the whole budget is not held.
    pub fn insert(&mut self, key: K, value: V, bytes: usize) {
        if bytes > self.budget {
            return;
        }
        self.clock += 1;
        let slot = Slot {
            value,
            bytes,
            used: self.clock,
        };
        if let Some(before) = self.map.insert(key, slot) {
            self.bytes -= before.bytes;
        }
        self.bytes += bytes;
        if self.bytes > self.budget {
            self.evict();
        }
    }

    /// Let go of the least recently read entries until a quarter of the
    /// budget is free.
    fn evict(&mut self) {
        let target = self.budget - self.budget / 4;
        let mut ages: Vec<(u64, usize)> = self.map.values().map(|s| (s.used, s.bytes)).collect();
        ages.sort_unstable_by_key(|&(used, _)| used);
        let mut held = self.bytes;
        let mut oldest_kept = 0;
        for (used, bytes) in ages {
            if held <= target {
                break;
            }
            held -= bytes;
            oldest_kept = used + 1;
        }
        let before = self.map.len();
        self.map.retain(|_, slot| slot.used >= oldest_kept);
        self.evicted += u64::try_from(before - self.map.len()).unwrap_or(u64::MAX);
        self.bytes = self.map.values().map(|s| s.bytes).sum();
    }

    /// The keys held, in their order.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }

    /// How many entries are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether nothing is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// The bytes the held entries were counted as taking.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// How many entries were let go of to stay within the budget, ever.
    #[must_use]
    pub fn evicted(&self) -> u64 {
        self.evicted
    }

    /// Let go of every entry.
    pub fn clear(&mut self) {
        self.map.clear();
        self.bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::BytesLru;

    #[test]
    fn stays_within_its_budget_and_keeps_what_was_read_last() {
        let mut lru = BytesLru::new(100);
        for k in 0..10 {
            lru.insert(k, k, 10);
        }
        assert_eq!(lru.bytes(), 100);
        assert_eq!(lru.evicted(), 0);
        // Reading 0 makes it the most recent; 1 is now the oldest.
        assert_eq!(lru.get(&0), Some(&0));
        lru.insert(10, 10, 10);
        assert!(lru.bytes() <= 75, "a quarter is freed: {}", lru.bytes());
        assert_eq!(lru.get(&0), Some(&0), "the entry read last stays");
        assert_eq!(lru.get(&1), None, "the oldest went");
        assert_eq!(lru.get(&10), Some(&10), "the one just written stays");
        assert_eq!(
            lru.evicted(),
            11 - u64::try_from(lru.len()).expect("a count")
        );
    }

    #[test]
    fn a_rewritten_key_is_counted_once() {
        let mut lru = BytesLru::new(100);
        lru.insert("a", 1, 40);
        lru.insert("a", 2, 30);
        assert_eq!(lru.bytes(), 30);
        assert_eq!(lru.len(), 1);
        assert_eq!(lru.get("a"), Some(&2));
    }

    #[test]
    fn a_value_larger_than_the_budget_is_not_held() {
        let mut lru = BytesLru::new(10);
        lru.insert(1, 1, 11);
        assert!(lru.is_empty());
        assert_eq!(lru.bytes(), 0);
    }

    #[test]
    fn repeated_reads_of_one_working_set_never_evict_it() {
        let mut lru = BytesLru::new(1_000);
        for k in 0..2_000 {
            lru.insert(k, (), 10);
        }
        let working: Vec<i32> = (1_990..2_000).collect();
        for _ in 0..50 {
            for k in &working {
                assert!(lru.get(k).is_some());
            }
            lru.insert(-1, (), 10);
        }
        assert!(lru.bytes() <= 1_000);
    }
}
