//! Schema-bound types of the `sle` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, pic, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "sle:CT_Slicer")]
pub struct Slicer {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(child = "sle:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![Slicer::binding()]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {
    vec![]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {
    vec![]
}
