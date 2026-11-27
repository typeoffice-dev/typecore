//! What the core asks a product beyond its registration ([`ProductQueries`]): the children a
//! component takes and whether it is one an author writes, which the writer's refusals list.
//! A product with component records and a library answers from them; [`SchemaOnly`] answers
//! from the schema rules alone.

use std::collections::BTreeSet;

use slideglance_ooxml::{FieldKind, TypeBinding};

use crate::Registry;

/// What a component takes as children, resolved to component names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Accepted {
    pub components: BTreeSet<String>,
    pub text: bool,
}

/// The questions the writer asks the product when it refuses a child or text: the components
/// a parent takes, to list the ones that would take the child or hold the text, and which of
/// them an author writes. The writer asks only on those refusal paths, so an element it writes
/// asks nothing.
pub trait ProductQueries {
    /// The components and text the component `name` takes as children; `None` for a name no
    /// component has.
    fn accepted(&self, name: &str) -> Option<Accepted>;
    /// Whether the component `name` is one an author writes, which a refusal offers to wrap a
    /// child in.
    fn is_authoring(&self, name: &str) -> bool;
}

/// The answers of a product with no component records and no library: a component takes what
/// the schema rule of its type takes, and none is an authoring component.
pub struct SchemaOnly<'r>(pub &'r Registry);

impl ProductQueries for SchemaOnly<'_> {
    fn accepted(&self, name: &str) -> Option<Accepted> {
        let ct = self.0.ct_of(name)?;
        Some(self.0.schema_accepted(ct))
    }

    fn is_authoring(&self, _: &str) -> bool {
        false
    }
}

impl Registry {
    /// The components that fill a field or choice variant of a complex type.
    pub fn field_components(&self, ct: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let Some(ty) = self.type_of(ct) else {
            return out;
        };
        let extensions = Some(self.product().extensions);
        for f in ty.fields {
            match f.kind {
                FieldKind::Child => {
                    if let Some(e) = f.element {
                        out.insert(self.component_name(e().ct));
                    }
                }
                FieldKind::Choice => {
                    if let Some(choice) = f.choice {
                        for v in choice().variants {
                            if let Some(e) = v.element(extensions) {
                                out.insert(self.component_name(e().ct));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// What the element writer takes in a complex type by its schema rule: the components of
    /// its fields, the ones it gathers into a field of their own (`P` in a shape), `Preserved`,
    /// and `AlternateContent` where a branch has fields to fill; text where the type has text
    /// or a text slot.
    pub fn schema_accepted(&self, ct: &str) -> Accepted {
        let mut out = Accepted::default();
        let Some(ty) = self.type_of(ct) else {
            return out;
        };
        out.components = self.field_components(ct);
        out.components.extend(
            self.product()
                .child_wraps
                .iter()
                .filter(|(c, ..)| *c == ct)
                .map(|(_, child, _)| (*child).to_string()),
        );
        out.components.insert("Preserved".into());
        if !ty.fields.is_empty() {
            out.components.insert("AlternateContent".into());
        }
        out.text = has_text(&ty) || self.product().text_slots.iter().any(|(c, _)| *c == ct);
        out
    }
}

fn has_text(ty: &TypeBinding) -> bool {
    ty.fields.iter().any(|f| f.kind == FieldKind::Text)
}
