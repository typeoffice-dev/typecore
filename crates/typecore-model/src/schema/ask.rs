//! Schema-bound types of the `ask` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, asl,
    asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "ask:CT_LineSketchStyleProperties")]
pub struct LineSketchStyleProperties {
    #[ooxml(attr = "sd")]
    pub sd: Option<i64>,
    #[ooxml(choice)]
    pub choice: Option<LineSketchStylePropertiesChoiceChoice>,
    #[ooxml(child = "ask:type")]
    pub type_: Option<Box<LineSketchTypeProperties>>,
    #[ooxml(child = "ask:seed", simple)]
    pub seed: Option<String>,
    #[ooxml(child = "ask:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LineSketchStylePropertiesChoiceChoice {
    #[ooxml(child = "a:custGeom")]
    CustGeom(Box<a::CustomGeometry2D>),
    #[ooxml(child = "a:prstGeom")]
    PrstGeom(Box<a::PresetGeometry2D>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "ask:CT_LineSketchTypeProperties")]
pub struct LineSketchTypeProperties {
    #[ooxml(choice)]
    pub choice: Option<LineSketchTypePropertiesChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "ask:CT_Empty")]
pub struct Empty {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LineSketchTypePropertiesChoiceChoice {
    #[ooxml(child = "ask:lineSketchNone")]
    LineSketchNone(Box<Empty>),
    #[ooxml(child = "ask:lineSketchCurved")]
    LineSketchCurved(Box<Empty>),
    #[ooxml(child = "ask:lineSketchFreehand")]
    LineSketchFreehand(Box<Empty>),
    #[ooxml(child = "ask:lineSketchScribble")]
    LineSketchScribble(Box<Empty>),
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        LineSketchStyleProperties::binding(),
        LineSketchTypeProperties::binding(),
        Empty::binding(),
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
