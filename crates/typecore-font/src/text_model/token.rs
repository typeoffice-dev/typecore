//! The error a token conversion returns, and the macro that gives an OOXML
//! token enum its `as_str`, `FromStr` and `ALL`.

use core::fmt;

/// An OOXML token that names no variant of the enum it was read for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownToken {
    /// The OOXML simple type the token was read as, such as
    /// `ST_PresetCameraType`.
    pub kind: &'static str,
    /// The token as it appeared in the source.
    pub token: String,
}

impl fmt::Display for UnknownToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown {} token: {}", self.kind, self.token)
    }
}

impl std::error::Error for UnknownToken {}

/// Declares a `Copy` enum whose variants are the tokens of one OOXML simple
/// type: one variant per `Variant => "token"` pair, in schema order.
/// `as_str` returns the token, `FromStr` reads it, `ALL` lists every
/// variant in declaration order, and serde writes the token itself.
macro_rules! token_enum {
    (
        $(#[$meta:meta])*
        $name:ident($kind:literal) {
            $( $(#[$vmeta:meta])* $variant:ident => $token:literal ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]

        pub enum $name {
            $(
                #[doc = concat!("`", $token, "`.")]
                $(#[$vmeta])*
                $variant,
            )+
        }

        impl $name {
            /// Every variant, in schema order.
            pub const ALL: &[$name] = &[ $( Self::$variant, )+ ];

            /// The OOXML token of this variant.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self { $( Self::$variant => $token, )+ }
            }
        }

        impl core::str::FromStr for $name {
            type Err = $crate::text_model::token::UnknownToken;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( $token => Ok(Self::$variant), )+
                    _ => Err($crate::text_model::token::UnknownToken {
                        kind: $kind,
                        token: s.to_owned(),
                    }),
                }
            }
        }
    };
}

pub(crate) use token_enum;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_token_names_its_kind_and_the_token() {
        let err = UnknownToken {
            kind: "ST_Example",
            token: "bogus".to_owned(),
        };
        assert_eq!(err.to_string(), "unknown ST_Example token: bogus");
    }
}
