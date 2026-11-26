//! Schema types `LineSer` to `TxChoiceChoice`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LineSer")]
pub struct LineSer {
    #[ooxml(child = "c:idx", required)]
    pub idx: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:order", required)]
    pub order: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:tx")]
    pub tx: Option<Box<SerTx>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:marker")]
    pub marker: Option<Box<Marker>>,
    #[ooxml(child = "c:pictureOptions")]
    pub picture_options: Option<Box<PictureOptions>>,
    #[ooxml(child = "c:dPt")]
    pub d_pt: Vec<DPt>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:trendline")]
    pub trendline: Vec<Trendline>,
    #[ooxml(child = "c:errBars")]
    pub err_bars: Option<Box<ErrBars>>,
    #[ooxml(child = "c:cat")]
    pub cat: Option<Box<AxDataSource>>,
    #[ooxml(child = "c:val")]
    pub val: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:smooth")]
    pub smooth: Option<Box<Boolean>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<LineSerExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_UnsignedInt")]
pub struct UnsignedInt {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SerTx")]
pub struct SerTx {
    #[ooxml(choice, required)]
    pub choice: Option<SerTxChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StrRef")]
pub struct StrRef {
    #[ooxml(child = "c:f", simple, required)]
    pub f: Option<String>,
    #[ooxml(child = "c:strCache")]
    pub str_cache: Option<Box<StrData>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<StrRefExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StrData")]
pub struct StrData {
    #[ooxml(child = "c:ptCount")]
    pub pt_count: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:pt")]
    pub pt: Vec<StrVal>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<StrDataExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StrVal")]
pub struct StrVal {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(child = "c:v", simple, required)]
    pub v: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StrDataExtensionList")]
pub struct StrDataExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<StrDataExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StrDataExtension")]
pub struct StrDataExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:autoCat")]
    pub auto_cat: Option<Box<Boolean>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Boolean")]
pub struct Boolean {
    #[ooxml(attr = "val")]
    pub val: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StrRefExtensionList")]
pub struct StrRefExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<StrRefExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StrRefExtension")]
pub struct StrRefExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:fullRef")]
    pub full_ref: Option<Box<c15::FullRef>>,
    #[ooxml(child = "c15:levelRef")]
    pub level_ref: Option<Box<c15::LevelRef>>,
    #[ooxml(child = "c15:formulaRef")]
    pub formula_ref: Option<Box<c15::FormulaRef>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SerTxChoiceChoice {
    #[ooxml(child = "c:strRef")]
    StrRef(Box<StrRef>),
    #[ooxml(child = "c:v", simple)]
    V(String),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Marker")]
pub struct Marker {
    #[ooxml(child = "c:symbol")]
    pub symbol: Option<Box<MarkerStyle>>,
    #[ooxml(child = "c:size")]
    pub size: Option<Box<MarkerSize>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_MarkerStyle")]
pub struct MarkerStyle {
    #[ooxml(attr = "val", required)]
    pub val: Option<MarkerStyle2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(MarkerStyle2, "c:ST_MarkerStyle", { Circle => "circle", Dash => "dash", Diamond => "diamond", Dot => "dot", None => "none", Picture => "picture", Plus => "plus", Square => "square", Star => "star", Triangle => "triangle", X => "x", Auto => "auto" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_MarkerSize")]
pub struct MarkerSize {
    #[ooxml(attr = "val")]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ExtensionList")]
pub struct ExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<Extension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Extension")]
pub struct Extension {
    #[ooxml(attr = "uri")]
    pub uri: Option<String>,
    #[ooxml(choice)]
    pub content: Vec<ExtensionContentChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PieSer")]
pub struct PieSer {
    #[ooxml(child = "c:idx", required)]
    pub idx: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:order", required)]
    pub order: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:tx")]
    pub tx: Option<Box<SerTx>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:pictureOptions")]
    pub picture_options: Option<Box<PictureOptions>>,
    #[ooxml(child = "c:explosion")]
    pub explosion: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:dPt")]
    pub d_pt: Vec<DPt>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:cat")]
    pub cat: Option<Box<AxDataSource>>,
    #[ooxml(child = "c:val")]
    pub val: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<PieSerExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PictureOptions")]
pub struct PictureOptions {
    #[ooxml(child = "c:applyToFront")]
    pub apply_to_front: Option<Box<Boolean>>,
    #[ooxml(child = "c:applyToSides")]
    pub apply_to_sides: Option<Box<Boolean>>,
    #[ooxml(child = "c:applyToEnd")]
    pub apply_to_end: Option<Box<Boolean>>,
    #[ooxml(child = "c:pictureFormat")]
    pub picture_format: Option<Box<PictureFormat>>,
    #[ooxml(child = "c:pictureStackUnit")]
    pub picture_stack_unit: Option<Box<PictureStackUnit>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PictureFormat")]
pub struct PictureFormat {
    #[ooxml(attr = "val", required)]
    pub val: Option<PictureFormat2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PictureFormat2, "c:ST_PictureFormat", { Stretch => "stretch", Stack => "stack", StackScale => "stackScale" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PictureStackUnit")]
pub struct PictureStackUnit {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DPt")]
pub struct DPt {
    #[ooxml(child = "c:idx", required)]
    pub idx: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:invertIfNegative")]
    pub invert_if_negative: Option<Box<Boolean>>,
    #[ooxml(child = "c:marker")]
    pub marker: Option<Box<Marker>>,
    #[ooxml(child = "c:bubble3D")]
    pub bubble3_d: Option<Box<Boolean>>,
    #[ooxml(child = "c:explosion")]
    pub explosion: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:pictureOptions")]
    pub picture_options: Option<Box<PictureOptions>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DLbls")]
pub struct DLbls {
    #[ooxml(child = "c:dLbl")]
    pub d_lbl: Vec<DLbl>,
    #[ooxml(child = "c:delete")]
    pub delete: Option<Box<Boolean>>,
    #[ooxml(child = "c:numFmt")]
    pub num_fmt: Option<Box<NumFmt>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "c:dLblPos")]
    pub d_lbl_pos: Option<Box<DLblPos>>,
    #[ooxml(child = "c:showLegendKey")]
    pub show_legend_key: Option<Box<Boolean>>,
    #[ooxml(child = "c:showVal")]
    pub show_val: Option<Box<Boolean>>,
    #[ooxml(child = "c:showCatName")]
    pub show_cat_name: Option<Box<Boolean>>,
    #[ooxml(child = "c:showSerName")]
    pub show_ser_name: Option<Box<Boolean>>,
    #[ooxml(child = "c:showPercent")]
    pub show_percent: Option<Box<Boolean>>,
    #[ooxml(child = "c:showBubbleSize")]
    pub show_bubble_size: Option<Box<Boolean>>,
    #[ooxml(child = "c:separator", simple)]
    pub separator: Option<String>,
    #[ooxml(child = "c:showLeaderLines")]
    pub show_leader_lines: Option<Box<Boolean>>,
    #[ooxml(child = "c:leaderLines")]
    pub leader_lines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<DLblsExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DLbl")]
pub struct DLbl {
    #[ooxml(child = "c:idx", required)]
    pub idx: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:delete")]
    pub delete: Option<Box<Boolean>>,
    #[ooxml(child = "c:layout")]
    pub layout: Option<Box<Layout>>,
    #[ooxml(child = "c:tx")]
    pub tx: Option<Box<Tx>>,
    #[ooxml(child = "c:numFmt")]
    pub num_fmt: Option<Box<NumFmt>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "c:dLblPos")]
    pub d_lbl_pos: Option<Box<DLblPos>>,
    #[ooxml(child = "c:showLegendKey")]
    pub show_legend_key: Option<Box<Boolean>>,
    #[ooxml(child = "c:showVal")]
    pub show_val: Option<Box<Boolean>>,
    #[ooxml(child = "c:showCatName")]
    pub show_cat_name: Option<Box<Boolean>>,
    #[ooxml(child = "c:showSerName")]
    pub show_ser_name: Option<Box<Boolean>>,
    #[ooxml(child = "c:showPercent")]
    pub show_percent: Option<Box<Boolean>>,
    #[ooxml(child = "c:showBubbleSize")]
    pub show_bubble_size: Option<Box<Boolean>>,
    #[ooxml(child = "c:separator", simple)]
    pub separator: Option<String>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<DLblExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Layout")]
pub struct Layout {
    #[ooxml(child = "c:manualLayout")]
    pub manual_layout: Option<Box<ManualLayout>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ManualLayout")]
pub struct ManualLayout {
    #[ooxml(child = "c:layoutTarget")]
    pub layout_target: Option<Box<LayoutTarget>>,
    #[ooxml(child = "c:xMode")]
    pub x_mode: Option<Box<LayoutMode>>,
    #[ooxml(child = "c:yMode")]
    pub y_mode: Option<Box<LayoutMode>>,
    #[ooxml(child = "c:wMode")]
    pub w_mode: Option<Box<LayoutMode>>,
    #[ooxml(child = "c:hMode")]
    pub h_mode: Option<Box<LayoutMode>>,
    #[ooxml(child = "c:x")]
    pub x: Option<Box<Double>>,
    #[ooxml(child = "c:y")]
    pub y: Option<Box<Double>>,
    #[ooxml(child = "c:w")]
    pub w: Option<Box<Double>>,
    #[ooxml(child = "c:h")]
    pub h: Option<Box<Double>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LayoutTarget")]
pub struct LayoutTarget {
    #[ooxml(attr = "val")]
    pub val: Option<LayoutTarget2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(LayoutTarget2, "c:ST_LayoutTarget", { Inner => "inner", Outer => "outer" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LayoutMode")]
pub struct LayoutMode {
    #[ooxml(attr = "val")]
    pub val: Option<LayoutMode2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(LayoutMode2, "c:ST_LayoutMode", { Edge => "edge", Factor => "factor" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Double")]
pub struct Double {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Tx")]
pub struct Tx {
    #[ooxml(choice, required)]
    pub choice: Option<TxChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TxChoiceChoice {
    #[ooxml(child = "c:strRef")]
    StrRef(Box<StrRef>),
    #[ooxml(child = "c:rich")]
    Rich(Box<a::TextBody>),
    #[ooxml(child = "c:strLit")]
    StrLit(Box<StrData>),
}
