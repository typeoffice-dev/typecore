//! The binding tables a derived type declares.

use crate::ExtensionSet;

/// What a declared field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Attribute,
    Child,
    Choice,
    /// The element's own text content.
    Text,
}

/// One field's binding: the Rust field, the row it holds, whether the schema
/// requires it, for a choice the binding of the choice enum, for a child element
/// the binding of its type, and for a value the Rust type that holds it.
#[derive(Debug, Clone, Copy)]
pub struct FieldBinding {
    pub field: &'static str,
    pub kind: FieldKind,
    pub xml: &'static str,
    pub required: bool,
    pub choice: Option<fn() -> ChoiceBinding>,
    pub element: Option<fn() -> TypeBinding>,
    /// The value's Rust type (`bool`, `units::Emu`, a token enum's name); empty for an
    /// element or a choice.
    pub value: &'static str,
    /// Whether the field holds any number of elements (a `Vec`) rather than one.
    pub many: bool,
    /// For a simple element, the unqualified attribute that holds its value where producers
    /// write one (`val` for PowerPoint's `<cx:binCount val="5"/>`); `None` for one that holds
    /// its value as text, and for everything that is not a simple element.
    pub value_attr: Option<&'static str>,
}

/// A struct's binding to a complex type.
#[derive(Debug, Clone, Copy)]
pub struct TypeBinding {
    pub rust: &'static str,
    pub ct: &'static str,
    pub fields: &'static [FieldBinding],
}

impl TypeBinding {
    /// Whether the type declares a child element named `uri`/`local`, as a field or as a
    /// variant of one of its choices.
    pub fn declares_child(&self, uri: &str, local: &str) -> bool {
        self.declares(|xml| match xml.split_once(':') {
            Some((p, l)) => crate::uri_of(p) == Some(uri) && l == local,
            None => uri.is_empty() && xml == local,
        })
    }

    /// Whether the type declares a child element by the qualified name its binding gives
    /// (`c16:numCache`), as a field or as a variant of one of its choices.
    pub fn declares_qname(&self, qname: &str) -> bool {
        self.declares(|xml| xml == qname)
    }

    fn declares(&self, named: impl Fn(&str) -> bool) -> bool {
        self.fields.iter().any(|f| match f.kind {
            FieldKind::Child => named(f.xml),
            FieldKind::Choice => f
                .choice
                .is_some_and(|c| c().variants.iter().any(|v| named(v.xml))),
            _ => false,
        })
    }

    /// Whether the type declares every child element in `children` (`(uri, local)`).
    pub fn declares_children(&self, children: &[(String, String)]) -> bool {
        children.iter().all(|(u, l)| self.declares_child(u, l))
    }
}

/// A choice enum's variants and the element each reads.
#[derive(Debug, Clone, Copy)]
pub struct ChoiceBinding {
    pub rust: &'static str,
    pub variants: &'static [ChoiceVariant],
}

/// One variant of a choice enum: the element it reads and what that element holds,
/// a type's binding or, for a simple element, the value's Rust type.
#[derive(Debug, Clone, Copy)]
pub struct ChoiceVariant {
    pub variant: &'static str,
    pub xml: &'static str,
    pub holds: VariantElement,
    pub value: &'static str,
    /// As [`FieldBinding::value_attr`].
    pub value_attr: Option<&'static str>,
}

/// What a choice variant's element holds.
#[derive(Debug, Clone, Copy)]
pub enum VariantElement {
    /// A simple element: a value of the Rust type [`ChoiceVariant::value`] names.
    Value,
    /// An element of a type the schema binds.
    Element(fn() -> TypeBinding),
    /// An element of a product's type, at the shared position `point` where any
    /// namespace's element may stand: the product's [`ExtensionSet`] binds it.
    Extension { point: &'static str },
}

impl ChoiceVariant {
    /// The binding of the type the variant's element holds, a product's type found in
    /// `extensions`; `None` for a simple element and for a product's element no set binds.
    #[must_use]
    pub fn element(&self, extensions: Option<&ExtensionSet>) -> Option<fn() -> TypeBinding> {
        match self.holds {
            VariantElement::Value => None,
            VariantElement::Element(binding) => Some(binding),
            VariantElement::Extension { point } => extensions
                .and_then(|set| set.codec(point, self.xml))
                .map(|codec| codec.binding),
        }
    }

    /// Whether the variant holds a simple element's value.
    #[must_use]
    pub fn is_value(&self) -> bool {
        matches!(self.holds, VariantElement::Value)
    }
}

/// A token enum's binding to a simple type.
#[derive(Debug, Clone, Copy)]
pub struct TokenBinding {
    pub rust: &'static str,
    pub st: &'static str,
    pub tokens: &'static [&'static str],
}

/// The binding of a union or list simple type's value: its member types in schema order
/// (or its item type), so a token it holds is the row of the member that lists it.
#[derive(Debug, Clone, Copy)]
pub struct UnionBinding {
    pub rust: &'static str,
    pub st: &'static str,
    pub members: &'static [UnionMember],
    /// Whether the value is a whitespace-separated list of its item type.
    pub list: bool,
}

/// One member type of a union.
#[derive(Debug, Clone, Copy)]
pub enum UnionMember {
    /// A token enum.
    Token(TokenBinding),
    /// Any other value, by the Rust type that holds it (`i64`, `String`, ...).
    Value(&'static str),
}

/// A choice enum the derive gave a binding table.
pub trait BoundChoice {
    fn binding() -> ChoiceBinding;
}

/// A type the derive gave a binding table.
pub trait Bound {
    fn binding() -> TypeBinding;
}

impl<T: Bound> Bound for Box<T> {
    fn binding() -> TypeBinding {
        T::binding()
    }
}
