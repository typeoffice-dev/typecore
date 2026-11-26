//! Schema-bound types of the `cdr14` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m, oac,
    pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr14:CT_ContentPart")]
pub struct ContentPart {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(attr = "bwMode")]
    pub bw_mode: Option<a::BlackWhiteMode>,
    #[ooxml(child = "cdr14:nvContentPartPr")]
    pub nv_content_part_pr: Option<Box<ContentPartNonVisual>>,
    #[ooxml(child = "cdr14:nvPr")]
    pub nv_pr: Option<Box<ApplicationNonVisualDrawingProps>>,
    #[ooxml(child = "cdr14:xfrm")]
    pub xfrm: Option<Box<a::Transform2D>>,
    #[ooxml(child = "cdr14:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr14:CT_ContentPartNonVisual")]
pub struct ContentPartNonVisual {
    #[ooxml(child = "cdr14:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "cdr14:cNvContentPartPr")]
    pub c_nv_content_part_pr: Option<Box<a14::NonVisualInkContentPartProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr14:CT_ApplicationNonVisualDrawingProps")]
pub struct ApplicationNonVisualDrawingProps {
    #[ooxml(attr = "macro")]
    pub macro_: Option<String>,
    #[ooxml(attr = "fPublished")]
    pub f_published: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        ContentPart::binding(),
        ContentPartNonVisual::binding(),
        ApplicationNonVisualDrawingProps::binding(),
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
