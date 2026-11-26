//! Schema types `ForEachChoiceChoice` to `TextAlignment`.

use super::*;

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ForEachChoiceChoice {
    #[ooxml(child = "dgm:alg")]
    Alg(Box<Algorithm>),
    #[ooxml(child = "dgm:shape")]
    Shape(Box<Shape>),
    #[ooxml(child = "dgm:presOf")]
    PresOf(Box<PresentationOf>),
    #[ooxml(child = "dgm:constrLst")]
    ConstrLst(Box<Constraints>),
    #[ooxml(child = "dgm:ruleLst")]
    RuleLst(Box<Rules>),
    #[ooxml(child = "dgm:forEach")]
    ForEach(Box<ForEach>),
    #[ooxml(child = "dgm:layoutNode")]
    LayoutNode(Box<LayoutNode>),
    #[ooxml(child = "dgm:choose")]
    Choose(Box<Choose>),
    #[ooxml(child = "dgm:extLst")]
    ExtLst(Box<a::OfficeArtExtensionList>),
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum LayoutNodeChoiceChoice {
    #[ooxml(child = "dgm:alg")]
    Alg(Box<Algorithm>),
    #[ooxml(child = "dgm:shape")]
    Shape(Box<Shape>),
    #[ooxml(child = "dgm:presOf")]
    PresOf(Box<PresentationOf>),
    #[ooxml(child = "dgm:constrLst")]
    ConstrLst(Box<Constraints>),
    #[ooxml(child = "dgm:ruleLst")]
    RuleLst(Box<Rules>),
    #[ooxml(child = "dgm:varLst")]
    VarLst(Box<LayoutVariablePropertySet>),
    #[ooxml(child = "dgm:forEach")]
    ForEach(Box<ForEach>),
    #[ooxml(child = "dgm:layoutNode")]
    LayoutNode(Box<LayoutNode>),
    #[ooxml(child = "dgm:choose")]
    Choose(Box<Choose>),
    #[ooxml(child = "dgm:extLst")]
    ExtLst(Box<a::OfficeArtExtensionList>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_DiagramDefinitionExtensionList")]
pub struct DiagramDefinitionExtensionList {
    #[ooxml(choice)]
    pub ext: Vec<DiagramDefinitionExtensionListChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

/// The XSD declares the list as `a:CT_OfficeArtExtensionList` of `a:ext`; the Open
/// XML SDK names its entries `dgm:ext`. Both are read.
#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum DiagramDefinitionExtensionListChoice {
    #[ooxml(child = "dgm:ext")]
    Ext(Box<DiagramDefinitionExtension>),
    #[ooxml(child = "a:ext")]
    OfficeArtExt(Box<a::OfficeArtExtension>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_DiagramDefinitionExtension")]
pub struct DiagramDefinitionExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "dgm1611:autoBuNodeInfoLst")]
    pub auto_bu_node_info_lst: Option<Box<dgm1611::NumberDiagramInfoList>>,
    #[ooxml(child = "dgm1612:lstStyle")]
    pub lst_style: Option<Box<a::TextListStyle>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_DiagramDefinitionHeader")]
pub struct DiagramDefinitionHeader {
    #[ooxml(attr = "uniqueId", required)]
    pub unique_id: Option<String>,
    #[ooxml(attr = "minVer")]
    pub min_ver: Option<String>,
    #[ooxml(attr = "defStyle")]
    pub def_style: Option<String>,
    #[ooxml(attr = "resId")]
    pub res_id: Option<i64>,
    #[ooxml(child = "dgm:title", required)]
    pub title: Vec<Name>,
    #[ooxml(child = "dgm:desc", required)]
    pub desc: Vec<Description>,
    #[ooxml(child = "dgm:catLst")]
    pub cat_lst: Option<Box<Categories>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_DiagramDefinitionHeaderLst")]
pub struct DiagramDefinitionHeaderLst {
    #[ooxml(child = "dgm:layoutDefHdr")]
    pub layout_def_hdr: Vec<DiagramDefinitionHeader>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_RelIds")]
pub struct RelIds {
    #[ooxml(attr = "r:dm", required)]
    pub r_dm: Option<String>,
    #[ooxml(attr = "r:lo", required)]
    pub r_lo: Option<String>,
    #[ooxml(attr = "r:qs", required)]
    pub r_qs: Option<String>,
    #[ooxml(attr = "r:cs", required)]
    pub r_cs: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_StyleDefinition")]
pub struct StyleDefinition {
    #[ooxml(attr = "uniqueId")]
    pub unique_id: Option<String>,
    #[ooxml(attr = "minVer")]
    pub min_ver: Option<String>,
    #[ooxml(child = "dgm:title")]
    pub title: Vec<SDName>,
    #[ooxml(child = "dgm:desc")]
    pub desc: Vec<SDDescription>,
    #[ooxml(child = "dgm:catLst")]
    pub cat_lst: Option<Box<SDCategories>>,
    #[ooxml(child = "dgm:scene3d")]
    pub scene3d: Option<Box<a::Scene3D>>,
    #[ooxml(child = "dgm:styleLbl", required)]
    pub style_lbl: Vec<StyleLabel>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_SDName")]
pub struct SDName {
    #[ooxml(attr = "lang")]
    pub lang: Option<String>,
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_SDDescription")]
pub struct SDDescription {
    #[ooxml(attr = "lang")]
    pub lang: Option<String>,
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_SDCategories")]
pub struct SDCategories {
    #[ooxml(child = "dgm:cat")]
    pub cat: Vec<SDCategory>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_SDCategory")]
pub struct SDCategory {
    #[ooxml(attr = "type", required)]
    pub type_: Option<String>,
    #[ooxml(attr = "pri", required)]
    pub pri: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_StyleLabel")]
pub struct StyleLabel {
    #[ooxml(attr = "name", required)]
    pub name: Option<String>,
    #[ooxml(child = "dgm:scene3d")]
    pub scene3d: Option<Box<a::Scene3D>>,
    #[ooxml(child = "dgm:sp3d")]
    pub sp3d: Option<Box<a::Shape3D>>,
    #[ooxml(child = "dgm:txPr")]
    pub tx_pr: Option<Box<TextProps>>,
    #[ooxml(child = "dgm:style")]
    pub style: Option<Box<a::ShapeStyle>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_TextProps")]
pub struct TextProps {
    #[ooxml(choice)]
    pub choice: Option<TextPropsChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextPropsChoiceChoice {
    #[ooxml(child = "a:sp3d")]
    Sp3d(Box<a::Shape3D>),
    #[ooxml(child = "a:flatTx")]
    FlatTx(Box<a::FlatText>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_StyleDefinitionHeader")]
pub struct StyleDefinitionHeader {
    #[ooxml(attr = "uniqueId", required)]
    pub unique_id: Option<String>,
    #[ooxml(attr = "minVer")]
    pub min_ver: Option<String>,
    #[ooxml(attr = "resId")]
    pub res_id: Option<i64>,
    #[ooxml(child = "dgm:title", required)]
    pub title: Vec<SDName>,
    #[ooxml(child = "dgm:desc", required)]
    pub desc: Vec<SDDescription>,
    #[ooxml(child = "dgm:catLst")]
    pub cat_lst: Option<Box<SDCategories>>,
    #[ooxml(child = "dgm:extLst")]
    pub ext_lst: Option<Box<a::OfficeArtExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "dgm:CT_StyleDefinitionHeaderLst")]
pub struct StyleDefinitionHeaderLst {
    #[ooxml(child = "dgm:styleDefHdr")]
    pub style_def_hdr: Vec<StyleDefinitionHeader>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(HorizontalAlignment, "dgm:ST_HorizontalAlignment", { L => "l", Ctr => "ctr", R => "r", None => "none" });

slideglance_ooxml::token_enum!(TextAlignment, "dgm:ST_TextAlignment", { L => "l", Ctr => "ctr", R => "r" });
