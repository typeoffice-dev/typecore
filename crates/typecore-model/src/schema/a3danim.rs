//! Schema-bound types of the `a3danim` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask, asl, asvg,
    c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m, oac,
    pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a3danim:CT_EmbeddedAnimation")]
pub struct EmbeddedAnimation {
    #[ooxml(attr = "animId", required)]
    pub anim_id: Option<i64>,
    #[ooxml(child = "a3danim:animPr", required)]
    pub anim_pr: Option<Box<aanim::AnimationProperties>>,
    #[ooxml(child = "a3danim:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a3danim:CT_PosterFrame")]
pub struct PosterFrame {
    #[ooxml(attr = "animId", required)]
    pub anim_id: Option<i64>,
    #[ooxml(attr = "frame")]
    pub frame: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![EmbeddedAnimation::binding(), PosterFrame::binding()]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<slideglance_ooxml::TokenBinding> {
    vec![]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<slideglance_ooxml::UnionBinding> {
    vec![]
}
