//! Schema-bound types of the `thm15` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, pic, sle, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "thm15:CT_ThemeFamily")]
pub struct ThemeFamily {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(attr = "id", required)]
    pub id: Option<String>,
    #[ooxml(attr = "vid", required)]
    pub vid: Option<String>,
    #[ooxml(child = "thm15:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "thm15:CT_ThemeVariant")]
pub struct ThemeVariant {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(attr = "vid", required)]
    pub vid: Option<String>,
    #[ooxml(attr = "cx", required)]
    pub cx: Option<i64>,
    #[ooxml(attr = "cy", required)]
    pub cy: Option<i64>,
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(child = "thm15:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "thm15:CT_ThemeVariantList")]
pub struct ThemeVariantList {
    #[ooxml(child = "thm15:themeVariant", required)]
    pub theme_variant: Vec<ThemeVariant>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        ThemeFamily::binding(),
        ThemeVariant::binding(),
        ThemeVariantList::binding(),
    ]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
