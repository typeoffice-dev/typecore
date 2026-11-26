//! Schema types `BackgroundFormatting` to `GvmlGroupShapeExtension`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_BackgroundFormatting")]
pub struct BackgroundFormatting {
    #[ooxml(choice)]
    pub choice: Option<BackgroundFormattingChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<BackgroundFormattingChoice2Choice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BackgroundFormattingChoiceChoice {
    #[ooxml(child = "a:noFill")]
    NoFill(Box<NoFillProperties>),
    #[ooxml(child = "a:solidFill")]
    SolidFill(Box<SolidColorFillProperties>),
    #[ooxml(child = "a:gradFill")]
    GradFill(Box<GradientFillProperties>),
    #[ooxml(child = "a:blipFill")]
    BlipFill(Box<BlipFillProperties>),
    #[ooxml(child = "a:pattFill")]
    PattFill(Box<PatternFillProperties>),
    #[ooxml(child = "a:grpFill")]
    GrpFill(Box<GroupFillProperties>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BackgroundFormattingChoice2Choice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_WholeE2oFormatting")]
pub struct WholeE2oFormatting {
    #[ooxml(child = "a:ln")]
    pub ln: Option<Box<LineProperties>>,
    #[ooxml(choice)]
    pub choice: Option<WholeE2oFormattingChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum WholeE2oFormattingChoiceChoice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_DataModelExtensionList")]
pub struct DataModelExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<DataModelExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_DataModelExtension")]
pub struct DataModelExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "dsp:dataModelExt")]
    pub data_model_ext: Option<Box<dsp::DataModelExtBlock>>,
    #[ooxml(child = "dgm14:recolorImg")]
    pub recolor_img: Option<Box<dgm14::Boolean>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualGraphicFrameProperties")]
pub struct NonVisualGraphicFrameProperties {
    #[ooxml(child = "a:graphicFrameLocks")]
    pub graphic_frame_locks: Option<Box<GraphicalObjectFrameLocking>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GraphicalObjectFrameLocking")]
pub struct GraphicalObjectFrameLocking {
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
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualConnectorProperties")]
pub struct NonVisualConnectorProperties {
    #[ooxml(child = "a:cxnSpLocks")]
    pub cxn_sp_locks: Option<Box<ConnectorLocking>>,
    #[ooxml(child = "a:stCxn")]
    pub st_cxn: Option<Box<Connection>>,
    #[ooxml(child = "a:endCxn")]
    pub end_cxn: Option<Box<Connection>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ConnectorLocking")]
pub struct ConnectorLocking {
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
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<ConnectorLockingExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ConnectorLockingExtensionList")]
pub struct ConnectorLockingExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<ConnectorLockingExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ConnectorLockingExtension")]
pub struct ConnectorLockingExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "a:graphic")]
    pub graphic: Option<Box<GraphicalObject>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Connection")]
pub struct Connection {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualPictureProperties")]
pub struct NonVisualPictureProperties {
    #[ooxml(attr = "preferRelativeResize")]
    pub prefer_relative_resize: Option<bool>,
    #[ooxml(child = "a:picLocks")]
    pub pic_locks: Option<Box<PictureLocking>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<NonVisualPicturePropertiesExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PictureLocking")]
pub struct PictureLocking {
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
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualPicturePropertiesExtensionList")]
pub struct NonVisualPicturePropertiesExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<NonVisualPicturePropertiesExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualPicturePropertiesExtension")]
pub struct NonVisualPicturePropertiesExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "a14:cameraTool")]
    pub camera_tool: Option<Box<a14::CameraTool>>,
    #[ooxml(child = "a15:signatureLine")]
    pub signature_line: Option<Box<a15::SignatureLine>>,
    #[ooxml(child = "a15:objectPr")]
    pub object_pr: Option<Box<a15::ObjectPr>>,
    #[ooxml(child = "alf:liveFeedProps")]
    pub live_feed_props: Option<Box<alf::LiveFeedProperties>>,
    #[ooxml(child = "aif:imageFormula")]
    pub image_formula: Option<Box<aif::ImageFormula>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlGroupShape")]
pub struct GvmlGroupShape {
    #[ooxml(child = "a:nvGrpSpPr", required)]
    pub nv_grp_sp_pr: Option<Box<GvmlGroupShapeNonVisual>>,
    #[ooxml(child = "a:grpSpPr", required)]
    pub grp_sp_pr: Option<Box<GroupShapeProperties>>,
    #[ooxml(choice)]
    pub choice: Vec<GvmlGroupShapeChoiceChoice>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<GvmlGroupShapeExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlGroupShapeNonVisual")]
pub struct GvmlGroupShapeNonVisual {
    #[ooxml(child = "a:cNvPr", required)]
    pub c_nv_pr: Option<Box<NonVisualDrawingProps>>,
    #[ooxml(child = "a:cNvGrpSpPr", required)]
    pub c_nv_grp_sp_pr: Option<Box<NonVisualGroupDrawingShapeProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlTextShape")]
pub struct GvmlTextShape {
    #[ooxml(child = "a:txBody", required)]
    pub tx_body: Option<Box<TextBody>>,
    #[ooxml(choice, required)]
    pub choice: Option<GvmlTextShapeChoiceChoice>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlUseShapeRectangle")]
pub struct GvmlUseShapeRectangle {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GvmlTextShapeChoiceChoice {
    #[ooxml(child = "a:useSpRect")]
    UseSpRect(Box<GvmlUseShapeRectangle>),
    #[ooxml(child = "a:xfrm")]
    Xfrm(Box<Transform2D>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlShape")]
pub struct GvmlShape {
    #[ooxml(child = "a:nvSpPr", required)]
    pub nv_sp_pr: Option<Box<GvmlShapeNonVisual>>,
    #[ooxml(child = "a:spPr", required)]
    pub sp_pr: Option<Box<ShapeProperties>>,
    #[ooxml(child = "a:txSp")]
    pub tx_sp: Option<Box<GvmlTextShape>>,
    #[ooxml(child = "a:style")]
    pub style: Option<Box<ShapeStyle>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlShapeNonVisual")]
pub struct GvmlShapeNonVisual {
    #[ooxml(child = "a:cNvPr", required)]
    pub c_nv_pr: Option<Box<NonVisualDrawingProps>>,
    #[ooxml(child = "a:cNvSpPr", required)]
    pub c_nv_sp_pr: Option<Box<NonVisualDrawingShapeProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlConnector")]
pub struct GvmlConnector {
    #[ooxml(child = "a:nvCxnSpPr", required)]
    pub nv_cxn_sp_pr: Option<Box<GvmlConnectorNonVisual>>,
    #[ooxml(child = "a:spPr", required)]
    pub sp_pr: Option<Box<ShapeProperties>>,
    #[ooxml(child = "a:style")]
    pub style: Option<Box<ShapeStyle>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlConnectorNonVisual")]
pub struct GvmlConnectorNonVisual {
    #[ooxml(child = "a:cNvPr", required)]
    pub c_nv_pr: Option<Box<NonVisualDrawingProps>>,
    #[ooxml(child = "a:cNvCxnSpPr", required)]
    pub c_nv_cxn_sp_pr: Option<Box<NonVisualConnectorProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlPicture")]
pub struct GvmlPicture {
    #[ooxml(child = "a:nvPicPr", required)]
    pub nv_pic_pr: Option<Box<GvmlPictureNonVisual>>,
    #[ooxml(child = "a:blipFill", required)]
    pub blip_fill: Option<Box<BlipFillProperties>>,
    #[ooxml(child = "a:spPr", required)]
    pub sp_pr: Option<Box<ShapeProperties>>,
    #[ooxml(child = "a:style")]
    pub style: Option<Box<ShapeStyle>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlPictureNonVisual")]
pub struct GvmlPictureNonVisual {
    #[ooxml(child = "a:cNvPr", required)]
    pub c_nv_pr: Option<Box<NonVisualDrawingProps>>,
    #[ooxml(child = "a:cNvPicPr", required)]
    pub c_nv_pic_pr: Option<Box<NonVisualPictureProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlGraphicalObjectFrame")]
pub struct GvmlGraphicalObjectFrame {
    #[ooxml(child = "a:nvGraphicFramePr", required)]
    pub nv_graphic_frame_pr: Option<Box<GvmlGraphicFrameNonVisual>>,
    #[ooxml(child = "a:graphic", required)]
    pub graphic: Option<Box<GraphicalObject>>,
    #[ooxml(child = "a:xfrm", required)]
    pub xfrm: Option<Box<Transform2D>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlGraphicFrameNonVisual")]
pub struct GvmlGraphicFrameNonVisual {
    #[ooxml(child = "a:cNvPr", required)]
    pub c_nv_pr: Option<Box<NonVisualDrawingProps>>,
    #[ooxml(child = "a:cNvGraphicFramePr", required)]
    pub c_nv_graphic_frame_pr: Option<Box<NonVisualGraphicFrameProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GvmlGroupShapeChoiceChoice {
    #[ooxml(child = "a:txSp")]
    TxSp(Box<GvmlTextShape>),
    #[ooxml(child = "a:sp")]
    Sp(Box<GvmlShape>),
    #[ooxml(child = "a:cxnSp")]
    CxnSp(Box<GvmlConnector>),
    #[ooxml(child = "a:pic")]
    Pic(Box<GvmlPicture>),
    #[ooxml(child = "a14:contentPart")]
    ContentPart(Box<a14::GvmlContentPart>),
    #[ooxml(child = "a:graphicFrame")]
    GraphicFrame(Box<GvmlGraphicalObjectFrame>),
    #[ooxml(child = "a:grpSp")]
    GrpSp(Box<GvmlGroupShape>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlGroupShapeExtensionList")]
pub struct GvmlGroupShapeExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<GvmlGroupShapeExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GvmlGroupShapeExtension")]
pub struct GvmlGroupShapeExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "a14:isCanvas")]
    pub is_canvas: Option<Box<a14::IsGvmlCanvas>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
