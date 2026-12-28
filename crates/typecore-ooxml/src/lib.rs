//! The runtime schema-bound OOXML types read and write themselves with.
//!
//! A type declares the XSD row each field holds (`#[ooxml(...)]`), and
//! `typecore-ooxml-derive` turns those declarations into a [`TypeBinding`] table and the
//! place of each field ([`Fields`]), from which every [`Element`] is read and written by the
//! same code. Content no field declares is kept
//! as an [`Opaque`] fragment at its position, a child order that differs from the
//! schema's is kept in [`Unknown::order`], and a required value the input lacks is
//! read as absent and reported by [`Element::missing_required`], so reading and
//! writing loses nothing.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use quick_xml::events::{BytesStart, Event};

mod alternate;
mod bindings;
mod extension;
mod fields;
mod fragments;
mod reader;
mod scopes;
mod writer;

pub use alternate::*;
pub use bindings::*;
pub use extension::*;
pub use fields::{Choices, Elements, Fields, Held, Slot, SlotMut, Values};
pub use fragments::*;
pub use reader::*;
pub use scopes::{MAX_DECLARATIONS, MAX_DEPTH, MAX_NESTED};
pub use writer::*;

mod declarations;
mod namespaces;
pub mod value;

pub use namespaces::NAMESPACES;
pub use value::{Angle, Emu, FontSize, Measure, Percent, Value};

/// The markup compatibility namespace (ECMA-376 Part 3).
pub const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
/// The namespace of namespace declarations, which an [`Attr`] kept for a declaration takes.
pub const XMLNS: &str = "http://www.w3.org/2000/xmlns/";
/// The markup compatibility attributes whose values list prefixes.
pub const MC_PREFIX_LISTS: &[&str] = &[
    "Ignorable",
    "ProcessContent",
    "MustUnderstand",
    "PreserveElements",
    "PreserveAttributes",
];

/// The namespace URI of a prefix in [`NAMESPACES`].
pub fn uri_of(prefix: &str) -> Option<&'static str> {
    NAMESPACES
        .binary_search_by(|(p, _)| (*p).cmp(prefix))
        .ok()
        .map(|i| NAMESPACES[i].1)
}

/// What keeps a fragment from being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadFailure {
    /// It is no markup, or not what it is read as.
    Malformed,
    /// Its elements stand deeper inside one another than is read ([`MAX_DEPTH`],
    /// [`MAX_NESTED`]).
    TooDeep,
    /// It declares more namespaces than are read, or repeats them more often.
    TooLarge,
}

/// A failure to read a fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    pub failure: ReadFailure,
    pub message: String,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ReadError {}

/// Declares an enum whose variants are the tokens of one simple type, with an
/// `Unknown` variant that keeps a token the schema does not list.
#[macro_export]
macro_rules! token_enum {
    ($name:ident, $st:literal, { $($variant:ident => $token:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub enum $name { $($variant,)+ Unknown(String) }

        impl $name {
            pub const BINDING: $crate::TokenBinding = $crate::TokenBinding { rust: stringify!($name), st: $st, tokens: &[$($token),+] };

            /// The variant of a token the simple type lists, or `None` for any other text.
            pub fn from_token(s: &str) -> Option<Self> {
                match s { $($token => Some(Self::$variant),)+ _ => None }
            }
        }

        impl $crate::Value for $name {
            fn parse(s: &str) -> Result<Self, String> {
                Ok(match s { $($token => Self::$variant,)+ other => Self::Unknown(other.to_string()) })
            }
            fn format(&self) -> String {
                match self { $(Self::$variant => $token.to_string(),)+ Self::Unknown(s) => s.clone() }
            }
        }
    };
}

/// Declares the value of a union simple type: one variant per member type, in the
/// schema's member order, and `Unknown` for text no member accepts. Reading takes the
/// first member that accepts the text (XML Schema Part 2, 2.5.1.3): a `token` member
/// accepts only the tokens it lists, a `value` member whatever its `Value` parses.
/// Writing gives the member's own form, so a token reads back as itself.
#[macro_export]
macro_rules! union_value {
    ($name:ident, $st:literal, { $($kind:ident $variant:ident($ty:ty)),+ $(,)? }) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $name { $($variant($ty),)+ Unknown(String) }

        impl $name {
            pub const BINDING: $crate::UnionBinding = $crate::UnionBinding {
                rust: stringify!($name),
                st: $st,
                members: &[$($crate::union_value!(@member $kind $ty)),+],
                list: false,
            };
        }

        impl $crate::Value for $name {
            fn parse(s: &str) -> Result<Self, String> {
                $(if let Some(v) = $crate::union_value!(@try $kind $ty, s) {
                    return Ok(Self::$variant(v));
                })+
                Ok(Self::Unknown(s.to_string()))
            }
            fn format(&self) -> String {
                match self { $(Self::$variant(v) => $crate::Value::format(v),)+ Self::Unknown(s) => s.clone() }
            }
        }
    };
    (@member token $ty:ty) => { $crate::UnionMember::Token(<$ty>::BINDING) };
    (@member value $ty:ty) => { $crate::UnionMember::Value(stringify!($ty)) };
    (@try token $ty:ty, $s:expr) => { <$ty>::from_token($s) };
    (@try value $ty:ty, $s:expr) => { <$ty as $crate::Value>::parse($s).ok() };
}

/// Declares the value of a list simple type whose items are a token enum's tokens: the
/// items in order, separated by single spaces when written.
#[macro_export]
macro_rules! token_list {
    ($name:ident, $st:literal, $item:ty) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
        pub struct $name(pub Vec<$item>);

        impl $name {
            pub const BINDING: $crate::UnionBinding = $crate::UnionBinding {
                rust: stringify!($name),
                st: $st,
                members: &[$crate::UnionMember::Token(<$item>::BINDING)],
                list: true,
            };
        }

        impl $crate::Value for $name {
            fn parse(s: &str) -> Result<Self, String> {
                s.split_whitespace()
                    .map(<$item as $crate::Value>::parse)
                    .collect::<Result<Vec<_>, _>>()
                    .map($name)
            }
            fn format(&self) -> String {
                self.0
                    .iter()
                    .map($crate::Value::format)
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
    };
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod union_tests;

#[cfg(test)]
mod bom_tests;
