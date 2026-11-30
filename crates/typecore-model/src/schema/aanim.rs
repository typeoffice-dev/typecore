//! Schema-bound types of the `aanim` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask, asl, asvg,
    c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m, oac,
    pic, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "aanim:CT_AnimationProperties")]
pub struct AnimationProperties {
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(attr = "length", required)]
    pub length: Option<String>,
    #[ooxml(attr = "count")]
    pub count: Option<AnimationPropertiesCount>,
    #[ooxml(attr = "auto")]
    pub auto: Option<bool>,
    #[ooxml(attr = "offset")]
    pub offset: Option<String>,
    #[ooxml(attr = "st")]
    pub st: Option<String>,
    #[ooxml(attr = "end")]
    pub end: Option<String>,
    #[ooxml(child = "aanim:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

typecore_ooxml::token_enum!(Indefinite, "aanim:ST_Indefinite", { Indefinite => "indefinite" });

typecore_ooxml::union_value!(AnimationPropertiesCount, "aanim:CT_AnimationProperties@count", { value Integer(i64), token Indefinite(Indefinite) });

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![AnimationProperties::binding()]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {
    vec![Indefinite::BINDING]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {
    vec![AnimationPropertiesCount::BINDING]
}
