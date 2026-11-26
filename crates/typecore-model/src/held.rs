//! A value held by every copy of the structure that holds it, until a copy changes it.

use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// A value shared by the copies of the structure that holds it: cloning it is one count, equal
/// values that are the very same value compare without being read, and a change through `&mut`
/// copies the value for the changing copy alone.
///
/// A build keeps the chart, diagram and tag parts of each slide it made and a later build takes
/// them again; holding them so makes taking, comparing and letting go of a part cost the same
/// whatever the part holds.
pub struct Held<T>(Arc<T>);

impl<T> Held<T> {
    /// `value`, held.
    pub fn new(value: T) -> Self {
        Held(Arc::new(value))
    }

    /// Whether `a` and `b` are the same value, not merely equal ones.
    pub fn ptr_eq(a: &Held<T>, b: &Held<T>) -> bool {
        Arc::ptr_eq(&a.0, &b.0)
    }
}

impl<T: Clone> Held<T> {
    /// The value, taken when no other copy holds it, else copied.
    pub fn into_inner(self) -> T {
        Arc::try_unwrap(self.0).unwrap_or_else(|held| (*held).clone())
    }
}

impl<T> Clone for Held<T> {
    fn clone(&self) -> Self {
        Held(Arc::clone(&self.0))
    }
}

impl<T> From<T> for Held<T> {
    fn from(value: T) -> Self {
        Held::new(value)
    }
}

impl<T> Deref for Held<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> DerefMut for Held<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl<T: PartialEq> PartialEq for Held<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

impl<T: Eq> Eq for Held<T> {}

impl<T: Default> Default for Held<T> {
    fn default() -> Self {
        Held::new(T::default())
    }
}

impl<T: fmt::Debug> fmt::Debug for Held<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
