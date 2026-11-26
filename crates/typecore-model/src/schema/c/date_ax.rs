//! Schema types `DateAx` to `ChartSpaceExtension`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DateAx")]
pub struct DateAx {
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:scaling", required)]
    pub scaling: Option<Box<Scaling>>,
    #[ooxml(child = "c:delete")]
    pub delete: Option<Box<Boolean>>,
    #[ooxml(child = "c:axPos", required)]
    pub ax_pos: Option<Box<AxPos>>,
    #[ooxml(child = "c:majorGridlines")]
    pub major_gridlines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:minorGridlines")]
    pub minor_gridlines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:title")]
    pub title: Option<Box<Title>>,
    #[ooxml(child = "c:numFmt")]
    pub num_fmt: Option<Box<NumFmt>>,
    #[ooxml(child = "c:majorTickMark")]
    pub major_tick_mark: Option<Box<TickMark>>,
    #[ooxml(child = "c:minorTickMark")]
    pub minor_tick_mark: Option<Box<TickMark>>,
    #[ooxml(child = "c:tickLblPos")]
    pub tick_lbl_pos: Option<Box<TickLblPos>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "c:crossAx", required)]
    pub cross_ax: Option<Box<UnsignedInt>>,
    #[ooxml(choice)]
    pub choice: Option<DateAxChoiceChoice>,
    #[ooxml(child = "c:auto")]
    pub auto: Option<Box<Boolean>>,
    #[ooxml(child = "c:lblOffset")]
    pub lbl_offset: Option<Box<LblOffset>>,
    #[ooxml(child = "c:baseTimeUnit")]
    pub base_time_unit: Option<Box<TimeUnit>>,
    #[ooxml(child = "c:majorUnit")]
    pub major_unit: Option<Box<AxisUnit>>,
    #[ooxml(child = "c:majorTimeUnit")]
    pub major_time_unit: Option<Box<TimeUnit>>,
    #[ooxml(child = "c:minorUnit")]
    pub minor_unit: Option<Box<AxisUnit>>,
    #[ooxml(child = "c:minorTimeUnit")]
    pub minor_time_unit: Option<Box<TimeUnit>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<DateAxExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum DateAxChoiceChoice {
    #[ooxml(child = "c:crosses")]
    Crosses(Box<Crosses>),
    #[ooxml(child = "c:crossesAt")]
    CrossesAt(Box<Double>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_TimeUnit")]
pub struct TimeUnit {
    #[ooxml(attr = "val")]
    pub val: Option<TimeUnit2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TimeUnit2, "c:ST_TimeUnit", { Days => "days", Months => "months", Years => "years" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DateAxExtensionList")]
pub struct DateAxExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<DateAxExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DateAxExtension")]
pub struct DateAxExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:numFmt")]
    pub num_fmt: Option<Box<NumFmt>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SerAx")]
pub struct SerAx {
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:scaling", required)]
    pub scaling: Option<Box<Scaling>>,
    #[ooxml(child = "c:delete")]
    pub delete: Option<Box<Boolean>>,
    #[ooxml(child = "c:axPos", required)]
    pub ax_pos: Option<Box<AxPos>>,
    #[ooxml(child = "c:majorGridlines")]
    pub major_gridlines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:minorGridlines")]
    pub minor_gridlines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:title")]
    pub title: Option<Box<Title>>,
    #[ooxml(child = "c:numFmt")]
    pub num_fmt: Option<Box<NumFmt>>,
    #[ooxml(child = "c:majorTickMark")]
    pub major_tick_mark: Option<Box<TickMark>>,
    #[ooxml(child = "c:minorTickMark")]
    pub minor_tick_mark: Option<Box<TickMark>>,
    #[ooxml(child = "c:tickLblPos")]
    pub tick_lbl_pos: Option<Box<TickLblPos>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "c:crossAx", required)]
    pub cross_ax: Option<Box<UnsignedInt>>,
    #[ooxml(choice)]
    pub choice: Option<SerAxChoiceChoice>,
    #[ooxml(child = "c:tickLblSkip")]
    pub tick_lbl_skip: Option<Box<Skip>>,
    #[ooxml(child = "c:tickMarkSkip")]
    pub tick_mark_skip: Option<Box<Skip>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<SerAxExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum SerAxChoiceChoice {
    #[ooxml(child = "c:crosses")]
    Crosses(Box<Crosses>),
    #[ooxml(child = "c:crossesAt")]
    CrossesAt(Box<Double>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SerAxExtensionList")]
pub struct SerAxExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<SerAxExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SerAxExtension")]
pub struct SerAxExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:numFmt")]
    pub num_fmt: Option<Box<NumFmt>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum PlotAreaChoice2Choice {
    #[ooxml(child = "c:valAx")]
    ValAx(Box<ValAx>),
    #[ooxml(child = "c:catAx")]
    CatAx(Box<CatAx>),
    #[ooxml(child = "c:dateAx")]
    DateAx(Box<DateAx>),
    #[ooxml(child = "c:serAx")]
    SerAx(Box<SerAx>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DTable")]
pub struct DTable {
    #[ooxml(child = "c:showHorzBorder")]
    pub show_horz_border: Option<Box<Boolean>>,
    #[ooxml(child = "c:showVertBorder")]
    pub show_vert_border: Option<Box<Boolean>>,
    #[ooxml(child = "c:showOutline")]
    pub show_outline: Option<Box<Boolean>>,
    #[ooxml(child = "c:showKeys")]
    pub show_keys: Option<Box<Boolean>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Legend")]
pub struct Legend {
    #[ooxml(child = "c:legendPos")]
    pub legend_pos: Option<Box<LegendPos>>,
    #[ooxml(child = "c:legendEntry")]
    pub legend_entry: Vec<LegendEntry>,
    #[ooxml(child = "c:layout")]
    pub layout: Option<Box<Layout>>,
    #[ooxml(child = "c:overlay")]
    pub overlay: Option<Box<Boolean>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LegendPos")]
pub struct LegendPos {
    #[ooxml(attr = "val")]
    pub val: Option<LegendPos2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(LegendPos2, "c:ST_LegendPos", { B => "b", Tr => "tr", L => "l", R => "r", T => "t" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LegendEntry")]
pub struct LegendEntry {
    #[ooxml(child = "c:idx", required)]
    pub idx: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:delete")]
    pub delete: Option<Box<Boolean>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DispBlanksAs")]
pub struct DispBlanksAs {
    #[ooxml(attr = "val")]
    pub val: Option<DispBlanksAs2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(DispBlanksAs2, "c:ST_DispBlanksAs", { Span => "span", Gap => "gap", Zero => "zero" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ChartExtensionList")]
pub struct ChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<Extension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ExternalData")]
pub struct ExternalData {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(child = "c:autoUpdate")]
    pub auto_update: Option<Box<Boolean>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PrintSettings")]
pub struct PrintSettings {
    #[ooxml(child = "c:headerFooter")]
    pub header_footer: Option<Box<HeaderFooter>>,
    #[ooxml(child = "c:pageMargins")]
    pub page_margins: Option<Box<PageMargins>>,
    #[ooxml(child = "c:pageSetup")]
    pub page_setup: Option<Box<PageSetup>>,
    #[ooxml(child = "c:legacyDrawingHF")]
    pub legacy_drawing_hf: Option<Box<RelId>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_HeaderFooter")]
pub struct HeaderFooter {
    #[ooxml(attr = "alignWithMargins")]
    pub align_with_margins: Option<bool>,
    #[ooxml(attr = "differentOddEven")]
    pub different_odd_even: Option<bool>,
    #[ooxml(attr = "differentFirst")]
    pub different_first: Option<bool>,
    #[ooxml(child = "c:oddHeader", simple)]
    pub odd_header: Option<String>,
    #[ooxml(child = "c:oddFooter", simple)]
    pub odd_footer: Option<String>,
    #[ooxml(child = "c:evenHeader", simple)]
    pub even_header: Option<String>,
    #[ooxml(child = "c:evenFooter", simple)]
    pub even_footer: Option<String>,
    #[ooxml(child = "c:firstHeader", simple)]
    pub first_header: Option<String>,
    #[ooxml(child = "c:firstFooter", simple)]
    pub first_footer: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PageMargins")]
pub struct PageMargins {
    #[ooxml(attr = "l", required)]
    pub l: Option<units::XsdDouble>,
    #[ooxml(attr = "r", required)]
    pub r: Option<units::XsdDouble>,
    #[ooxml(attr = "t", required)]
    pub t: Option<units::XsdDouble>,
    #[ooxml(attr = "b", required)]
    pub b: Option<units::XsdDouble>,
    #[ooxml(attr = "header", required)]
    pub header: Option<units::XsdDouble>,
    #[ooxml(attr = "footer", required)]
    pub footer: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PageSetup")]
pub struct PageSetup {
    #[ooxml(attr = "paperSize")]
    pub paper_size: Option<i64>,
    #[ooxml(attr = "firstPageNumber")]
    pub first_page_number: Option<i64>,
    #[ooxml(attr = "orientation")]
    pub orientation: Option<PageSetupOrientation>,
    #[ooxml(attr = "blackAndWhite")]
    pub black_and_white: Option<bool>,
    #[ooxml(attr = "draft")]
    pub draft: Option<bool>,
    #[ooxml(attr = "useFirstPageNumber")]
    pub use_first_page_number: Option<bool>,
    #[ooxml(attr = "horizontalDpi")]
    pub horizontal_dpi: Option<i64>,
    #[ooxml(attr = "verticalDpi")]
    pub vertical_dpi: Option<i64>,
    #[ooxml(attr = "copies")]
    pub copies: Option<i64>,
    #[ooxml(attr = "paperHeight")]
    pub paper_height: Option<String>,
    #[ooxml(attr = "paperWidth")]
    pub paper_width: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PageSetupOrientation, "c:ST_PageSetupOrientation", { Default => "default", Portrait => "portrait", Landscape => "landscape" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RelId")]
pub struct RelId {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ChartSpaceExtensionList")]
pub struct ChartSpaceExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<ChartSpaceExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ChartSpaceExtension")]
pub struct ChartSpaceExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c14:pivotOptions")]
    pub pivot_options: Option<Box<c14::PivotOptions>>,
    #[ooxml(child = "c14:sketchOptions")]
    pub sketch_options: Option<Box<c14::SketchOptions>>,
    #[ooxml(child = "c15:pivotSource")]
    pub pivot_source: Option<Box<PivotSource>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
