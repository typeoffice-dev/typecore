//! Schema-bound types of the `dsp` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dsp:CT_Drawing")]
pub struct Drawing {
    #[ooxml(child = "dsp:spTree", required)]
    pub sp_tree: Option<Box<GroupShape>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dsp:CT_GroupShape")]
pub struct GroupShape {
    #[ooxml(child = "dsp:nvGrpSpPr", required)]
    pub nv_grp_sp_pr: Option<Box<GroupShapeNonVisual>>,
    #[ooxml(child = "dsp:grpSpPr", required)]
    pub grp_sp_pr: Option<Box<a::GroupShapeProperties>>,
    #[ooxml(choice)]
    pub choice: Vec<GroupShapeChoiceChoice>,
    #[ooxml(child = "dsp:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dsp:CT_GroupShapeNonVisual")]
pub struct GroupShapeNonVisual {
    #[ooxml(child = "dsp:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "dsp:cNvGrpSpPr", required)]
    pub c_nv_grp_sp_pr: Option<Box<a::NonVisualGroupDrawingShapeProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dsp:CT_Shape")]
pub struct Shape {
    #[ooxml(attr = "modelId", required)]
    pub model_id: Option<String>,
    #[ooxml(child = "dsp:nvSpPr", required)]
    pub nv_sp_pr: Option<Box<ShapeNonVisual>>,
    #[ooxml(child = "dsp:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "dsp:style")]
    pub style: Option<Box<a::ShapeStyle>>,
    #[ooxml(child = "dsp:txBody")]
    pub tx_body: Option<Box<a::TextBody>>,
    #[ooxml(child = "dsp:txXfrm")]
    pub tx_xfrm: Option<Box<a::Transform2D>>,
    #[ooxml(child = "dsp:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dsp:CT_ShapeNonVisual")]
pub struct ShapeNonVisual {
    #[ooxml(child = "dsp:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "dsp:cNvSpPr", required)]
    pub c_nv_sp_pr: Option<Box<a::NonVisualDrawingShapeProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GroupShapeChoiceChoice {
    #[ooxml(child = "dsp:sp")]
    Sp(Box<Shape>),
    #[ooxml(child = "dsp:grpSp")]
    GrpSp(Box<GroupShape>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dsp:CT_DataModelExtBlock")]
pub struct DataModelExtBlock {
    #[ooxml(attr = "relId")]
    pub rel_id: Option<String>,
    #[ooxml(attr = "minVer")]
    pub min_ver: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        Drawing::binding(),
        GroupShape::binding(),
        GroupShapeNonVisual::binding(),
        Shape::binding(),
        ShapeNonVisual::binding(),
        DataModelExtBlock::binding(),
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
