//! The model a product built from a document, as the shared crates read it.

use std::any::Any;
use std::fmt::Debug;
use std::sync::Arc;

/// The model a product built. The shared crates read it only through this trait; the product
/// reads its own type back through [`DocumentModel::as_any`].
///
/// Threads share a model, which [`SharedModel`] asks of it and not this trait: the compiler
/// proves a supertrait for each entry of a type's method table, and to prove `Send` and `Sync`
/// of a model it walks every schema type the model reaches.
pub trait DocumentModel: Any + Debug {
    fn as_any(&self) -> &dyn Any;
    /// Model equality, for the differential test: `other` is the same model when it is the
    /// product's type and equal to this one.
    fn same(&self, other: &dyn DocumentModel) -> bool;
}

/// A model as a build and its readers share it.
pub type SharedModel = Arc<dyn DocumentModel + Send + Sync>;
