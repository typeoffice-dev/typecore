//! Schema types `CompressPictureProps` to `ShapeMonikerList`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_CompressPictureProps")]
pub struct CompressPictureProps {
    #[ooxml(attr = "removeCrop")]
    pub remove_crop: Option<bool>,
    #[ooxml(attr = "useLocalDpi")]
    pub use_local_dpi: Option<bool>,
    #[ooxml(attr = "cstate")]
    pub cstate: Option<a::BlipCompression>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ConnectorMoniker")]
pub struct ConnectorMoniker {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "creationId")]
    pub creation_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ConnectorMonikerList")]
pub struct ConnectorMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_DocumentContextMonikerList")]
pub struct DocumentContextMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_DrawingElementMonikerList")]
pub struct DrawingElementMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_DrawingElementPackage")]
pub struct DrawingElementPackage {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_DrawingMonikerList")]
pub struct DrawingMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_DrawingSelectionStgList")]
pub struct DrawingSelectionStgList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_EditorSelectionStgList")]
pub struct EditorSelectionStgList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_Empty")]
pub struct Empty {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_GraphicFrameMoniker")]
pub struct GraphicFrameMoniker {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "creationId")]
    pub creation_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_GraphicFrameMonikerList")]
pub struct GraphicFrameMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_GraphicParentMonikerList")]
pub struct GraphicParentMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_GroupCommand")]
pub struct GroupCommand {
    #[ooxml(attr = "verId")]
    pub ver_id: Option<i64>,
    #[ooxml(attr = "preventRegroup")]
    pub prevent_regroup: Option<bool>,
    #[ooxml(attr = "grpId")]
    pub grp_id: Option<i64>,
    #[ooxml(child = "oac:dgMkLst", required)]
    pub dg_mk_lst: Option<Box<DrawingMonikerList>>,
    #[ooxml(choice)]
    pub choice: Vec<GroupCommandChoiceChoice>,
    #[ooxml(child = "oac:grpSpPr")]
    pub grp_sp_pr: Option<Box<a::GroupShapeProperties>>,
    #[ooxml(child = "oac:cNvPr")]
    pub c_nv_pr: Option<Box<a::NonVisualDrawingProps>>,
    #[ooxml(child = "oac:cNvGrpSpPr")]
    pub c_nv_grp_sp_pr: Option<Box<a::NonVisualGroupDrawingShapeProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ShapeMoniker")]
pub struct ShapeMoniker {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "creationId")]
    pub creation_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_GroupShapeMoniker")]
pub struct GroupShapeMoniker {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "creationId")]
    pub creation_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_PictureMoniker")]
pub struct PictureMoniker {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "creationId")]
    pub creation_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_InkMoniker")]
pub struct InkMoniker {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "creationId")]
    pub creation_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GroupCommandChoiceChoice {
    #[ooxml(child = "oac:spMk")]
    SpMk(Box<ShapeMoniker>),
    #[ooxml(child = "oac:grpSpMk")]
    GrpSpMk(Box<GroupShapeMoniker>),
    #[ooxml(child = "oac:graphicFrameMk")]
    GraphicFrameMk(Box<GraphicFrameMoniker>),
    #[ooxml(child = "oac:cxnSpMk")]
    CxnSpMk(Box<ConnectorMoniker>),
    #[ooxml(child = "oac:picMk")]
    PicMk(Box<PictureMoniker>),
    #[ooxml(child = "oac:inkMk")]
    InkMk(Box<InkMoniker>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_GroupShapeMonikerList")]
pub struct GroupShapeMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_HyperlinkMonikerList")]
pub struct HyperlinkMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ImgLink")]
pub struct ImgLink {
    #[ooxml(attr = "tgt", required)]
    pub tgt: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_InkMonikerList")]
pub struct InkMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_Model3DMonikerList")]
pub struct Model3DMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyHyperlinkProps")]
pub struct ModifyHyperlinkProps {
    #[ooxml(child = "oac:hlinkClick")]
    pub hlink_click: Option<Box<HyperlinkProps>>,
    #[ooxml(child = "oac:hlinkHover")]
    pub hlink_hover: Option<Box<HyperlinkProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_HyperlinkProps")]
pub struct HyperlinkProps {
    #[ooxml(attr = "source")]
    pub source: Option<String>,
    #[ooxml(attr = "action")]
    pub action: Option<String>,
    #[ooxml(attr = "tgtFrame")]
    pub tgt_frame: Option<String>,
    #[ooxml(attr = "tooltip")]
    pub tooltip: Option<String>,
    #[ooxml(attr = "highlightClick")]
    pub highlight_click: Option<bool>,
    #[ooxml(attr = "endSnd")]
    pub end_snd: Option<bool>,
    #[ooxml(attr = "sndName")]
    pub snd_name: Option<String>,
    #[ooxml(child = "oac:sndData", simple)]
    pub snd_data: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyNonVisualConnectorProps")]
pub struct ModifyNonVisualConnectorProps {
    #[ooxml(attr = "noGrp")]
    pub no_grp: Option<bool>,
    #[ooxml(attr = "noSelect")]
    pub no_select: Option<bool>,
    #[ooxml(attr = "noRot")]
    pub no_rot: Option<bool>,
    #[ooxml(attr = "noChangeAspect")]
    pub no_change_aspect: Option<bool>,
    #[ooxml(attr = "noMove")]
    pub no_move: Option<bool>,
    #[ooxml(attr = "noResize")]
    pub no_resize: Option<bool>,
    #[ooxml(attr = "noEditPoints")]
    pub no_edit_points: Option<bool>,
    #[ooxml(attr = "noAdjustHandles")]
    pub no_adjust_handles: Option<bool>,
    #[ooxml(attr = "noChangeArrowheads")]
    pub no_change_arrowheads: Option<bool>,
    #[ooxml(attr = "noChangeShapeType")]
    pub no_change_shape_type: Option<bool>,
    #[ooxml(child = "oac:stCxn")]
    pub st_cxn: Option<Box<a::Connection>>,
    #[ooxml(child = "oac:endCxn")]
    pub end_cxn: Option<Box<a::Connection>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyNonVisualDrawingShapeProps")]
pub struct ModifyNonVisualDrawingShapeProps {
    #[ooxml(attr = "noGrp")]
    pub no_grp: Option<bool>,
    #[ooxml(attr = "noSelect")]
    pub no_select: Option<bool>,
    #[ooxml(attr = "noRot")]
    pub no_rot: Option<bool>,
    #[ooxml(attr = "noChangeAspect")]
    pub no_change_aspect: Option<bool>,
    #[ooxml(attr = "noMove")]
    pub no_move: Option<bool>,
    #[ooxml(attr = "noResize")]
    pub no_resize: Option<bool>,
    #[ooxml(attr = "noEditPoints")]
    pub no_edit_points: Option<bool>,
    #[ooxml(attr = "noAdjustHandles")]
    pub no_adjust_handles: Option<bool>,
    #[ooxml(attr = "noChangeArrowheads")]
    pub no_change_arrowheads: Option<bool>,
    #[ooxml(attr = "noChangeShapeType")]
    pub no_change_shape_type: Option<bool>,
    #[ooxml(attr = "noTextEdit")]
    pub no_text_edit: Option<bool>,
    #[ooxml(attr = "txBox")]
    pub tx_box: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyNonVisualGraphicFrameProps")]
pub struct ModifyNonVisualGraphicFrameProps {
    #[ooxml(attr = "noGrp")]
    pub no_grp: Option<bool>,
    #[ooxml(attr = "noDrilldown")]
    pub no_drilldown: Option<bool>,
    #[ooxml(attr = "noSelect")]
    pub no_select: Option<bool>,
    #[ooxml(attr = "noChangeAspect")]
    pub no_change_aspect: Option<bool>,
    #[ooxml(attr = "noMove")]
    pub no_move: Option<bool>,
    #[ooxml(attr = "noResize")]
    pub no_resize: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyNonVisualInkProps")]
pub struct ModifyNonVisualInkProps {
    #[ooxml(attr = "noGrp")]
    pub no_grp: Option<bool>,
    #[ooxml(attr = "noSelect")]
    pub no_select: Option<bool>,
    #[ooxml(attr = "noRot")]
    pub no_rot: Option<bool>,
    #[ooxml(attr = "noChangeAspect")]
    pub no_change_aspect: Option<bool>,
    #[ooxml(attr = "noMove")]
    pub no_move: Option<bool>,
    #[ooxml(attr = "noResize")]
    pub no_resize: Option<bool>,
    #[ooxml(attr = "noEditPoints")]
    pub no_edit_points: Option<bool>,
    #[ooxml(attr = "noAdjustHandles")]
    pub no_adjust_handles: Option<bool>,
    #[ooxml(attr = "noChangeArrowheads")]
    pub no_change_arrowheads: Option<bool>,
    #[ooxml(attr = "noChangeShapeType")]
    pub no_change_shape_type: Option<bool>,
    #[ooxml(attr = "isComment")]
    pub is_comment: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyNonVisualPictureProps")]
pub struct ModifyNonVisualPictureProps {
    #[ooxml(attr = "noGrp")]
    pub no_grp: Option<bool>,
    #[ooxml(attr = "noSelect")]
    pub no_select: Option<bool>,
    #[ooxml(attr = "noRot")]
    pub no_rot: Option<bool>,
    #[ooxml(attr = "noChangeAspect")]
    pub no_change_aspect: Option<bool>,
    #[ooxml(attr = "noMove")]
    pub no_move: Option<bool>,
    #[ooxml(attr = "noResize")]
    pub no_resize: Option<bool>,
    #[ooxml(attr = "noEditPoints")]
    pub no_edit_points: Option<bool>,
    #[ooxml(attr = "noAdjustHandles")]
    pub no_adjust_handles: Option<bool>,
    #[ooxml(attr = "noChangeArrowheads")]
    pub no_change_arrowheads: Option<bool>,
    #[ooxml(attr = "noChangeShapeType")]
    pub no_change_shape_type: Option<bool>,
    #[ooxml(attr = "noCrop")]
    pub no_crop: Option<bool>,
    #[ooxml(attr = "preferRelativeResize")]
    pub prefer_relative_resize: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ModifyShapeStyleProps")]
pub struct ModifyShapeStyleProps {
    #[ooxml(child = "oac:lnRef")]
    pub ln_ref: Option<Box<a::StyleMatrixReference>>,
    #[ooxml(child = "oac:fillRef")]
    pub fill_ref: Option<Box<a::StyleMatrixReference>>,
    #[ooxml(child = "oac:effectRef")]
    pub effect_ref: Option<Box<a::StyleMatrixReference>>,
    #[ooxml(child = "oac:fontRef")]
    pub font_ref: Option<Box<a::FontReference>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_PictureMonikerList")]
pub struct PictureMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_RelativeRectProps")]
pub struct RelativeRectProps {
    #[ooxml(attr = "l")]
    pub l: Option<i64>,
    #[ooxml(attr = "t")]
    pub t: Option<i64>,
    #[ooxml(attr = "r")]
    pub r: Option<i64>,
    #[ooxml(attr = "b")]
    pub b: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ResourceUrl")]
pub struct ResourceUrl {
    #[ooxml(attr = "src")]
    pub src: Option<String>,
    #[ooxml(attr = "linkage")]
    pub linkage: Option<CTResourceLinkage>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(CTResourceLinkage, "oac:CT_ResourceLinkage", { Embed => "embed", Link => "link", LinkAndEmbed => "linkAndEmbed" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_SVGBlipMonikerList")]
pub struct SVGBlipMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "oac:CT_ShapeMonikerList")]
pub struct ShapeMonikerList {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
