//! Schema types `TableStyleCellStyle` to `PtExtension`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableStyleCellStyle")]
pub struct TableStyleCellStyle {
    #[ooxml(child = "a:tcBdr")]
    pub tc_bdr: Option<Box<TableCellBorderStyle>>,
    #[ooxml(choice)]
    pub choice: Option<TableStyleCellStyleChoiceChoice>,
    #[ooxml(child = "a:cell3D")]
    pub cell3_d: Option<Box<Cell3D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableCellBorderStyle")]
pub struct TableCellBorderStyle {
    #[ooxml(child = "a:left")]
    pub left: Option<Box<ThemeableLineStyle>>,
    #[ooxml(child = "a:right")]
    pub right: Option<Box<ThemeableLineStyle>>,
    #[ooxml(child = "a:top")]
    pub top: Option<Box<ThemeableLineStyle>>,
    #[ooxml(child = "a:bottom")]
    pub bottom: Option<Box<ThemeableLineStyle>>,
    #[ooxml(child = "a:insideH")]
    pub inside_h: Option<Box<ThemeableLineStyle>>,
    #[ooxml(child = "a:insideV")]
    pub inside_v: Option<Box<ThemeableLineStyle>>,
    #[ooxml(child = "a:tl2br")]
    pub tl2br: Option<Box<ThemeableLineStyle>>,
    #[ooxml(child = "a:tr2bl")]
    pub tr2bl: Option<Box<ThemeableLineStyle>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ThemeableLineStyle")]
pub struct ThemeableLineStyle {
    #[ooxml(choice, required)]
    pub choice: Option<ThemeableLineStyleChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ThemeableLineStyleChoiceChoice {
    #[ooxml(child = "a:ln")]
    Ln(Box<LineProperties>),
    #[ooxml(child = "a:lnRef")]
    LnRef(Box<StyleMatrixReference>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TableStyleCellStyleChoiceChoice {
    #[ooxml(child = "a:fill")]
    Fill(Box<FillProperties>),
    #[ooxml(child = "a:fillRef")]
    FillRef(Box<StyleMatrixReference>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Cell3D")]
pub struct Cell3D {
    #[ooxml(attr = "prstMaterial")]
    pub prst_material: Option<PresetMaterialType>,
    #[ooxml(child = "a:bevel", required)]
    pub bevel: Option<Box<Bevel>>,
    #[ooxml(child = "a:lightRig")]
    pub light_rig: Option<Box<LightRig>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TablePropertiesChoice3Choice {
    #[ooxml(child = "a:tableStyle")]
    TableStyle(Box<TableStyle>),
    #[ooxml(child = "a:tableStyleId", simple)]
    TableStyleId(String),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableGrid")]
pub struct TableGrid {
    #[ooxml(child = "a:gridCol", required)]
    pub grid_col: Vec<TableCol>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableCol")]
pub struct TableCol {
    #[ooxml(attr = "w", required)]
    pub w: Option<units::Emu>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableRow")]
pub struct TableRow {
    #[ooxml(attr = "h", required)]
    pub h: Option<units::Emu>,
    #[ooxml(child = "a:tc")]
    pub tc: Vec<TableCell>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableCell")]
pub struct TableCell {
    #[ooxml(attr = "rowSpan")]
    pub row_span: Option<i64>,
    #[ooxml(attr = "gridSpan")]
    pub grid_span: Option<i64>,
    #[ooxml(attr = "hMerge")]
    pub h_merge: Option<bool>,
    #[ooxml(attr = "vMerge")]
    pub v_merge: Option<bool>,
    #[ooxml(attr = "id")]
    pub id: Option<String>,
    #[ooxml(child = "a:txBody")]
    pub tx_body: Option<Box<TextBody>>,
    #[ooxml(child = "a:tcPr")]
    pub tc_pr: Option<Box<TableCellProperties>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableCellProperties")]
pub struct TableCellProperties {
    #[ooxml(attr = "marL")]
    pub mar_l: Option<units::Emu>,
    #[ooxml(attr = "marR")]
    pub mar_r: Option<units::Emu>,
    #[ooxml(attr = "marT")]
    pub mar_t: Option<units::Emu>,
    #[ooxml(attr = "marB")]
    pub mar_b: Option<units::Emu>,
    #[ooxml(attr = "vert")]
    pub vert: Option<TextVerticalType>,
    #[ooxml(attr = "anchor")]
    pub anchor: Option<TextAnchoringType>,
    #[ooxml(attr = "anchorCtr")]
    pub anchor_ctr: Option<bool>,
    #[ooxml(attr = "horzOverflow")]
    pub horz_overflow: Option<TextHorzOverflowType>,
    #[ooxml(child = "a:lnL")]
    pub ln_l: Option<Box<LineProperties>>,
    #[ooxml(child = "a:lnR")]
    pub ln_r: Option<Box<LineProperties>>,
    #[ooxml(child = "a:lnT")]
    pub ln_t: Option<Box<LineProperties>>,
    #[ooxml(child = "a:lnB")]
    pub ln_b: Option<Box<LineProperties>>,
    #[ooxml(child = "a:lnTlToBr")]
    pub ln_tl_to_br: Option<Box<LineProperties>>,
    #[ooxml(child = "a:lnBlToTr")]
    pub ln_bl_to_tr: Option<Box<LineProperties>>,
    #[ooxml(child = "a:cell3D")]
    pub cell3_d: Option<Box<Cell3D>>,
    #[ooxml(choice)]
    pub fill_properties: Option<TableCellPropertiesFillPropertiesChoice>,
    #[ooxml(child = "a:headers")]
    pub headers: Option<Box<Headers>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TableCellPropertiesFillPropertiesChoice {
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

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_Headers")]
pub struct Headers {
    #[ooxml(child = "a:header", simple)]
    pub header: Vec<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_TableStyleList")]
pub struct TableStyleList {
    #[ooxml(attr = "def", required)]
    pub def: Option<String>,
    #[ooxml(child = "a:tblStyle")]
    pub tbl_style: Vec<TableStyle>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualDrawingProps")]
pub struct NonVisualDrawingProps {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(attr = "descr")]
    pub descr: Option<String>,
    #[ooxml(attr = "hidden")]
    pub hidden: Option<bool>,
    #[ooxml(attr = "title")]
    pub title: Option<String>,
    #[ooxml(child = "a:hlinkClick")]
    pub hlink_click: Option<Box<Hyperlink>>,
    #[ooxml(child = "a:hlinkHover")]
    pub hlink_hover: Option<Box<Hyperlink>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<NonVisualDrawingPropsExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualDrawingPropsExtensionList")]
pub struct NonVisualDrawingPropsExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<NonVisualDrawingPropsExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualDrawingPropsExtension")]
pub struct NonVisualDrawingPropsExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "a14:compatExt")]
    pub compat_ext: Option<Box<a14::CompatExt>>,
    #[ooxml(child = "a15:backgroundPr")]
    pub background_pr: Option<Box<a15::BackgroundPr>>,
    #[ooxml(child = "a16:creationId")]
    pub creation_id: Option<Box<a16::CreationId>>,
    #[ooxml(child = "a16:predDERef")]
    pub pred_de_ref: Option<Box<a16::PredecessorDrawingElementReference>>,
    #[ooxml(child = "adec:decorative")]
    pub decorative: Option<Box<adec::Decorative>>,
    #[ooxml(child = "aclsh:classification")]
    pub classification: Option<Box<aclsh::ClassificationOutcome>>,
    #[ooxml(child = "asl:scriptLink")]
    pub script_link: Option<Box<asl::ScriptLink>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualGroupDrawingShapeProps")]
pub struct NonVisualGroupDrawingShapeProps {
    #[ooxml(child = "a:grpSpLocks")]
    pub grp_sp_locks: Option<Box<GroupLocking>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<NonVisualGroupDrawingShapePropsExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GroupLocking")]
pub struct GroupLocking {
    #[ooxml(attr = "noGrp")]
    pub no_grp: Option<bool>,
    #[ooxml(attr = "noUngrp")]
    pub no_ungrp: Option<bool>,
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
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualGroupDrawingShapePropsExtensionList")]
pub struct NonVisualGroupDrawingShapePropsExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<NonVisualGroupDrawingShapePropsExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualGroupDrawingShapePropsExtension")]
pub struct NonVisualGroupDrawingShapePropsExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "a15:nonVisualGroupProps")]
    pub non_visual_group_props: Option<Box<a15::NonVisualGroupProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GroupShapeProperties")]
pub struct GroupShapeProperties {
    #[ooxml(attr = "bwMode")]
    pub bw_mode: Option<BlackWhiteMode>,
    #[ooxml(child = "a:xfrm")]
    pub xfrm: Option<Box<GroupTransform2D>>,
    #[ooxml(choice)]
    pub choice: Option<GroupShapePropertiesChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Option<GroupShapePropertiesChoice2Choice>,
    #[ooxml(child = "a:scene3d")]
    pub scene3d: Option<Box<Scene3D>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_GroupTransform2D")]
pub struct GroupTransform2D {
    #[ooxml(attr = "rot")]
    pub rot: Option<units::Angle>,
    #[ooxml(attr = "flipH")]
    pub flip_h: Option<bool>,
    #[ooxml(attr = "flipV")]
    pub flip_v: Option<bool>,
    #[ooxml(child = "a:off")]
    pub off: Option<Box<Point2D>>,
    #[ooxml(child = "a:ext")]
    pub ext: Option<Box<PositiveSize2D>>,
    #[ooxml(child = "a:chOff")]
    pub ch_off: Option<Box<Point2D>>,
    #[ooxml(child = "a:chExt")]
    pub ch_ext: Option<Box<PositiveSize2D>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GroupShapePropertiesChoiceChoice {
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
pub enum GroupShapePropertiesChoice2Choice {
    #[ooxml(child = "a:effectLst")]
    EffectLst(Box<EffectList>),
    #[ooxml(child = "a:effectDag")]
    EffectDag(Box<EffectContainer>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_NonVisualDrawingShapeProps")]
pub struct NonVisualDrawingShapeProps {
    #[ooxml(attr = "txBox")]
    pub tx_box: Option<bool>,
    #[ooxml(child = "a:spLocks")]
    pub sp_locks: Option<Box<ShapeLocking>>,
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_ShapeLocking")]
pub struct ShapeLocking {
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
    #[ooxml(child = "a:extLst")]
    pub ext_lst: Option<Box<OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PtExtensionList")]
pub struct PtExtensionList {
    #[ooxml(child = "a:ext")]
    pub ext: Vec<PtExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "a:CT_PtExtension")]
pub struct PtExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "dgm14:cNvPr")]
    pub c_nv_pr: Option<Box<NonVisualDrawingProps>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
