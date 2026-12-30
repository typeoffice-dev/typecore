//! A node, its props and its children to the XML of one element, through the model's
//! binding tables.
//!
//! A prop is named after a field (`spPr`) or, for a choice field, after one of its
//! variants (`solidFill`). A prop object writes a child element, a list repeats it, and
//! `true` writes an empty one. A child node fills the field or choice whose element type
//! is its component; text fills the element's own text, or the text slot the registry
//! names for the type. Fields are written in schema order whatever order the props and
//! children came in.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use typecore_ooxml::{FieldBinding, FieldKind, TypeBinding};

use typecore_model::ids::{NodeId, guid};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

use crate::Registry;
use crate::authored::AuthoredNumbers;
use crate::diagnostic::{
    Applicability, Code, Diagnostic, Fix, Site, nearest, value_range, wrap_edits,
};
use crate::fix_kind::FixKind;
use crate::keys::{is_shape_number, kebab, key_is_shape_number};
use crate::node::{Child, ElementPath, Node, Prop, Source};
use crate::profile::{Profile, Profiles};
use crate::queries::ProductQueries;
use crate::units::lexical;
use crate::{alternate, compatibility, namespace, read, rels};

mod content;
mod element;
mod names;
mod registration;

use content::*;
pub use names::*;

/// Where text children go in a type that has no text of its own.
pub enum TextSlot {
    /// Into this simple child element (`a:t` of a run).
    Field(&'static str),
    /// Into a new child of this component (a paragraph's text becomes runs).
    Wrap(&'static str),
}

/// What a child node or a prop fills.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Field(usize),
    Variant(usize, usize),
}

/// Every field or choice variant whose element is of the type component `name` names.
pub fn targets_for(registry: &Registry, ty: &TypeBinding, name: &str) -> Vec<Target> {
    let mut out = Vec::new();
    for (i, f) in ty.fields.iter().enumerate() {
        match f.kind {
            FieldKind::Child => {
                if let Some(element) = f.element
                    && registry.answers_to(&element(), name)
                {
                    out.push(Target::Field(i));
                }
            }
            FieldKind::Choice => {
                if let Some(choice) = f.choice {
                    for (j, v) in choice().variants.iter().enumerate() {
                        if let Some(element) = v.element(Some(registry.product().extensions))
                            && registry.answers_to(&element(), name)
                        {
                            out.push(Target::Variant(i, j));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The element name a field or choice variant of `ty` writes.
fn target_xml(ty: &TypeBinding, target: Target) -> Option<&'static str> {
    match target {
        Target::Field(i) => ty.fields.get(i).map(|f| f.xml),
        Target::Variant(i, j) => ty
            .fields
            .get(i)
            .and_then(|f| f.choice)
            .and_then(|c| c().variants.get(j).map(|v| v.xml)),
    }
}

/// The one field or choice variant a child node of component `name` fills in `ty`, or
/// how many it could fill when that is not one. Where several take the component's type
/// (`p:contentPart` and `p14:contentPart` in a shape tree), the child fills the one whose
/// element is in `ty`'s own namespace; the others are written as their props.
pub fn child_target(registry: &Registry, ty: &TypeBinding, name: &str) -> Result<Target, usize> {
    let targets = targets_for(registry, ty, name);
    if let [only] = targets.as_slice() {
        return Ok(*only);
    }
    let own = ty.ct.split_once(':').map(|(prefix, _)| prefix);
    let native: Vec<Target> = targets
        .iter()
        .copied()
        .filter(|t| {
            target_xml(ty, *t)
                .and_then(|x| x.split_once(':'))
                .map(|(prefix, _)| prefix)
                == own
        })
        .collect();
    match native.as_slice() {
        [only] if own.is_some() => Ok(*only),
        _ => Err(targets.len()),
    }
}

/// The fields `count` children of component `name` fill in `ty`, in schema order, when
/// they are as many as the single fields of `ty` that take the component's type, are all
/// it could fill and no prop fills (`filled`): a fraction's numerator and denominator,
/// read in that order. Empty otherwise, which leaves the children ambiguous.
fn in_schema_order(
    registry: &Registry,
    ty: &TypeBinding,
    name: &str,
    count: usize,
    filled: impl Fn(usize) -> bool,
) -> VecDeque<usize> {
    let fields: VecDeque<usize> = schema_order_fields(registry, ty, name)
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !filled(*i))
        .collect();
    if fields.len() == count {
        fields
    } else {
        VecDeque::new()
    }
}

/// The single fields of `ty` children of component `name` fill in schema order, when
/// every field and variant taking the component is a single field and there are several
/// (`m:num` and `m:den` of `m:f`); `None` otherwise.
pub fn schema_order_fields(
    registry: &Registry,
    ty: &TypeBinding,
    name: &str,
) -> Option<Vec<usize>> {
    let fields: Vec<usize> = targets_for(registry, ty, name)
        .iter()
        .map(|t| match t {
            Target::Field(i) if !ty.fields[*i].many => Some(*i),
            _ => None,
        })
        .collect::<Option<_>>()?;
    (fields.len() > 1).then_some(fields)
}

/// A keyed node being written: its key and the path it is written at. Two nodes stating one
/// key tell apart from one node whose shape registers more than once by where they are
/// written: a node registers under the one path it was pushed with, while the nodes of a
/// library expansion all carry the call's element path and source and stand apart only by
/// their write paths.
#[derive(Debug, Clone)]
pub struct Keyed {
    key: String,
    path: String,
}

/// What one element writing call needs besides the node.
pub struct Writer<'r> {
    pub registry: &'r Registry,
    /// What the writer asks the product when it refuses a child or text.
    queries: &'r dyn ProductQueries,
    pub findings: Vec<Diagnostic>,
    /// Prefixes the written XML uses, for the root's namespace declarations.
    prefixes: BTreeSet<String>,
    /// Shape IDs given out in the current part.
    ids: BTreeSet<u32>,
    /// The current part's relationships.
    pub rels: Vec<Relationship>,
    /// The keyed nodes being written, innermost last; `None` for a node with no key.
    key_stack: Vec<Option<Keyed>>,
    /// Where the node being written was written: a diagnostic placed at its source takes
    /// its call stack and its element.
    writing: Site,
    /// The ID each keyed shape of the current part took, by its escaped key.
    key_ids: BTreeMap<String, String>,
    /// The node that took each key of the current part first, by its escaped key.
    key_owners: BTreeMap<String, Keyed>,
    /// The product's parts written so far, across parts ([`crate::product::ProductWriting::new_parts`]).
    pub parts: Box<dyn Any>,
    /// Set while an alternate content branch is written: the branch holds some of its
    /// element's fields, so the required ones it lacks are not filled in.
    branch: bool,
    /// The deck's preserved files (`preserved/…`), by deck path, shared with whoever read them.
    pub preserved: Arc<BTreeMap<String, String>>,
    /// The elements the current part wrote from preserved files, by namespace and local
    /// name: the model reads them as XML it keeps, which is what they are.
    pub wrote_preserved: BTreeSet<(String, String)>,
    /// The complex types of the elements the current part wrote `mc:AlternateContent`
    /// in: the model keeps one whose branches it cannot choose whole, as XML, after the
    /// writer typed each branch against that type.
    pub wrote_alternates: BTreeSet<&'static str>,
    /// The profile each module is checked with; `None` writes with no lint rule, as a
    /// fragment written outside a deck build is.
    pub profiles: Option<Profiles>,
    /// The numbers each element of an authored module states, by its source: the only
    /// bare numbers the unit rule reports.
    pub authored_numbers: AuthoredNumbers,
    /// The build unit being written, when the current part is one: the prefix a reference to
    /// it is written with, its key and the element path of its node, which the creation IDs of
    /// its elements are made from.
    unit: Option<(&'static str, String, String)>,
    /// How many elements of the current part took each creation ID seed so far.
    creation_seeds: BTreeMap<String, usize>,
    /// The sketched shapes whose path the layout writes once it has fitted them to their text
    /// (a laid part's `PartPlan::fits` that are also its `sketches`), by element path: the
    /// writer leaves their custom geometry awaiting the path, so one build generates each
    /// path once, at the fitted size.
    pub sketched_after_fit: BTreeSet<ElementPath>,
}

impl<'r> Writer<'r> {
    pub fn new(registry: &'r Registry, queries: &'r dyn ProductQueries) -> Self {
        Writer {
            registry,
            queries,
            findings: Vec::new(),
            prefixes: BTreeSet::new(),
            ids: BTreeSet::new(),
            rels: Vec::new(),
            key_stack: Vec::new(),
            writing: Site::default(),
            key_ids: BTreeMap::new(),
            key_owners: BTreeMap::new(),
            parts: (registry.product().writing.new_parts)(),
            branch: false,
            preserved: Arc::default(),
            wrote_preserved: BTreeSet::new(),
            wrote_alternates: BTreeSet::new(),
            profiles: None,
            authored_numbers: AuthoredNumbers::default(),
            unit: None,
            creation_seeds: BTreeMap::new(),
            sketched_after_fit: BTreeSet::new(),
        }
    }
}
