//! The component registry's shared core: every type a product's schema bindings hold named as
//! a component, a node written as the XML of an element and read back, the diagnostics, and
//! the product's registration ([`ProductComponents`]).
//!
//! A type is named by the product's alias where it has one, else by its Rust name, else, when
//! another type or a reserved name has that, by its Rust name behind its namespace prefix
//! (`CTitle` for `c:CT_Title`), so every name is unique. A product's registry wraps this one and
//! adds its own content; the writer asks the product what its refusals list through
//! [`ProductQueries`].

use std::collections::{BTreeMap, BTreeSet};

use typecore_model::relationship::RelKind;
use typecore_ooxml::{TokenBinding, TypeBinding};

pub mod alternate;
pub mod authored;
pub mod batch;
pub mod box_edit;
pub mod boxes;
pub mod catalog;
pub mod compatibility;
mod corrected;
pub mod diagnostic;
pub mod fix_kind;
pub mod glossary;
pub mod keys;
pub mod layout;
pub mod node;
pub mod part;
pub mod product;
pub mod profile;
mod progress;
pub mod queries;
pub mod read;
pub mod rels;
mod replaced;
mod runs;
pub mod sites;
pub mod smartart;
mod smartart_drawing;
pub mod steps;
pub mod units;
pub mod variants;
pub mod workbook;
pub mod write;

pub use corrected::{
    BAKE_BUDGET, BakeError, Bakes, PREVIEW_SIZE, PendingBake, complete_bakes, provisional_picture,
    provisional_preview, put_corrected,
};
pub use diagnostic::{
    Applicability, CORE_CODES, Code, CodeSpec, Diagnostic, ElementRef, ExpectedRange, Family, Fix,
    Measured, PRESENTATION_CODES, Problem, Severity, Site, SourceEdit,
};
pub use fix_kind::{CORE_FIX_KINDS, FixKind, kind_problems};
pub use keys::{KeyFacts, KeyRules, glob_matches, wanted_key};
pub use node::{
    Child, ElementPath, FastBuild, FastHasher, Node, PathMap, PathSet, PathStep, Prop, Shared,
    Source, StepName, object,
};
pub use product::{
    ElementTypeNames, NonVisualPaths, PartWrite, ProductComponents, ProductWriting,
    RegistrationError, StatedRelKind, Units,
};
pub use profile::{IMPORT_MARKER, Profile, ProfileRules, Profiles};
pub use progress::{BuildPhase, BuildProgress};
pub use queries::{Accepted, ProductQueries, SchemaOnly};
pub use read::{PreservedFile, PreservingRead};
pub use rels::REL_ATTRIBUTES;
pub use replaced::{Replaced, Share};
pub use runs::Runs;
pub use smartart::{
    Item as SmartArtItem, colors as smartart_colors, data as smartart_data,
    layout as smartart_layout, style as smartart_style,
};
pub use smartart_drawing::{
    ColorOf as SmartartColorOf, drawing as smartart_drawing, text_body as smartart_text_body,
};
pub use units::lexical;
pub use write::{SHAPE_REFERENCES, prop_name, variant_prop_name};

use write::TextSlot;

/// Where text written as a child of a type goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSlotSpec {
    /// Into the type's own text field, named by its element.
    Field(&'static str),
    /// Into a child component the text is wrapped in.
    Wrap(&'static str),
}

/// A product's components and how they write.
pub struct Registry {
    /// The product whose components it holds.
    product: &'static ProductComponents,
    types: BTreeMap<&'static str, TypeBinding>,
    /// Each type's component name, unique across the registry.
    names: BTreeMap<&'static str, String>,
    /// The complex type each type's component writes, by component name.
    cts: BTreeMap<String, &'static str>,
    /// The elements whose type each complex type is, by complex type.
    elements: BTreeMap<&'static str, BTreeSet<&'static str>>,
    /// The enumerations attributes take their values from, by the Rust name of each.
    tokens: BTreeMap<&'static str, Vec<TokenBinding>>,
}

/// The namespace prefix of a qualified schema name (`a` of `a:CT_Shape3D`).
pub(crate) fn namespace(qualified: &str) -> &str {
    qualified.split(':').next().unwrap_or_default()
}

/// `dgm` → `Dgm`.
fn pascal(prefix: &str) -> String {
    let mut chars = prefix.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

impl Registry {
    /// The product whose components the registry holds.
    pub fn product(&self) -> &'static ProductComponents {
        self.product
    }

    /// The relationship the attribute `attr` of `ct` makes: a shared row
    /// ([`REL_ATTRIBUTES`]) or one of the product's. `None` when no relationship kind takes it.
    pub fn rel_kind(&self, ct: &str, attr: &str) -> Option<RelKind> {
        rels::kind_in(REL_ATTRIBUTES, ct, attr)
            .or_else(|| rels::kind_in(self.product.rel_attributes, ct, attr))
    }

    /// Every attribute that names a shape of the same part, by `(type, attribute)`: the shared
    /// rows ([`SHAPE_REFERENCES`]), then the product's.
    pub fn shape_references(&self) -> impl Iterator<Item = &'static (&'static str, &'static str)> {
        SHAPE_REFERENCES.iter().chain(self.product.shape_references)
    }

    /// Whether the attribute `attr` of `ct` names a shape of the same part.
    pub fn is_shape_reference(&self, ct: &str, attr: &str) -> bool {
        self.shape_references().any(|&(c, a)| c == ct && a == attr)
    }

    /// The row of the code whose text is `text`: a shared code or one the product registers.
    pub fn code(&self, text: &str) -> Option<&'static CodeSpec> {
        CORE_CODES
            .iter()
            .chain(self.product.codes)
            .find(|s| s.code.as_str() == text)
    }

    /// The registry of every type `product` binds, with its rules.
    pub fn new(product: &'static ProductComponents) -> Self {
        let types: BTreeMap<&'static str, TypeBinding> = (product.bindings)()
            .into_iter()
            .map(|t| (t.ct, t))
            .collect();
        let mut uses: BTreeMap<&str, usize> = BTreeMap::new();
        for t in types.values() {
            *uses.entry(t.rust).or_default() += 1;
        }
        let taken = |name: &str| {
            product.reserved_names.contains(&name)
                || product.type_aliases.iter().any(|(a, _)| *a == name)
        };
        let prefix = |t: &TypeBinding| pascal(namespace(t.ct));
        let mut names: BTreeMap<&'static str, String> = types
            .values()
            .map(|t| {
                let name = match product.type_aliases.iter().find(|(_, c)| *c == t.ct) {
                    Some((alias, _)) => (*alias).to_string(),
                    None if uses[t.rust] == 1 && !taken(t.rust) => t.rust.to_string(),
                    None => format!("{}{}", prefix(t), t.rust),
                };
                (t.ct, name)
            })
            .collect();
        // A prefixed name can meet a Rust name (`m:CT_R` behind `M` is `m:CT_MR`'s
        // name); the prefixed one then takes an underscore (`M_R`).
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for name in names.values() {
            *count.entry(name.clone()).or_default() += 1;
        }
        for t in types.values() {
            let name = &names[t.ct];
            let prefixed = name != t.rust && !product.type_aliases.iter().any(|(_, c)| *c == t.ct);
            if prefixed && count[name] > 1 {
                names.insert(t.ct, format!("{}_{}", prefix(t), t.rust));
            }
        }
        let mut elements: BTreeMap<&'static str, BTreeSet<&'static str>> = BTreeMap::new();
        for t in types.values() {
            for f in t.fields {
                if let Some(e) = f.element {
                    elements.entry(e().ct).or_default().insert(f.xml);
                }
                if let Some(choice) = f.choice {
                    for v in choice().variants {
                        if let Some(e) = v.element(Some(product.extensions)) {
                            elements.entry(e().ct).or_default().insert(v.xml);
                        }
                    }
                }
            }
        }
        let cts = names.iter().map(|(ct, n)| (n.clone(), *ct)).collect();
        let mut tokens: BTreeMap<&'static str, Vec<TokenBinding>> = BTreeMap::new();
        for enumeration in (product.tokens)() {
            tokens
                .entry(enumeration.rust)
                .or_default()
                .push(enumeration);
        }
        Registry {
            product,
            types,
            names,
            cts,
            elements,
            tokens,
        }
    }

    /// The enumeration the value type `value` of a field (`module::Name`, or `Name` in the
    /// namespace `module`) is: that of the namespace where several bind the name, else the first.
    /// `None` for a value type that is no enumeration.
    pub fn enumeration(&self, module: &str, value: &str) -> Option<&TokenBinding> {
        let (module, name) = value.rsplit_once("::").unwrap_or((module, value));
        let named = self.tokens.get(name)?;
        let own = named.iter().find(|t| namespace(t.st) == module);
        own.or(named.first())
    }

    /// The elements whose type is `ct`, sorted.
    pub fn elements_of(&self, ct: &str) -> Vec<&'static str> {
        self.elements
            .get(ct)
            .map(|e| e.iter().copied().collect())
            .unwrap_or_default()
    }

    /// The binding of a complex type.
    pub fn type_of(&self, ct: &str) -> Option<TypeBinding> {
        self.types.get(ct).copied()
    }

    /// Every type's binding, by complex type.
    pub fn types(&self) -> impl Iterator<Item = &TypeBinding> {
        self.types.values()
    }

    /// The component a type is written as.
    pub fn component_name(&self, ct: &str) -> String {
        self.names
            .get(ct)
            .cloned()
            .unwrap_or_else(|| ct.to_string())
    }

    /// The component name of every type, one per type, in the order of their types.
    pub fn type_component_names(&self) -> Vec<String> {
        self.names.values().cloned().collect()
    }

    /// The complex type the component `name` of a type writes.
    pub fn ct_of(&self, name: &str) -> Option<&'static str> {
        self.cts.get(name).copied()
    }

    /// Whether a child named `name` is of type `ty`.
    pub fn answers_to(&self, ty: &TypeBinding, name: &str) -> bool {
        self.names.get(ty.ct).is_some_and(|n| n == name)
    }

    /// Whether `name` is the component the type `ct` is written as ([`Self::component_name`]).
    pub fn is_component_of(&self, ct: &str, name: &str) -> bool {
        self.names.get(ct).map_or(ct, String::as_str) == name
    }

    /// The component that gathers children named `child` in a type, and the props it
    /// states of its own.
    pub fn child_wrap(&self, ct: &str, child: &str) -> Option<(String, BTreeMap<String, Prop>)> {
        let (_, _, wrap) = self
            .product
            .child_wraps
            .iter()
            .find(|(c, n, _)| *c == ct && *n == child)?;
        let props = self
            .product
            .wrap_props
            .iter()
            .filter(|(w, n, ..)| w == wrap && *n == child)
            .map(|(_, _, k, v)| ((*k).to_string(), Prop::String((*v).to_string())))
            .collect();
        Some((self.component_name(wrap), props))
    }

    /// Whether children of a `ct` element gather into the element of type `wrap`, so a
    /// field of that type is filled without a prop.
    pub fn wraps_into(&self, ct: &str, wrap: &str) -> bool {
        self.product
            .child_wraps
            .iter()
            .any(|(c, _, w)| *c == ct && *w == wrap)
    }

    /// Whether `xml` is the element text children of a `ct` go into.
    pub fn is_text_slot(&self, ct: &str, xml: &str) -> bool {
        self.product
            .text_slots
            .iter()
            .any(|(c, spec)| *c == ct && matches!(spec, TextSlotSpec::Field(x) if *x == xml))
    }

    pub fn text_slot(&self, ct: &str) -> Option<TextSlot> {
        self.product
            .text_slots
            .iter()
            .find(|(c, _)| *c == ct)
            .map(|(_, spec)| match spec {
                TextSlotSpec::Field(xml) => TextSlot::Field(xml),
                TextSlotSpec::Wrap(component) => TextSlot::Wrap(component),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prop_names_are_the_fields_in_camel_case() {
        assert_eq!(prop_name("sld_sz"), "sldSz");
        assert_eq!(prop_name("type_"), "type");
        assert_eq!(prop_name("c_nv_pr"), "cNvPr");
        assert_eq!(variant_prop_name("SolidFill"), "solidFill");
    }
}
