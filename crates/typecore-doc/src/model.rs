//! The model a product built from a document, as the shared crates read it.

use std::any::Any;
use std::fmt::Debug;

/// The model a product built. The shared crates read it only through this trait; the product
/// reads its own type back through [`DocumentModel::as_any`].
pub trait DocumentModel: Any + Debug + Send + Sync {
    fn as_any(&self) -> &dyn Any;
    /// Model equality, for the differential test: `other` is the same model when it is the
    /// product's type and equal to this one.
    fn same(&self, other: &dyn DocumentModel) -> bool;
}
