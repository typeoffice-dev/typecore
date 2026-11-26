//! Schema-bound types of the `cdr` namespace.

#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]

#[allow(unused_imports)]
use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp, m,
    oac, pic, sle, thm15, tsle,
};
use slideglance_ooxml::Unknown;
#[allow(unused_imports)]
use slideglance_ooxml::value as units;
use slideglance_ooxml_derive::Ooxml;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_Drawing")]
pub struct Drawing {
    #[ooxml(choice)]
    pub choice: Vec<DrawingChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_RelSizeAnchor")]
pub struct RelSizeAnchor {
    #[ooxml(child = "cdr:from", required)]
    pub from: Option<Box<Marker>>,
    #[ooxml(child = "cdr:to", required)]
    pub to: Option<Box<Marker>>,
    #[ooxml(choice, required)]
    pub choice: Option<RelSizeAnchorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_Marker")]
pub struct Marker {
    #[ooxml(child = "cdr:x", simple, required)]
    pub x: Option<String>,
    #[ooxml(child = "cdr:y", simple, required)]
    pub y: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_Shape")]
pub struct Shape {
    #[ooxml(attr = "macro")]
    pub macro_: Option<String>,
    #[ooxml(attr = "textlink")]
    pub textlink: Option<String>,
    #[ooxml(attr = "fLocksText")]
    pub f_locks_text: Option<bool>,
    #[ooxml(attr = "fPublished")]
    pub f_published: Option<bool>,
    #[ooxml(child = "cdr:nvSpPr", required)]
    pub nv_sp_pr: Option<Box<ShapeNonVisual>>,
    #[ooxml(child = "cdr:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cdr:style")]
    pub style: Option<Box<a::ShapeStyle>>,
    #[ooxml(child = "cdr:txBody")]
    pub tx_body: Option<Box<a::TextBody>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_ShapeNonVisual")]
pub struct ShapeNonVisual {
    #[ooxml(child = "cdr:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "cdr:cNvSpPr", required)]
    pub c_nv_sp_pr: Option<Box<a::NonVisualDrawingShapeProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_GroupShape")]
pub struct GroupShape {
    #[ooxml(child = "cdr:nvGrpSpPr", required)]
    pub nv_grp_sp_pr: Option<Box<GroupShapeNonVisual>>,
    #[ooxml(child = "cdr:grpSpPr", required)]
    pub grp_sp_pr: Option<Box<a::GroupShapeProperties>>,
    #[ooxml(choice)]
    pub choice: Vec<GroupShapeChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_GroupShapeNonVisual")]
pub struct GroupShapeNonVisual {
    #[ooxml(child = "cdr:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "cdr:cNvGrpSpPr", required)]
    pub c_nv_grp_sp_pr: Option<Box<a::NonVisualGroupDrawingShapeProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_GraphicFrame")]
pub struct GraphicFrame {
    #[ooxml(attr = "macro")]
    pub macro_: Option<String>,
    #[ooxml(attr = "fPublished")]
    pub f_published: Option<bool>,
    #[ooxml(child = "cdr:nvGraphicFramePr", required)]
    pub nv_graphic_frame_pr: Option<Box<GraphicFrameNonVisual>>,
    #[ooxml(child = "cdr:xfrm", required)]
    pub xfrm: Option<Box<a::Transform2D>>,
    #[ooxml(child = "a:graphic", required)]
    pub graphic: Option<Box<a::GraphicalObject>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_GraphicFrameNonVisual")]
pub struct GraphicFrameNonVisual {
    #[ooxml(child = "cdr:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "cdr:cNvGraphicFramePr", required)]
    pub c_nv_graphic_frame_pr: Option<Box<a::NonVisualGraphicFrameProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_Connector")]
pub struct Connector {
    #[ooxml(attr = "macro")]
    pub macro_: Option<String>,
    #[ooxml(attr = "fPublished")]
    pub f_published: Option<bool>,
    #[ooxml(child = "cdr:nvCxnSpPr", required)]
    pub nv_cxn_sp_pr: Option<Box<ConnectorNonVisual>>,
    #[ooxml(child = "cdr:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cdr:style")]
    pub style: Option<Box<a::ShapeStyle>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_ConnectorNonVisual")]
pub struct ConnectorNonVisual {
    #[ooxml(child = "cdr:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "cdr:cNvCxnSpPr", required)]
    pub c_nv_cxn_sp_pr: Option<Box<a::NonVisualConnectorProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_Picture")]
pub struct Picture {
    #[ooxml(attr = "macro")]
    pub macro_: Option<String>,
    #[ooxml(attr = "fPublished")]
    pub f_published: Option<bool>,
    #[ooxml(child = "cdr:nvPicPr", required)]
    pub nv_pic_pr: Option<Box<PictureNonVisual>>,
    #[ooxml(child = "cdr:blipFill", required)]
    pub blip_fill: Option<Box<a::BlipFillProperties>>,
    #[ooxml(child = "cdr:spPr", required)]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cdr:style")]
    pub style: Option<Box<a::ShapeStyle>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_PictureNonVisual")]
pub struct PictureNonVisual {
    #[ooxml(child = "cdr:cNvPr", required)]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "cdr:cNvPicPr", required)]
    pub c_nv_pic_pr: Option<Box<a::NonVisualPictureProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GroupShapeChoiceChoice {
    #[ooxml(child = "cdr:sp")]
    Sp(Box<Shape>),
    #[ooxml(child = "cdr:grpSp")]
    GrpSp(Box<GroupShape>),
    #[ooxml(child = "cdr:graphicFrame")]
    GraphicFrame(Box<GraphicFrame>),
    #[ooxml(child = "cdr:cxnSp")]
    CxnSp(Box<Connector>),
    #[ooxml(child = "cdr:pic")]
    Pic(Box<Picture>),
    #[ooxml(child = "cdr14:contentPart")]
    ContentPart(Box<cdr14::ContentPart>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum RelSizeAnchorChoiceChoice {
    #[ooxml(child = "cdr:sp")]
    Sp(Box<Shape>),
    #[ooxml(child = "cdr:grpSp")]
    GrpSp(Box<GroupShape>),
    #[ooxml(child = "cdr:graphicFrame")]
    GraphicFrame(Box<GraphicFrame>),
    #[ooxml(child = "cdr:cxnSp")]
    CxnSp(Box<Connector>),
    #[ooxml(child = "cdr:pic")]
    Pic(Box<Picture>),
    #[ooxml(child = "cdr14:contentPart")]
    ContentPart(Box<cdr14::ContentPart>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cdr:CT_AbsSizeAnchor")]
pub struct AbsSizeAnchor {
    #[ooxml(child = "cdr:from", required)]
    pub from: Option<Box<Marker>>,
    #[ooxml(child = "cdr:ext", required)]
    pub ext: Option<Box<a::PositiveSize2D>>,
    #[ooxml(choice, required)]
    pub choice: Option<AbsSizeAnchorChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum AbsSizeAnchorChoiceChoice {
    #[ooxml(child = "cdr:sp")]
    Sp(Box<Shape>),
    #[ooxml(child = "cdr:grpSp")]
    GrpSp(Box<GroupShape>),
    #[ooxml(child = "cdr:graphicFrame")]
    GraphicFrame(Box<GraphicFrame>),
    #[ooxml(child = "cdr:cxnSp")]
    CxnSp(Box<Connector>),
    #[ooxml(child = "cdr:pic")]
    Pic(Box<Picture>),
    #[ooxml(child = "cdr14:contentPart")]
    ContentPart(Box<cdr14::ContentPart>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum DrawingChoiceChoice {
    #[ooxml(child = "cdr:relSizeAnchor")]
    RelSizeAnchor(Box<RelSizeAnchor>),
    #[ooxml(child = "cdr:absSizeAnchor")]
    AbsSizeAnchor(Box<AbsSizeAnchor>),
}

/// Every struct's binding table in this namespace.
pub fn bindings() -> Vec<slideglance_ooxml::TypeBinding> {
    use slideglance_ooxml::Bound;
    vec![
        Drawing::binding(),
        RelSizeAnchor::binding(),
        Marker::binding(),
        Shape::binding(),
        ShapeNonVisual::binding(),
        GroupShape::binding(),
        GroupShapeNonVisual::binding(),
        GraphicFrame::binding(),
        GraphicFrameNonVisual::binding(),
        Connector::binding(),
        ConnectorNonVisual::binding(),
        Picture::binding(),
        PictureNonVisual::binding(),
        AbsSizeAnchor::binding(),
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
