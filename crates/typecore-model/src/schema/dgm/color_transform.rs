//! Schema types `ColorTransform` to `Name`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_ColorTransform")]
pub struct ColorTransform {
    #[ooxml(attr = "uniqueId")]
    pub unique_id: Option<String>,
    #[ooxml(attr = "minVer")]
    pub min_ver: Option<String>,
    #[ooxml(child = "dgm:title")]
    pub title: Vec<CTName>,
    #[ooxml(child = "dgm:desc")]
    pub desc: Vec<CTDescription>,
    #[ooxml(child = "dgm:catLst")]
    pub cat_lst: Option<Box<CTCategories>>,
    #[ooxml(child = "dgm:styleLbl")]
    pub style_lbl: Vec<CTStyleLabel>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_CTName")]
pub struct CTName {
    #[ooxml(attr = "lang")]
    pub lang: Option<String>,
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_CTDescription")]
pub struct CTDescription {
    #[ooxml(attr = "lang")]
    pub lang: Option<String>,
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_CTCategories")]
pub struct CTCategories {
    #[ooxml(child = "dgm:cat")]
    pub cat: Vec<CTCategory>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_CTCategory")]
pub struct CTCategory {
    #[ooxml(attr = "type", required)]
    pub type_: Option<String>,
    #[ooxml(attr = "pri", required)]
    pub pri: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_CTStyleLabel")]
pub struct CTStyleLabel {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(child = "dgm:fillClrLst")]
    pub fill_clr_lst: Option<Box<Colors>>,
    #[ooxml(child = "dgm:linClrLst")]
    pub lin_clr_lst: Option<Box<Colors>>,
    #[ooxml(child = "dgm:effectClrLst")]
    pub effect_clr_lst: Option<Box<Colors>>,
    #[ooxml(child = "dgm:txLinClrLst")]
    pub tx_lin_clr_lst: Option<Box<Colors>>,
    #[ooxml(child = "dgm:txFillClrLst")]
    pub tx_fill_clr_lst: Option<Box<Colors>>,
    #[ooxml(child = "dgm:txEffectClrLst")]
    pub tx_effect_clr_lst: Option<Box<Colors>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Colors")]
pub struct Colors {
    #[ooxml(attr = "meth")]
    pub meth: Option<ClrAppMethod>,
    #[ooxml(attr = "hueDir")]
    pub hue_dir: Option<HueDir>,
    #[ooxml(choice)]
    pub choice: Vec<ColorsChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ClrAppMethod, "dgm:ST_ClrAppMethod", { Span => "span", Cycle => "cycle", Repeat => "repeat" });

slideglance_ooxml::token_enum!(HueDir, "dgm:ST_HueDir", { Cw => "cw", Ccw => "ccw" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ColorsChoiceChoice {
    #[ooxml(child = "a:scrgbClr")]
    ScrgbClr(Box<a::ScRgbColor>),
    #[ooxml(child = "a:srgbClr")]
    SrgbClr(Box<a::SRgbColor>),
    #[ooxml(child = "a:hslClr")]
    HslClr(Box<a::HslColor>),
    #[ooxml(child = "a:sysClr")]
    SysClr(Box<a::SystemColor>),
    #[ooxml(child = "a:schemeClr")]
    SchemeClr(Box<a::SchemeColor>),
    #[ooxml(child = "a:prstClr")]
    PrstClr(Box<a::PresetColor>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_ColorTransformHeader")]
pub struct ColorTransformHeader {
    #[ooxml(attr = "uniqueId", required)]
    pub unique_id: Option<String>,
    #[ooxml(attr = "minVer")]
    pub min_ver: Option<String>,
    #[ooxml(attr = "resId")]
    pub res_id: Option<i64>,
    #[ooxml(child = "dgm:title", required)]
    pub title: Vec<CTName>,
    #[ooxml(child = "dgm:desc", required)]
    pub desc: Vec<CTDescription>,
    #[ooxml(child = "dgm:catLst")]
    pub cat_lst: Option<Box<CTCategories>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_ColorTransformHeaderLst")]
pub struct ColorTransformHeaderLst {
    #[ooxml(child = "dgm:colorsDefHdr")]
    pub colors_def_hdr: Vec<ColorTransformHeader>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_DataModelRoot")]
pub struct DataModelRoot {
    #[ooxml(child = "dgm:ptLst", required)]
    pub pt_lst: Option<Box<PtList>>,
    #[ooxml(child = "dgm:cxnLst")]
    pub cxn_lst: Option<Box<CxnList>>,
    #[ooxml(child = "dgm:bg")]
    pub bg: Option<Box<a::BackgroundFormatting>>,
    #[ooxml(child = "dgm:whole")]
    pub whole: Option<Box<a::WholeE2oFormatting>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::DataModelExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_PtList")]
pub struct PtList {
    #[ooxml(child = "dgm:pt")]
    pub pt: Vec<Pt>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Pt")]
pub struct Pt {
    #[ooxml(attr = "modelId", required)]
    pub model_id: Option<String>,
    #[ooxml(attr = "type")]
    pub type_: Option<PtType>,
    #[ooxml(attr = "cxnId")]
    pub cxn_id: Option<String>,
    #[ooxml(child = "dgm:prSet")]
    pub pr_set: Option<Box<ElemPropSet>>,
    #[ooxml(child = "dgm:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "dgm:t")]
    pub t: Option<Box<a::TextBody>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::PtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PtType, "dgm:ST_PtType", { Node => "node", Asst => "asst", Doc => "doc", Pres => "pres", ParTrans => "parTrans", SibTrans => "sibTrans" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_ElemPropSet")]
pub struct ElemPropSet {
    #[ooxml(attr = "presAssocID")]
    pub pres_assoc_id: Option<String>,
    #[ooxml(attr = "presName")]
    pub pres_name: Option<String>,
    #[ooxml(attr = "presStyleLbl")]
    pub pres_style_lbl: Option<String>,
    #[ooxml(attr = "presStyleIdx")]
    pub pres_style_idx: Option<i64>,
    #[ooxml(attr = "presStyleCnt")]
    pub pres_style_cnt: Option<i64>,
    #[ooxml(attr = "loTypeId")]
    pub lo_type_id: Option<String>,
    #[ooxml(attr = "loCatId")]
    pub lo_cat_id: Option<String>,
    #[ooxml(attr = "qsTypeId")]
    pub qs_type_id: Option<String>,
    #[ooxml(attr = "qsCatId")]
    pub qs_cat_id: Option<String>,
    #[ooxml(attr = "csTypeId")]
    pub cs_type_id: Option<String>,
    #[ooxml(attr = "csCatId")]
    pub cs_cat_id: Option<String>,
    #[ooxml(attr = "coherent3DOff")]
    pub coherent3_d_off: Option<bool>,
    #[ooxml(attr = "phldrT")]
    pub phldr_t: Option<String>,
    #[ooxml(attr = "phldr")]
    pub phldr: Option<bool>,
    #[ooxml(attr = "custAng")]
    pub cust_ang: Option<i64>,
    #[ooxml(attr = "custFlipVert")]
    pub cust_flip_vert: Option<bool>,
    #[ooxml(attr = "custFlipHor")]
    pub cust_flip_hor: Option<bool>,
    #[ooxml(attr = "custSzX")]
    pub cust_sz_x: Option<i64>,
    #[ooxml(attr = "custSzY")]
    pub cust_sz_y: Option<i64>,
    #[ooxml(attr = "custScaleX")]
    pub cust_scale_x: Option<units::Percent>,
    #[ooxml(attr = "custScaleY")]
    pub cust_scale_y: Option<units::Percent>,
    #[ooxml(attr = "custT")]
    pub cust_t: Option<bool>,
    #[ooxml(attr = "custLinFactX")]
    pub cust_lin_fact_x: Option<units::Percent>,
    #[ooxml(attr = "custLinFactY")]
    pub cust_lin_fact_y: Option<units::Percent>,
    #[ooxml(attr = "custLinFactNeighborX")]
    pub cust_lin_fact_neighbor_x: Option<units::Percent>,
    #[ooxml(attr = "custLinFactNeighborY")]
    pub cust_lin_fact_neighbor_y: Option<units::Percent>,
    #[ooxml(attr = "custRadScaleRad")]
    pub cust_rad_scale_rad: Option<units::Percent>,
    #[ooxml(attr = "custRadScaleInc")]
    pub cust_rad_scale_inc: Option<units::Percent>,
    #[ooxml(child = "dgm:presLayoutVars")]
    pub pres_layout_vars: Option<Box<LayoutVariablePropertySet>>,
    #[ooxml(child = "dgm:style")]
    pub style: Option<Box<a::ShapeStyle>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_LayoutVariablePropertySet")]
pub struct LayoutVariablePropertySet {
    #[ooxml(child = "dgm:orgChart")]
    pub org_chart: Option<Box<OrgChart>>,
    #[ooxml(child = "dgm:chMax")]
    pub ch_max: Option<Box<ChildMax>>,
    #[ooxml(child = "dgm:chPref")]
    pub ch_pref: Option<Box<ChildPref>>,
    #[ooxml(child = "dgm:bulletEnabled")]
    pub bullet_enabled: Option<Box<BulletEnabled>>,
    #[ooxml(child = "dgm:dir")]
    pub dir: Option<Box<Direction>>,
    #[ooxml(child = "dgm:hierBranch")]
    pub hier_branch: Option<Box<HierBranchStyle>>,
    #[ooxml(child = "dgm:animOne")]
    pub anim_one: Option<Box<AnimOne>>,
    #[ooxml(child = "dgm:animLvl")]
    pub anim_lvl: Option<Box<AnimLvl>>,
    #[ooxml(child = "dgm:resizeHandles")]
    pub resize_handles: Option<Box<ResizeHandles>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_OrgChart")]
pub struct OrgChart {
    #[ooxml(attr = "val")]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_ChildMax")]
pub struct ChildMax {
    #[ooxml(attr = "val")]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_ChildPref")]
pub struct ChildPref {
    #[ooxml(attr = "val")]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_BulletEnabled")]
pub struct BulletEnabled {
    #[ooxml(attr = "val")]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Direction")]
pub struct Direction {
    #[ooxml(attr = "val")]
    pub val: Option<Direction2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Direction2, "dgm:ST_Direction", { Norm => "norm", Rev => "rev" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_HierBranchStyle")]
pub struct HierBranchStyle {
    #[ooxml(attr = "val")]
    pub val: Option<HierBranchStyle2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(HierBranchStyle2, "dgm:ST_HierBranchStyle", { L => "l", R => "r", Hang => "hang", Std => "std", Init => "init" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_AnimOne")]
pub struct AnimOne {
    #[ooxml(attr = "val")]
    pub val: Option<AnimOneStr>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(AnimOneStr, "dgm:ST_AnimOneStr", { None => "none", One => "one", Branch => "branch" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_AnimLvl")]
pub struct AnimLvl {
    #[ooxml(attr = "val")]
    pub val: Option<AnimLvlStr>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(AnimLvlStr, "dgm:ST_AnimLvlStr", { None => "none", Lvl => "lvl", Ctr => "ctr" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_ResizeHandles")]
pub struct ResizeHandles {
    #[ooxml(attr = "val")]
    pub val: Option<ResizeHandlesStr>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ResizeHandlesStr, "dgm:ST_ResizeHandlesStr", { Exact => "exact", Rel => "rel" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_CxnList")]
pub struct CxnList {
    #[ooxml(child = "dgm:cxn")]
    pub cxn: Vec<Cxn>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Cxn")]
pub struct Cxn {
    #[ooxml(attr = "modelId", required)]
    pub model_id: Option<String>,
    #[ooxml(attr = "type")]
    pub type_: Option<CxnType>,
    #[ooxml(attr = "srcId", required)]
    pub src_id: Option<String>,
    #[ooxml(attr = "destId", required)]
    pub dest_id: Option<String>,
    #[ooxml(attr = "srcOrd", required)]
    pub src_ord: Option<i64>,
    #[ooxml(attr = "destOrd", required)]
    pub dest_ord: Option<i64>,
    #[ooxml(attr = "parTransId")]
    pub par_trans_id: Option<String>,
    #[ooxml(attr = "sibTransId")]
    pub sib_trans_id: Option<String>,
    #[ooxml(attr = "presId")]
    pub pres_id: Option<String>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(CxnType, "dgm:ST_CxnType", { ParOf => "parOf", PresOf => "presOf", PresParOf => "presParOf", UnknownRelationship => "unknownRelationship" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_DiagramDefinition")]
pub struct DiagramDefinition {
    #[ooxml(attr = "uniqueId")]
    pub unique_id: Option<String>,
    #[ooxml(attr = "minVer")]
    pub min_ver: Option<String>,
    #[ooxml(attr = "defStyle")]
    pub def_style: Option<String>,
    #[ooxml(child = "dgm:title")]
    pub title: Vec<Name>,
    #[ooxml(child = "dgm:desc")]
    pub desc: Vec<Description>,
    #[ooxml(child = "dgm:catLst")]
    pub cat_lst: Option<Box<Categories>>,
    #[ooxml(child = "dgm:sampData")]
    pub samp_data: Option<Box<SampleData>>,
    #[ooxml(child = "dgm:styleData")]
    pub style_data: Option<Box<SampleData>>,
    #[ooxml(child = "dgm:clrData")]
    pub clr_data: Option<Box<SampleData>>,
    #[ooxml(child = "dgm:layoutNode", required)]
    pub layout_node: Option<Box<LayoutNode>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<DiagramDefinitionExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_Name")]
pub struct Name {
    #[ooxml(attr = "lang")]
    pub lang: Option<String>,
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
