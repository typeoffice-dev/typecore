//! The binding tables a derived type declares.

use crate::{ExtensionSet, Start, simple_start, uri_of};

/// Whether `name`, a qualified name as a binding spells it (`a:off`, its prefix one of
/// [`NAMESPACES`](crate::NAMESPACES), or `x` for no namespace), is `local` in the namespace `uri`.
pub(crate) fn is_named(name: &str, uri: &str, local: &str) -> bool {
    // The local part tells almost every two names apart, so the namespace is looked up last.
    name.ends_with(local)
        && match name.split_once(':') {
            Some((prefix, rest)) => rest == local && uri_of(prefix) == Some(uri),
            None => name == local && uri.is_empty(),
        }
}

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

impl FieldBinding {
    /// An attribute's field.
    #[must_use]
    pub const fn attribute(
        field: &'static str,
        xml: &'static str,
        required: bool,
        value: &'static str,
    ) -> Self {
        FieldBinding {
            required,
            value,
            ..Self::of(field, FieldKind::Attribute, xml)
        }
    }

    /// The field of the element's own text.
    #[must_use]
    pub const fn text(field: &'static str) -> Self {
        FieldBinding {
            value: "String",
            ..Self::of(field, FieldKind::Text, "")
        }
    }

    /// The field of a child element with a type of its own.
    #[must_use]
    pub const fn element(
        field: &'static str,
        xml: &'static str,
        required: bool,
        many: bool,
        element: fn() -> TypeBinding,
    ) -> Self {
        FieldBinding {
            required,
            many,
            element: Some(element),
            ..Self::of(field, FieldKind::Child, xml)
        }
    }

    /// The field of a simple child element, which holds a value.
    #[must_use]
    pub const fn simple(
        field: &'static str,
        xml: &'static str,
        required: bool,
        many: bool,
        value: &'static str,
        value_attr: Option<&'static str>,
    ) -> Self {
        FieldBinding {
            required,
            many,
            value,
            value_attr,
            ..Self::of(field, FieldKind::Child, xml)
        }
    }

    /// The field of a choice between elements.
    #[must_use]
    pub const fn choice(
        field: &'static str,
        required: bool,
        many: bool,
        choice: fn() -> ChoiceBinding,
    ) -> Self {
        FieldBinding {
            required,
            many,
            choice: Some(choice),
            ..Self::of(field, FieldKind::Choice, "")
        }
    }

    const fn of(field: &'static str, kind: FieldKind, xml: &'static str) -> Self {
        FieldBinding {
            field,
            kind,
            xml,
            required: false,
            choice: None,
            element: None,
            value: "",
            many: false,
            value_attr: None,
        }
    }

    /// Whether the field holds child elements.
    pub(crate) fn is_child(&self) -> bool {
        matches!(self.kind, FieldKind::Child | FieldKind::Choice)
    }

    /// Whether the field declares the element `start` opened and reads all its tag holds: a
    /// simple element with an attribute its value does not come from is read by no field.
    pub(crate) fn reads(&self, start: &Start) -> bool {
        match self.kind {
            FieldKind::Child => {
                is_named(self.xml, &start.uri, &start.local)
                    && (self.element.is_some() || simple_start(start, self.value_attr))
            }
            FieldKind::Choice => self.choice.is_some_and(|choice| choice().reads(start)),
            FieldKind::Attribute | FieldKind::Text => false,
        }
    }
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
        self.declares(|xml| is_named(xml, uri, local))
    }

    /// Whether the type declares a child element by the qualified name its binding gives
    /// (`c16:numCache`), as a field or as a variant of one of its choices.
    pub fn declares_qname(&self, qname: &str) -> bool {
        self.declares(|xml| xml == qname)
    }

    /// The child element the type declares by the qualified name `name`, a product's element at a
    /// shared position found in `extensions`; `None` when the type declares no such child.
    #[must_use]
    pub fn child(&self, name: &str, extensions: Option<&ExtensionSet>) -> Option<ChildBinding> {
        self.fields.iter().find_map(|field| {
            let (element, value_attr) = match field.kind {
                FieldKind::Child if field.xml == name => (field.element, field.value_attr),
                FieldKind::Choice => {
                    let variants = field.choice?().variants;
                    let variant = variants.iter().find(|v| v.xml == name)?;
                    (variant.element(extensions), variant.value_attr)
                }
                _ => return None,
            };
            Some(ChildBinding {
                field,
                element,
                value_attr,
            })
        })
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

/// A child element a type declares, as a field or as a variant of one of its choices.
#[derive(Debug, Clone, Copy)]
pub struct ChildBinding {
    /// The field that takes the element.
    pub field: &'static FieldBinding,
    /// The binding of the type the element holds; `None` for a simple element, and for a product's
    /// element no set binds.
    pub element: Option<fn() -> TypeBinding>,
    /// As [`FieldBinding::value_attr`].
    pub value_attr: Option<&'static str>,
}

/// A choice enum's variants and the element each reads.
#[derive(Debug, Clone, Copy)]
pub struct ChoiceBinding {
    pub rust: &'static str,
    pub variants: &'static [ChoiceVariant],
}

impl ChoiceBinding {
    /// Whether a variant reads an element named `uri`/`local`.
    pub(crate) fn declares(&self, uri: &str, local: &str) -> bool {
        self.variants.iter().any(|v| is_named(v.xml, uri, local))
    }

    /// Whether a variant reads the element `start` opened, with all its tag holds.
    pub(crate) fn reads(&self, start: &Start) -> bool {
        self.variants.iter().any(|v| {
            is_named(v.xml, &start.uri, &start.local)
                && (!v.is_value() || simple_start(start, v.value_attr))
        })
    }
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
    /// A variant that holds an element of a type the schema binds.
    #[must_use]
    pub const fn of_element(
        variant: &'static str,
        xml: &'static str,
        element: fn() -> TypeBinding,
    ) -> Self {
        ChoiceVariant {
            variant,
            xml,
            holds: VariantElement::Element(element),
            value: "",
            value_attr: None,
        }
    }

    /// A variant that holds a simple element's value.
    #[must_use]
    pub const fn of_value(
        variant: &'static str,
        xml: &'static str,
        value: &'static str,
        value_attr: Option<&'static str>,
    ) -> Self {
        ChoiceVariant {
            variant,
            xml,
            holds: VariantElement::Value,
            value,
            value_attr,
        }
    }

    /// A variant that holds a product's element at the shared position `point`.
    #[must_use]
    pub const fn of_extension(
        variant: &'static str,
        xml: &'static str,
        point: &'static str,
    ) -> Self {
        ChoiceVariant {
            variant,
            xml,
            holds: VariantElement::Extension { point },
            value: "",
            value_attr: None,
        }
    }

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
