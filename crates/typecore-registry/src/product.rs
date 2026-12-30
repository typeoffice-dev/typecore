//! What a product registers with the component mechanism: the package a document imports its
//! components from, its schema rows and the rules that gather children, what it writes beyond
//! its bindings, and the names of the element types the declarations give. A registry is made
//! from one product's registration ([`crate::Registry::new`]); every table read through the
//! registry is the product's.

use std::any::Any;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use typecore_model::facets::FacetTables;
use typecore_model::relationship::{RelKind, RelTarget};
use typecore_ooxml::{ExtensionSet, TokenBinding, TypeBinding};

use crate::diagnostic::{CORE_CODES, Code, CodeSpec, Problem};
use crate::node::{Node, Prop};
use crate::{REL_ATTRIBUTES, Registry, SHAPE_REFERENCES, TextSlotSpec, rels};

/// A component's props by name.
type Props = BTreeMap<String, Prop>;

/// The `(type, attribute)` rows of a reference table.
type Rows = Vec<(&'static str, &'static str)>;

/// What a product writes and reads beyond its schema bindings: its convenience props, the
/// sketched outline it writes in place of a geometry, and the `mc:AlternateContent` it reads as
/// one prop.
#[derive(Debug, Clone, Copy)]
pub struct ProductWriting {
    /// Each convenience prop: the complex type it is a prop of, its name, what it is, and the
    /// schema props it writes.
    pub conveniences: &'static [(&'static str, &'static str, &'static str, &'static str)],
    /// What a convenience writes when it writes a name an author also writes for itself.
    pub morph: &'static str,
    /// A `ct` element's props with its convenience props resolved to the schema props they
    /// stand for.
    pub expand: fn(&str, &Props) -> Result<Props, Vec<Problem>>,
    /// A `ct` element's props without its convenience props.
    pub without_conveniences: fn(&str, &Props) -> Props,
    /// The complex types whose line may ask for a sketched outline.
    pub sketched_types: &'static [&'static str],
    /// Whether an element's props ask for a sketched outline.
    pub sketch_requested: fn(&Props) -> bool,
    /// Writes the sketched outline into expanded props; the bool says whether the element's
    /// height follows its text.
    pub write_sketch_path: fn(&Registry, &mut Props, bool) -> Result<(), Problem>,
    /// What an authored `ct` element that states no geometry is written with.
    pub authored_defaults: fn(&str, &mut Props),
    /// The prop an `mc:AlternateContent` of a `ty` element reads as, when the product writes
    /// it from one.
    pub fold_alternate: fn(&TypeBinding, &Node) -> Option<(String, Prop)>,
    /// The referring attributes whose value the product writes as a part of its own in place of
    /// a relationship, by `(type, attribute)`: a presentation's `p:CT_TagsData@r:id` written as
    /// the tag list itself.
    pub part_attributes: &'static [(&'static str, &'static str)],
    /// Writes such a value of the attribute of a type as the product's part into the parts the
    /// writer holds ([`ProductWriting::new_parts`]): the relationship the attribute takes, and
    /// what is wrong with the value, in the order it was found.
    pub write_part: fn(&mut dyn Any, &str, &str, &Prop) -> PartWrite,
    /// The product's parts a writer holds before it writes anything.
    pub new_parts: fn() -> Box<dyn Any>,
    /// The URN the SmartArt definitions the product writes are named under: their `uniqueId`
    /// and the type ids a diagram's data names them by (`{urn}/layout/{name}`).
    pub smartart_urn: &'static str,
}

/// What writing a value as the product's part gave: the relationship the attribute takes, `None`
/// when the value writes no part, and each finding with its code.
#[derive(Debug, Clone, PartialEq)]
pub struct PartWrite {
    pub relationship: Option<(RelKind, RelTarget)>,
    pub findings: Vec<(Code, String)>,
}

/// The product's build unit (a presentation's slide): the complex type of its root, the prefix
/// a reference to one is written with (`slide` in `slide:results`), and the relationship such a
/// reference makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Units {
    pub root: &'static str,
    pub prefix: &'static str,
    pub kind: RelKind,
}

impl ProductWriting {
    /// A product with no rules of its own: no convenience props (an element's props are written
    /// as given), no sketched outline, nothing added to an element that states no geometry, and
    /// every `mc:AlternateContent` read as written.
    pub const NONE: ProductWriting = ProductWriting {
        conveniences: &[],
        morph: "",
        expand: as_given,
        without_conveniences: as_given_props,
        sketched_types: &[],
        sketch_requested: never,
        write_sketch_path: write_nothing,
        authored_defaults: add_nothing,
        fold_alternate: fold_nothing,
        part_attributes: &[],
        write_part: write_no_part,
        new_parts: no_parts,
        smartart_urn: "",
    };
}

fn as_given(_: &str, props: &Props) -> Result<Props, Vec<Problem>> {
    Ok(props.clone())
}

fn as_given_props(_: &str, props: &Props) -> Props {
    props.clone()
}

fn never(_: &Props) -> bool {
    false
}

fn write_nothing(_: &Registry, _: &mut Props, _: bool) -> Result<(), Problem> {
    Ok(())
}

fn add_nothing(_: &str, _: &mut Props) {}

fn write_no_part(_: &mut dyn Any, _: &str, _: &str, _: &Prop) -> PartWrite {
    PartWrite {
        relationship: None,
        findings: Vec::new(),
    }
}

fn no_parts() -> Box<dyn Any> {
    Box::new(())
}

fn fold_nothing(_: &TypeBinding, _: &Node) -> Option<(String, Prop)> {
    None
}

/// A relationship kind a reference states before its target (`prefix` and then the file's
/// path), where the product relates a file by `kind` though the attribute it is written in
/// relates by `attribute`: the build relates the file by `kind`, and a document read back writes
/// the prefix again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatedRelKind {
    pub prefix: &'static str,
    pub attribute: RelKind,
    pub kind: RelKind,
}

impl ProductComponents {
    /// The kind `value`, written in an attribute that relates by `attribute`, states, and the
    /// target after its prefix; `None` where it states none.
    #[must_use]
    pub fn stated_rel_kind<'v>(
        &self,
        attribute: RelKind,
        value: &'v str,
    ) -> Option<(RelKind, &'v str)> {
        self.stated_rel_kinds.iter().find_map(|stated| {
            (stated.attribute == attribute)
                .then(|| value.strip_prefix(stated.prefix))
                .flatten()
                .map(|path| (stated.kind, path))
        })
    }

    /// The prefix a reference of `kind` states before its target; `None` for a kind no prefix
    /// states.
    #[must_use]
    pub fn stated_rel_prefix(&self, kind: RelKind) -> Option<&'static str> {
        self.stated_rel_kinds
            .iter()
            .find(|stated| stated.kind == kind)
            .map(|stated| stated.prefix)
    }

    /// The file of the document `value`, written in the module at `module`, names where a
    /// reference takes it, and what `value` states before the file's path (a relationship
    /// kind): the path resolved as the build resolves it. `None` for a value that names no file:
    /// an address, a place in the part, a build unit, a part the build makes.
    ///
    /// Any text reads as a path; whether the document holds a file there is the caller's
    /// question.
    #[must_use]
    pub fn named_file<'v>(&self, value: &'v str, module: &str) -> Option<(&'v str, String)> {
        let path = self
            .stated_rel_kinds
            .iter()
            .map(|stated| stated.prefix)
            .chain([rels::INK_XML_PREFIX])
            .find_map(|prefix| value.strip_prefix(prefix))
            .or_else(|| rels::stated_media_kind(value).map(|(_, path)| path))
            .unwrap_or(value);
        match rels::target(path, Some(module), self.units.map(|units| units.prefix)) {
            Ok(RelTarget::Asset(file)) => Some((&value[..value.len() - path.len()], file)),
            _ => None,
        }
    }
}

/// What a product registers with the component mechanism.
pub struct ProductComponents {
    /// The package a document imports components from.
    pub package: &'static str,
    /// The package of the product's library contracts and designs, if it has one.
    pub library: Option<&'static str>,
    /// Specifiers a document may import besides these, each with the package it stands for.
    pub aliases: &'static [(&'static str, &'static str)],
    /// The product's schema rows with the shared DrawingML rows.
    pub bindings: fn() -> Vec<TypeBinding>,
    /// The enumerations the values of those rows are taken from.
    pub tokens: fn() -> Vec<TokenBinding>,
    /// The element types the product adds at the shared extension points.
    pub extensions: &'static ExtensionSet,
    /// The facet tables a value the registry writes is checked against.
    pub facets: &'static FacetTables,
    /// Children gathered into one element of their own: `(type, child component, wrapping
    /// type)`.
    pub child_wraps: &'static [(&'static str, &'static str, &'static str)],
    /// What a wrapping element gathering a child states of its own: `(wrapping type, child
    /// component, prop, value)`.
    pub wrap_props: &'static [(&'static str, &'static str, &'static str, &'static str)],
    /// Where text written as a child goes, for types with no text of their own.
    pub text_slots: &'static [(&'static str, TextSlotSpec)],
    /// Names the document builder and the library components take, which no model type is
    /// named after.
    pub reserved_names: &'static [&'static str],
    /// Components the design names, and the type each one is.
    pub type_aliases: &'static [(&'static str, &'static str)],
    /// The names of the generated element types.
    pub element_types: ElementTypeNames,
    /// The diagnostic codes the product adds to the shared ones ([`crate::CORE_CODES`]).
    pub codes: &'static [CodeSpec],
    /// Where an element's non-visual name, description and hidden flag are written.
    pub non_visual: NonVisualPaths,
    /// What the product writes and reads beyond its schema bindings.
    pub writing: ProductWriting,
    /// The relationship each referring attribute of the product's own elements makes, by
    /// `(type, attribute)`, besides the shared rows ([`crate::REL_ATTRIBUTES`]).
    pub rel_attributes: &'static [(&'static str, &'static str, RelKind)],
    /// The attributes of the product's own elements that name a shape of the same part, besides
    /// the shared rows ([`crate::SHAPE_REFERENCES`]).
    pub shape_references: &'static [(&'static str, &'static str)],
    /// The attributes the package writer sets, each naming the part a list entry stands for: a
    /// document writes the list's members as structure, never these.
    pub package_writer_sets: &'static [(&'static str, &'static str)],
    /// The relationship kinds a reference may state before its target where the product relates
    /// a file by another kind than the attribute's ([`StatedRelKind`]).
    pub stated_rel_kinds: &'static [StatedRelKind],
    /// The product's build unit; `None` for a product whose documents are not built in units.
    pub units: Option<Units>,
    /// An element path of the product's documents, the example a schema gives of one
    /// ([`crate::node::element_path_described`]).
    pub element_path_example: &'static str,
}

/// Where the product's elements keep their non-visual properties (the name, the description
/// that is the alt text, the hidden flag): the children of the element types that hold them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NonVisualPaths {
    pub containers: &'static [&'static str],
}

/// The names the declarations give the values the JSX runtime builds and the children a
/// component takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementTypeNames {
    /// What the JSX runtime builds.
    pub element: &'static str,
    /// Elements a component takes as children, no bare text.
    pub elements: &'static str,
    /// What a component that takes both text and elements takes as children.
    pub node: &'static str,
    /// Text a component takes as children.
    pub text: &'static str,
}

impl ElementTypeNames {
    /// The four names, in the order the declarations' shared types list them.
    pub fn all(&self) -> [&'static str; 4] {
        [self.element, self.node, self.text, self.elements]
    }
}

/// What is wrong with a product's registration ([`ProductComponents::check`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationError {
    /// A code the product registers is one of the shared codes.
    SharedCode(&'static str),
    /// The product registers one code twice.
    DuplicateCode(&'static str),
    /// An import alias names the product's own package or library.
    AliasIsPackage(&'static str),
    /// An import alias stands for neither the product's package nor its library.
    AliasTarget {
        alias: &'static str,
        target: &'static str,
    },
    /// A convenience prop is registered for a complex type the product's bindings lack.
    ConvenienceType(&'static str),
    /// One convenience prop of one complex type is registered twice.
    DuplicateConvenience {
        ct: &'static str,
        prop: &'static str,
    },
    /// A type whose line may ask for a sketched outline is not one of the product's bindings.
    SketchedType(&'static str),
    /// A referring attribute or a shape reference is a row of the shared table, or is
    /// registered twice.
    DuplicateReference {
        ct: &'static str,
        attribute: &'static str,
    },
    /// A referring attribute or a shape reference is registered for a complex type the
    /// product's bindings lack.
    ReferenceType(&'static str),
    /// An attribute written as the product's part is no referring attribute of the reference
    /// tables.
    PartAttribute {
        ct: &'static str,
        attribute: &'static str,
    },
    /// The root of the product's build unit is not one of its bindings.
    UnitRoot(&'static str),
}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistrationError::SharedCode(code) => {
                write!(f, "{code:?} is a shared code a product cannot register")
            }
            RegistrationError::DuplicateCode(code) => write!(f, "{code:?} is registered twice"),
            RegistrationError::AliasIsPackage(alias) => {
                write!(f, "the alias {alias:?} names the product's own package")
            }
            RegistrationError::AliasTarget { alias, target } => write!(
                f,
                "the alias {alias:?} stands for {target:?}, which is not the product's package"
            ),
            RegistrationError::ConvenienceType(ct) => {
                write!(
                    f,
                    "a convenience prop is registered for {ct}, which is not bound"
                )
            }
            RegistrationError::DuplicateConvenience { ct, prop } => {
                write!(
                    f,
                    "the convenience prop {prop:?} of {ct} is registered twice"
                )
            }
            RegistrationError::SketchedType(ct) => {
                write!(f, "the sketched type {ct} is not bound")
            }
            RegistrationError::DuplicateReference { ct, attribute } => {
                write!(f, "{ct}@{attribute} is a row of two reference tables")
            }
            RegistrationError::ReferenceType(ct) => {
                write!(f, "a reference is registered for {ct}, which is not bound")
            }
            RegistrationError::PartAttribute { ct, attribute } => {
                write!(
                    f,
                    "{ct}@{attribute} is written as a part but is no referring attribute"
                )
            }
            RegistrationError::UnitRoot(ct) => {
                write!(f, "the build unit's root {ct} is not bound")
            }
        }
    }
}

impl Error for RegistrationError {}

impl ProductComponents {
    /// `specifier` as the product's own package or library spells it: an alias, or a module
    /// under an alias, named by the package it stands for; any other specifier as written.
    pub fn resolve_specifier<'s>(&self, specifier: &'s str) -> Cow<'s, str> {
        for &(alias, target) in self.aliases {
            if specifier == alias {
                return Cow::Owned(target.to_owned());
            }
            if let Some(rest) = specifier
                .strip_prefix(alias)
                .filter(|rest| rest.starts_with('/'))
            {
                return Cow::Owned(format!("{target}{rest}"));
            }
        }
        Cow::Borrowed(specifier)
    }

    /// Whether the registration is sound: its codes are none of the shared codes and none
    /// twice, every import alias stands for its
    /// package or its library and is neither of them, each of its referring attributes, shape
    /// references and package-writer rows is a bound type's and a row of no other table, each
    /// attribute it writes as a part is a referring attribute, and its build unit's root is
    /// bound. A product calls it in a test.
    pub fn check(&self) -> Result<(), RegistrationError> {
        let mut codes = BTreeSet::new();
        for spec in self.codes {
            let text = spec.code.as_str();
            if CORE_CODES.iter().any(|c| c.code.as_str() == text) {
                return Err(RegistrationError::SharedCode(text));
            }
            if !codes.insert(text) {
                return Err(RegistrationError::DuplicateCode(text));
            }
        }
        let packages = [Some(self.package), self.library];
        for &(alias, target) in self.aliases {
            if packages.contains(&Some(alias)) {
                return Err(RegistrationError::AliasIsPackage(alias));
            }
            if !packages.contains(&Some(target)) {
                return Err(RegistrationError::AliasTarget { alias, target });
            }
        }
        let bound: BTreeSet<&str> = (self.bindings)().iter().map(|t| t.ct).collect();
        let mut conveniences = BTreeSet::new();
        for &(ct, prop, ..) in self.writing.conveniences {
            if !bound.contains(ct) {
                return Err(RegistrationError::ConvenienceType(ct));
            }
            if !conveniences.insert((ct, prop)) {
                return Err(RegistrationError::DuplicateConvenience { ct, prop });
            }
        }
        if let Some(ct) = self
            .writing
            .sketched_types
            .iter()
            .find(|ct| !bound.contains(*ct))
        {
            return Err(RegistrationError::SketchedType(ct));
        }
        let rel_rows = |table: &'static [(&'static str, &'static str, RelKind)]| {
            table
                .iter()
                .map(|&(ct, attribute, _)| (ct, attribute))
                .collect()
        };
        let tables: [(Rows, Rows); 3] = [
            (rel_rows(REL_ATTRIBUTES), rel_rows(self.rel_attributes)),
            (SHAPE_REFERENCES.to_vec(), self.shape_references.to_vec()),
            (Vec::new(), self.package_writer_sets.to_vec()),
        ];
        for (shared, own) in tables {
            let mut rows: BTreeSet<(&str, &str)> = shared.into_iter().collect();
            for (ct, attribute) in own {
                if !bound.contains(ct) {
                    return Err(RegistrationError::ReferenceType(ct));
                }
                if !rows.insert((ct, attribute)) {
                    return Err(RegistrationError::DuplicateReference { ct, attribute });
                }
            }
        }
        let referring = |ct: &str, attribute: &str| {
            REL_ATTRIBUTES
                .iter()
                .chain(self.rel_attributes)
                .any(|&(c, a, _)| c == ct && a == attribute)
        };
        if let Some(&(ct, attribute)) = self
            .writing
            .part_attributes
            .iter()
            .find(|(ct, attribute)| !referring(ct, attribute))
        {
            return Err(RegistrationError::PartAttribute { ct, attribute });
        }
        if let Some(units) = self.units
            && !bound.contains(units.root)
        {
            return Err(RegistrationError::UnitRoot(units.root));
        }
        Ok(())
    }
}
