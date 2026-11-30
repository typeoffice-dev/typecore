//! Positions of a shared schema where an element of any namespace may stand, and the
//! values a product's own schema fills them with.
//!
//! DrawingML's graphic data (`a:graphicData`) and extensions (`a:ext`, `c:ext`, `cx:ext`)
//! take elements of every namespace an application writes there. The shared schema keeps
//! each such element as a variant of its choice, named and placed as it always was, but
//! holding a [`ProductElement`]: a value of a type the shared schema does not name. The
//! product that owns the type gives its codec in an [`ExtensionSet`], which a reader
//! carries ([`Reader::with_extensions`]) and a binding walk is handed. A reader without
//! the product's codec keeps the element as an [`Opaque`] fragment, so it is written back
//! byte for byte.

use std::any::Any;
use std::fmt;

use crate::{Element, Opaque, ReadError, Reader, Start, TypeBinding, Unknown, Writer};

/// A value of a product's schema type held at a shared position.
pub trait ExtensionElement: Any + fmt::Debug + Send + Sync {
    fn write_element(&self, w: &mut Writer, name: &str);
    fn missing_required_in(&self, out: &mut Vec<String>);
    fn walk_unknown(&self, f: &mut dyn FnMut(&'static str, &Unknown));
    fn clone_box(&self) -> Box<dyn ExtensionElement>;
    fn eq_dyn(&self, other: &dyn ExtensionElement) -> bool;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T> ExtensionElement for T
where
    T: Element + Clone + PartialEq + Eq + fmt::Debug + Send + Sync + 'static,
{
    fn write_element(&self, w: &mut Writer, name: &str) {
        Element::write(self, w, name);
    }

    fn missing_required_in(&self, out: &mut Vec<String>) {
        Element::missing_required(self, out);
    }

    fn walk_unknown(&self, f: &mut dyn FnMut(&'static str, &Unknown)) {
        Element::walk(self, f);
    }

    fn clone_box(&self) -> Box<dyn ExtensionElement> {
        Box::new(self.clone())
    }

    fn eq_dyn(&self, other: &dyn ExtensionElement) -> bool {
        other.as_any().downcast_ref::<T>() == Some(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// An element a product's schema types, at a position of a shared choice: the typed value
/// its codec read, or the element as read when the reader had no codec for it.
pub enum ProductElement {
    Typed(Box<dyn ExtensionElement>),
    Opaque(Opaque),
}

impl ProductElement {
    /// The element `value`.
    pub fn new<T: ExtensionElement>(value: T) -> Self {
        Self::Typed(Box::new(value))
    }

    /// The value, when it was read as a `T`.
    #[must_use]
    pub fn get<T: 'static>(&self) -> Option<&T> {
        match self {
            Self::Typed(v) => v.as_any().downcast_ref::<T>(),
            Self::Opaque(_) => None,
        }
    }

    /// The value, when it was read as a `T`.
    pub fn get_mut<T: 'static>(&mut self) -> Option<&mut T> {
        match self {
            Self::Typed(v) => v.as_any_mut().downcast_mut::<T>(),
            Self::Opaque(_) => None,
        }
    }

    /// Writes the element as `name`.
    pub fn write(&self, w: &mut Writer, name: &str) {
        match self {
            Self::Typed(v) => v.write_element(w, name),
            Self::Opaque(o) => w.opaque(o),
        }
    }

    pub fn missing_required(&self, out: &mut Vec<String>) {
        if let Self::Typed(v) = self {
            v.missing_required_in(out);
        }
    }

    pub fn walk(&self, f: &mut dyn FnMut(&'static str, &Unknown)) {
        if let Self::Typed(v) = self {
            v.walk_unknown(f);
        }
    }
}

impl Clone for ProductElement {
    fn clone(&self) -> Self {
        match self {
            Self::Typed(v) => Self::Typed(v.clone_box()),
            Self::Opaque(o) => Self::Opaque(o.clone()),
        }
    }
}

impl PartialEq for ProductElement {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Typed(a), Self::Typed(b)) => a.eq_dyn(b.as_ref()),
            (Self::Opaque(a), Self::Opaque(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for ProductElement {}

/// Prints the value as its own type prints: a typed element exactly as a `Box` of it.
impl fmt::Debug for ProductElement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Typed(v) => fmt::Debug::fmt(v.as_ref(), f),
            Self::Opaque(o) => fmt::Debug::fmt(o, f),
        }
    }
}

/// How a product reads one element of its schema at a shared position.
#[derive(Debug, Clone, Copy)]
pub struct ExtensionCodec {
    /// The element's qualified name, `p:oleObj`.
    pub xml: &'static str,
    /// The shared position (`a:graphicData`) the codec reads the element at, where the
    /// product's schema gives the name another type there; `None` for every position.
    pub point: Option<&'static str>,
    pub read: fn(&mut Reader<'_>, &Start) -> Result<ProductElement, ReadError>,
    pub binding: fn() -> TypeBinding,
}

/// The codecs a product gives for the elements of its schema that stand at shared
/// positions, sorted by qualified name.
#[derive(Debug, Clone, Copy)]
pub struct ExtensionSet {
    pub codecs: &'static [ExtensionCodec],
}

impl ExtensionSet {
    /// The codec of the element named `xml` at the shared position `point`: the one given
    /// for that position, else the one given for every position.
    #[must_use]
    pub fn codec(&self, point: &str, xml: &str) -> Option<&'static ExtensionCodec> {
        let start = self.codecs.partition_point(|c| c.xml < xml);
        let named = self.codecs[start..].iter().take_while(|c| c.xml == xml);
        let mut any = None;
        for codec in named {
            match codec.point {
                Some(p) if p == point => return Some(codec),
                Some(_) => {}
                None => any = Some(codec),
            }
        }
        any
    }
}

/// The codec of a product type `T` read at a shared position.
pub fn read_typed<T>(r: &mut Reader<'_>, s: &Start) -> Result<ProductElement, ReadError>
where
    T: Element + Clone + PartialEq + Eq + fmt::Debug + Send + Sync + 'static,
{
    T::read(r, s).map(ProductElement::new)
}

/// Reads the element `s` names (`xml`) at the shared position `point`: through the codec
/// the reader carries for it, else kept as read.
pub fn read_extension(
    r: &mut Reader<'_>,
    s: &Start,
    point: &str,
    xml: &str,
) -> Result<ProductElement, ReadError> {
    match r.extensions().and_then(|set| set.codec(point, xml)) {
        Some(codec) => (codec.read)(r, s),
        None => r.capture(s).map(ProductElement::Opaque),
    }
}
