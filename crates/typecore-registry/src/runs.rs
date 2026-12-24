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

    /// Puts `new` in place of `old`, the very run this list was given
    /// ([`Runs::extend_shared`]). Answers false, with nothing changed, where the list does not
    /// hold it, or where one of the two alone is empty: an empty run stands at no place.
    pub fn replace_run(&mut self, old: &Arc<[T]>, new: &Arc<[T]>) -> bool {
        if old.is_empty() || new.is_empty() {
            return old.is_empty() && new.is_empty();
        }
        let Some(run) = self.runs.iter_mut().find(|run| Arc::ptr_eq(run, old)) else {
            return false;
        };
        self.closed = self.closed - old.len() + new.len();
        *run = Arc::clone(new);
        true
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_replaced_where_it_stands_and_shares_the_others() {
        let runs: Vec<Arc<[u8]>> = [&[1, 2][..], &[3], &[3]].map(Arc::from).to_vec();
        let mut list = Runs::default();
        for run in &runs {
            list.extend_shared(run);
        }
        list.push(9);
        let new: Arc<[u8]> = Arc::from(&[7, 8, 8][..]);
        assert!(list.replace_run(&runs[2], &new));
        assert_eq!(
            list.iter().copied().collect::<Vec<_>>(),
            [1, 2, 3, 7, 8, 8, 9]
        );
        assert_eq!(list.len(), 7);
        assert!(Arc::ptr_eq(&list.shared()[1], &runs[1]));
        // The run replaced stands in the list no more, though an equal one does.
        let before = list.clone();
        assert!(!list.replace_run(&runs[2], &new));
        let empty: Arc<[u8]> = Arc::from(&[][..]);
        assert!(!list.replace_run(&runs[1], &empty) && !list.replace_run(&empty, &new));
        assert!(list.replace_run(&empty, &empty));
        assert_eq!(list, before);
    }
}
