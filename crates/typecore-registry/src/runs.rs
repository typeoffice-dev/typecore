//! A list held as runs shared with the builds that made them.

use std::sync::Arc;

/// Items in order, held as runs shared with the builds that made them: a part taken from the
/// build before adds the run it made then, so a build that changed one part copies no other
/// part's items.
#[derive(Debug, Clone)]
pub struct Runs<T> {
    runs: Vec<Arc<[T]>>,
    /// The items added since the last run closed.
    open: Vec<T>,
    closed: usize,
}

impl<T> Default for Runs<T> {
    fn default() -> Self {
        Runs {
            runs: Vec::new(),
            open: Vec::new(),
            closed: 0,
        }
    }
}

impl<T> Runs<T> {
    pub fn len(&self) -> usize {
        self.closed + self.open.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.runs.iter().flat_map(|r| r.iter()).chain(&self.open)
    }

    /// The runs closed so far, each shared with the lists it was added to, in order; the
    /// items added after the last of them are [`Runs::open`].
    pub fn shared(&self) -> &[Arc<[T]>] {
        &self.runs
    }

    /// The items added since the last run closed, after every run of [`Runs::shared`].
    pub fn open(&self) -> &[T] {
        &self.open
    }

    pub fn push(&mut self, item: T) {
        self.open.push(item);
    }

    /// Closes the items added since the last run into one.
    fn close(&mut self) {
        if !self.open.is_empty() {
            self.closed += self.open.len();
            self.runs.push(std::mem::take(&mut self.open).into());
        }
    }

    /// Where the next item added stands, a run boundary.
    pub fn mark(&mut self) -> usize {
        self.close();
        self.len()
    }

    /// Adds `run` as it is, shared.
    pub fn extend_shared(&mut self, run: &Arc<[T]>) {
        if run.is_empty() {
            return;
        }
        self.close();
        self.closed += run.len();
        self.runs.push(Arc::clone(run));
    }
}

impl<T: Clone> Runs<T> {
    /// Keeps the items `keep` answers true for, in order.
    pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        let kept: Vec<T> = self.iter().filter(|s| keep(s)).cloned().collect();
        *self = Runs::from(kept);
    }

    /// The items added since the boundary `at` ([`Runs::mark`]), as one run: the runs after
    /// it are read from the end, so the cost is theirs, not the list's.
    pub fn since(&mut self, at: usize) -> Arc<[T]> {
        self.close();
        let mut start = self.closed;
        let mut first = self.runs.len();
        while first > 0 && start - self.runs[first - 1].len() >= at {
            first -= 1;
            start -= self.runs[first].len();
        }
        match &self.runs[first..] {
            [] => Arc::from(Vec::new()),
            [one] => Arc::clone(one),
            many => many.iter().flat_map(|r| r.iter().cloned()).collect(),
        }
    }
}

impl<T> From<Vec<T>> for Runs<T> {
    fn from(open: Vec<T>) -> Self {
        Runs {
            open,
            ..Runs::default()
        }
    }
}

impl<T> FromIterator<T> for Runs<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        iter.into_iter().collect::<Vec<_>>().into()
    }
}

impl<T: PartialEq> PartialEq for Runs<T> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl<T> Extend<T> for Runs<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        self.open.extend(iter);
    }
}

impl<'a, T> IntoIterator for &'a Runs<T> {
    type Item = &'a T;
    type IntoIter = Box<dyn Iterator<Item = &'a T> + 'a>;

    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}
