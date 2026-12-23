//! What a product gives a check of one of its documents: the state it keeps between checks
//! ([`ProductChecks`]), one check's steps over a built document ([`ProductCheck`]), and the
//! answers it computes beside the report from the same reading ([`ProductAnswer`]).
//!
//! A check runs the build's own diagnostics, then the product's review, the glossary's reading,
//! the product's glossary review, the translation check, the fixes, and last the product's plan
//! check, so a finding of the plan carries no fixes. The review and the answers read the
//! document's texts once.
//!
//! The steps that read the document's parts answer a future that yields between them
//! (`typecore_registry::steps`): [`CheckSource::begin`], which reads the parts and reviews them,
//! and [`ProductCheck::terms`]. An owner may stop running such a future at any yield and let
//! it go; a product keeps what it read until then, so the next check reads the rest.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use serde::Serialize;
use typecore_doc::Built;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_doc::LocalBoxFuture;
use typecore_font::AppFonts;
use typecore_registry::glossary::GlossaryFile;
use typecore_registry::steps::Pace;
use typecore_registry::{Diagnostic, Measured, Node};

use crate::CheckReport;

/// One run over a document's files: the tree they evaluated to, the document built from it,
/// and the report of both.
#[derive(Debug, Clone)]
pub struct Run {
    pub tree: Option<Node>,
    pub built: Option<Built>,
    pub report: CheckReport,
}

/// The answers beside the check an analysis computes from the same reading of the document.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Wants {
    /// The layout report.
    pub layout: bool,
    /// The document context.
    pub context: bool,
}

/// A product's answer beside a check, written as the product writes it.
pub trait ProductAnswer: erased_serde::Serialize + fmt::Debug + Send + Sync + 'static {
    fn as_any(&self) -> &dyn Any;
    /// The answer as its own type, taken out of the box.
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send>;
    fn clone_box(&self) -> Box<dyn ProductAnswer>;
    /// Whether `other` is the same answer.
    fn same(&self, other: &dyn ProductAnswer) -> bool;
}

impl<T> ProductAnswer for T
where
    T: Serialize + Clone + PartialEq + fmt::Debug + Send + Sync + 'static,
{
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }

    fn clone_box(&self) -> Box<dyn ProductAnswer> {
        Box::new(self.clone())
    }

    fn same(&self, other: &dyn ProductAnswer) -> bool {
        other.as_any().downcast_ref::<T>() == Some(self)
    }
}

erased_serde::serialize_trait_object!(ProductAnswer);

impl Clone for Box<dyn ProductAnswer> {
    fn clone(&self) -> Self {
        self.as_ref().clone_box()
    }
}

impl PartialEq for Box<dyn ProductAnswer> {
    fn eq(&self, other: &Self) -> bool {
        self.as_ref().same(other.as_ref())
    }
}

/// The answers a check computed beside its report, those [`Wants`] asked for.
#[derive(Debug, Clone, Default)]
pub struct Answers {
    pub layout: Option<Box<dyn ProductAnswer>>,
    pub context: Option<Box<dyn ProductAnswer>>,
}

/// The built document a check reads.
#[derive(Clone, Copy)]
pub struct CheckOf<'a> {
    pub files: &'a Files,
    pub tree: &'a Node,
    pub built: &'a Built,
    pub fonts: Option<&'a Arc<AppFonts>>,
    pub wants: Wants,
    /// How many parts the check reads between two yields.
    pub pace: Pace,
}

/// One check's steps over a built document, run in this order.
pub trait ProductCheck {
    /// What the document's texts were measured with.
    fn measured(&self) -> Measured;
    /// The product's review findings, which follow the build's own, each shared with what the
    /// product keeps for the next check.
    fn review(&mut self) -> Vec<Arc<Diagnostic>>;
    /// The glossary findings over the document's texts, against `glossary` where it reads,
    /// each shared with what the product keeps for the next check; yields between the parts
    /// it reads.
    fn terms<'b>(
        &'b mut self,
        glossary: Option<&'b GlossaryFile>,
    ) -> LocalBoxFuture<'b, Vec<Arc<Diagnostic>>>;
    /// Whether a term's findings wait for the word dictionary.
    fn terms_pending(&self) -> bool;
    /// The plan findings, which come after the fixes are given, each shared with what the
    /// product keeps for the next check.
    fn plan(&mut self) -> Vec<Arc<Diagnostic>>;
    /// The answers the check was asked for.
    fn answers(self: Box<Self>) -> Answers;
}

/// What begins a product's check of a built document: the state an owner keeps between
/// checks, or one made for a single check.
pub trait CheckSource {
    /// The check of `of`, the faces under the document's fonts folder in `folder`; yields
    /// between the runs of parts `of.pace` gives.
    fn begin<'a>(
        &'a mut self,
        of: CheckOf<'a>,
        folder: &'a mut DocumentFaces,
    ) -> LocalBoxFuture<'a, Box<dyn ProductCheck + 'a>>;
}

/// What a product keeps between the checks of one document, read back by its own type.
///
/// It moves between threads with the owner of the checks, which asks `Send` of the object
/// ([`crate::Caches`]) and not of this trait: the compiler proves a supertrait for each entry of
/// a type's method table, and a product's state reaches every type of its model.
pub trait ProductChecks: CheckSource + Any {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    /// Drops what a change of a file beside the modules, or another variant selection, can
    /// move: the measures of the texts and the review.
    fn clear(&mut self);
    /// How many parts had their texts measured rather than taken from what is kept.
    fn measured(&self) -> u64;
}
