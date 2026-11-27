//! The numbers the elements of an authored module state, which the writer asks when it
//! reports a bare number: only a number an author wrote is reported.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::node::{FastBuild, Source};

/// The numbers each element of an authored module states, by its source
/// (a deck build collects them), with every question asked of them since they were
/// collected, so a part taken from the build before can ask its questions again.
#[derive(Debug, Default)]
pub struct AuthoredNumbers {
    numbers: Arc<NumberIndex>,
    asked: RefCell<Vec<(Source, f64)>>,
}

/// The numbers the elements written at each source state, each with how many elements
/// state it: an element written in a function stands at the source for every call.
#[derive(Debug, Clone, Default)]
pub struct NumberIndex(HashMap<Source, HashMap<u64, u32, FastBuild>, FastBuild>);

impl NumberIndex {
    pub fn add(&mut self, numbers: &[(Source, Vec<f64>)]) {
        for (source, stated) in numbers {
            let counts = self.0.entry(source.clone()).or_default();
            // A NaN equals no number asked of it.
            for n in stated.iter().filter(|n| !n.is_nan()) {
                *counts.entry(n.to_bits()).or_default() += 1;
            }
        }
    }

    pub fn remove(&mut self, numbers: &[(Source, Vec<f64>)]) {
        for (source, stated) in numbers {
            let Some(counts) = self.0.get_mut(source) else {
                continue;
            };
            for n in stated.iter().filter(|n| !n.is_nan()) {
                if let Some(count) = counts.get_mut(&n.to_bits()) {
                    *count -= 1;
                    if *count == 0 {
                        counts.remove(&n.to_bits());
                    }
                }
            }
            if counts.is_empty() {
                self.0.remove(source);
            }
        }
    }

    pub fn states(&self, source: &Source, n: f64) -> bool {
        self.0
            .get(source)
            .is_some_and(|counts| counts.contains_key(&n.to_bits()))
    }
}

impl AuthoredNumbers {
    /// Sets the numbers the element written at `source` states.
    pub fn insert(&mut self, source: Source, numbers: Vec<f64>) {
        let index = Arc::make_mut(&mut self.numbers);
        index.0.remove(&source);
        index.add(&[(source, numbers)]);
    }

    /// The numbers of `index`, with no question asked yet.
    pub fn of(index: Arc<NumberIndex>) -> Self {
        AuthoredNumbers {
            numbers: index,
            asked: RefCell::new(Vec::new()),
        }
    }

    /// Whether the element written at `source` states the number `n` in its props,
    /// recorded as asked.
    pub fn states(&self, source: Option<&Source>, n: f64) -> bool {
        let Some(source) = source else { return false };
        self.asked.borrow_mut().push((source.clone(), n));
        self.answer(source, n)
    }

    /// [`states`](Self::states), not recorded.
    pub fn answer(&self, source: &Source, n: f64) -> bool {
        self.numbers.states(source, n)
    }

    /// How many questions were asked so far.
    pub fn asked(&self) -> usize {
        self.asked.borrow().len()
    }

    /// The questions asked since the first `from`, each once, with their answers.
    pub fn answers_since(&self, from: usize) -> Vec<(Source, f64, bool)> {
        let asked = self.asked.borrow();
        let mut out: Vec<(Source, f64, bool)> = Vec::new();
        for (source, n) in asked.get(from..).unwrap_or_default() {
            if !out
                .iter()
                .any(|(s, m, _)| s == source && m.to_bits() == n.to_bits())
            {
                out.push((source.clone(), *n, self.answer(source, *n)));
            }
        }
        out
    }
}
