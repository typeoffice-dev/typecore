//! Schema-bound types of the `pic` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, sle, thm15, tsle,
};
use typecore_ooxml::Unknown;
#[allow(unused_imports)]
use typecore_ooxml::value as units;
use typecore_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pic:CT_Picture")]
pub struct Picture {
    #[ooxml(child = "pic:nvPicPr", required)]
    pub nv_pic_pr: Option<Box<PictureNonVisual>>,
    #[ooxml(child = "pic:blipFill", required)]
    pub blip_fill: Option<Box<a::BlipFillProperties>>,
    #[ooxml(child = "pic:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "pic14:style")]
    pub style: Option<Box<a::ShapeStyle>>,
    #[ooxml(child = "pic14:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "pic:CT_PictureNonVisual")]
pub struct PictureNonVisual {
    #[ooxml(child = "pic:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "pic:cNvPicPr", required)]
    pub c_nv_pic_pr: Option<Box<a::NonVisualPictureProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {
    use typecore_ooxml::Bound;
    vec![Picture::binding(), PictureNonVisual::binding()]
}

/// Every token enum's binding table in this namespace.
pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {
    vec![]
}

/// Every union and list value type's binding table in this namespace.
pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {
    vec![]
}
