//! The numbers the elements of an authored module state, which the writer asks when it
//! reports a bare number: only a number an author wrote is reported.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use crate::node::{FastBuild, Source};

/// The numbers each element of an authored module states, by its source
/// (a deck build collects them), with every question asked of them since they were
/// collected, so a part taken from the build before can ask its questions again.
#[derive(Debug, Default)]
pub struct AuthoredNumbers {
    numbers: Arc<NumberIndex>,
    /// The elements read anew since the index was made, which answer before it.
    edit: Arc<NumberEdit>,
    asked: RefCell<Vec<(Source, f64)>>,
}

/// The numbers the elements written at each source state, with how many elements stand
/// there and how many of them state each number: an element written in a function stands at
/// the source for every call.
#[derive(Debug, Clone, Default)]
pub struct NumberIndex(HashMap<Source, Stated, FastBuild>);

/// What the elements written at one source state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Stated {
    elements: u32,
    /// Each number, by its bits, with how many of the elements state it. A NaN equals no
    /// number asked of it, so none is held.
    counts: HashMap<u64, u32, FastBuild>,
}

impl Stated {
    fn add(&mut self, stated: &[f64]) {
        self.elements += 1;
        for n in stated.iter().filter(|n| !n.is_nan()) {
            *self.counts.entry(n.to_bits()).or_default() += 1;
        }
    }

    fn remove(&mut self, stated: &[f64]) {
        self.elements = self.elements.saturating_sub(1);
        for n in stated.iter().filter(|n| !n.is_nan()) {
            if let Some(count) = self.counts.get_mut(&n.to_bits()) {
                *count -= 1;
                if *count == 0 {
                    self.counts.remove(&n.to_bits());
                }
            }
        }
    }

    fn states(&self, n: f64) -> bool {
        self.counts.contains_key(&n.to_bits())
    }
}

/// The elements of an index read anew, held apart from it until [`NumberIndex::apply`]: what
/// stands at every source one of them stood or stands at. A build that may still be given up
/// asks its numbers through it ([`AuthoredNumbers::edited`]) and leaves the index as it is.
///
/// Bound: one entry per source of the elements read anew.
#[derive(Debug, Clone, Default)]
pub struct NumberEdit(HashMap<Source, Edited, FastBuild>);

/// What stands at one source once its elements are read anew, and how many elements that were
/// not read anew stand there.
#[derive(Debug, Clone, Default)]
struct Edited {
    now: Stated,
    others: u32,
}

impl NumberIndex {
    pub fn add(&mut self, numbers: &[(Source, Vec<f64>)]) {
        for (source, stated) in numbers {
            self.0.entry(source.clone()).or_default().add(stated);
        }
    }

    pub fn remove(&mut self, numbers: &[(Source, Vec<f64>)]) {
        for (source, stated) in numbers {
            if let Some(held) = self.0.get_mut(source) {
                held.remove(stated);
                if held.elements == 0 {
                    self.0.remove(source);
                }
            }
        }
    }

    pub fn states(&self, source: &Source, n: f64) -> bool {
        self.0.get(source).is_some_and(|held| held.states(n))
    }

    /// The index with the elements of `was` read anew as those of `is`, held apart.
    #[must_use]
    pub fn edit<'n>(
        &self,
        was: impl IntoIterator<Item = &'n (Source, Vec<f64>)>,
        is: impl IntoIterator<Item = &'n (Source, Vec<f64>)>,
    ) -> NumberEdit {
        let held = |source: &Source| {
            let now = self.0.get(source).cloned().unwrap_or_default();
            Edited {
                others: now.elements,
                now,
            }
        };
        let mut edit = NumberEdit::default();
        for (source, stated) in was {
            let at = edit.0.entry(source.clone()).or_insert_with(|| held(source));
            at.now.remove(stated);
            at.others = at.now.elements;
        }
        for (source, stated) in is {
            let at = edit.0.entry(source.clone()).or_insert_with(|| held(source));
            at.now.add(stated);
        }
        edit
    }

    /// Makes `edit`, an edit of this index ([`NumberIndex::edit`]), part of it.
    pub fn apply(&mut self, edit: NumberEdit) {
        for (source, at) in edit.0 {
            if at.now.elements == 0 {
                self.0.remove(&source);
            } else {
                self.0.insert(source, at.now);
            }
        }
    }
}

impl NumberEdit {
    /// The numbers `index`, the one edited, answers otherwise from now on at a source where an
    /// element that was not read anew stands too: what a part of that element may have asked.
    /// An answer that changes at any other source is one only the elements read anew ask for.
    pub fn answered_anew<'e>(
        &'e self,
        index: &'e NumberIndex,
    ) -> impl Iterator<Item = (&'e Source, f64)> {
        self.0
            .iter()
            .filter(|(_, at)| at.others > 0)
            .flat_map(|(source, at)| {
                let before = index.0.get(source);
                let gone = before
                    .into_iter()
                    .flat_map(|b| b.counts.keys())
                    .filter(move |n| !at.now.counts.contains_key(*n));
                let come = at
                    .now
                    .counts
                    .keys()
                    .filter(move |n| !before.is_some_and(|b| b.counts.contains_key(*n)));
                gone.chain(come).map(move |n| (source, f64::from_bits(*n)))
            })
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
        AuthoredNumbers::edited(index, Arc::default())
    }

    /// The numbers of `index` with `edit`, an edit of it, made; no question asked yet.
    pub fn edited(index: Arc<NumberIndex>, edit: Arc<NumberEdit>) -> Self {
        AuthoredNumbers {
            numbers: index,
            edit,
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
        match self.edit.0.get(source) {
            Some(at) => at.now.states(n),
            None => self.numbers.states(source, n),
        }
    }

    /// How many questions were asked so far.
    pub fn asked(&self) -> usize {
        self.asked.borrow().len()
    }

    /// The questions asked since the first `from`, each once, with their answers.
    pub fn answers_since(&self, from: usize) -> Vec<(Source, f64, bool)> {
        self.answers_in(from..self.asked())
    }

    /// The questions asked from the one at `range`'s start to its end, each once, with their
    /// answers.
    pub fn answers_in(&self, range: Range<usize>) -> Vec<(Source, f64, bool)> {
        let asked = self.asked.borrow();
        let mut out: Vec<(Source, f64, bool)> = Vec::new();
        for (source, n) in asked.get(range).unwrap_or_default() {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: u32) -> Source {
        Source {
            file: "slide.tsx".into(),
            line,
            column: 1,
            end_line: line,
            end_column: 9,
        }
    }

    fn sorted(answers: impl Iterator<Item = (Source, f64)>) -> Vec<(u32, f64)> {
        let mut out: Vec<(u32, f64)> = answers.map(|(s, n)| (s.line, n)).collect();
        out.sort_by(|a, b| a.partial_cmp(b).unwrap());
        out
    }

    #[test]
    fn an_edit_answers_as_the_index_it_is_made_part_of() {
        let mut index = NumberIndex::default();
        // Another element of line 1, which states the first one's number too.
        let other = [(at(1), vec![24.0])];
        let was = [(at(1), vec![24.0]), (at(2), vec![8.0]), (at(3), vec![])];
        index.add(&other);
        index.add(&was);
        let is = [(at(1), vec![25.0]), (at(4), vec![8.0, f64::NAN])];
        let edit = index.edit(&was, &is);
        // The index itself stands as it was.
        assert!(index.states(&at(2), 8.0) && !index.states(&at(4), 8.0));
        // Line 1 holds an element that was not read anew: only its new number changes an
        // answer, for the other one states 24 still.
        assert_eq!(
            sorted(edit.answered_anew(&index).map(|(s, n)| (s.clone(), n))),
            [(1, 25.0)]
        );
        let edited = AuthoredNumbers::edited(Arc::new(index.clone()), Arc::new(edit.clone()));
        index.apply(edit);
        let mut whole = NumberIndex::default();
        whole.add(&other);
        whole.add(&is);
        for line in 1..=4 {
            for n in [8.0, 24.0, 25.0, f64::NAN] {
                let answer = whole.states(&at(line), n);
                assert_eq!(edited.answer(&at(line), n), answer, "line {line}, {n}");
                assert_eq!(index.states(&at(line), n), answer, "line {line}, {n}");
            }
        }
        assert_eq!(index.0, whole.0);
    }

    #[test]
    fn an_answer_changes_for_the_others_at_a_source_that_state_no_number() {
        let mut index = NumberIndex::default();
        let was = [(at(1), vec![24.0])];
        index.add(&[(at(1), vec![])]);
        index.add(&was);
        let edit = index.edit(&was, &[(at(1), vec![30.0])]);
        assert_eq!(
            sorted(edit.answered_anew(&index).map(|(s, n)| (s.clone(), n))),
            [(1, 24.0), (1, 30.0)]
        );
        // With no other element at the source nobody else asks.
        index.remove(&[(at(1), vec![])]);
        let edit = index.edit(&was, &[(at(1), vec![30.0])]);
        assert_eq!(edit.answered_anew(&index).count(), 0);
    }
}
