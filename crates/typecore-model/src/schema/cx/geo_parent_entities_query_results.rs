//! Schema types `GeoParentEntitiesQueryResults` to `TickMarksType`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoParentEntitiesQueryResults")]
pub struct GeoParentEntitiesQueryResults {
    #[ooxml(child = "cx:geoParentEntitiesQueryResult")]
    pub geo_parent_entities_query_result: Vec<GeoParentEntitiesQueryResult>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoParentEntitiesQueryResult")]
pub struct GeoParentEntitiesQueryResult {
    #[ooxml(child = "cx:geoParentEntitiesQuery", required)]
    pub geo_parent_entities_query: Option<Box<GeoParentEntitiesQuery>>,
    #[ooxml(child = "cx:geoEntity")]
    pub geo_entity: Option<Box<GeoEntity>>,
    #[ooxml(child = "cx:geoParentEntity")]
    pub geo_parent_entity: Option<Box<GeoParentEntity>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoParentEntitiesQuery")]
pub struct GeoParentEntitiesQuery {
    #[ooxml(attr = "entityId", required)]
    pub entity_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoEntity")]
pub struct GeoEntity {
    #[ooxml(attr = "entityName", required)]
    pub entity_name: Option<String>,
    #[ooxml(attr = "entityType", required)]
    pub entity_type: Option<EntityType>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_GeoParentEntity")]
pub struct GeoParentEntity {
    #[ooxml(attr = "entityId", required)]
    pub entity_id: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum GeoCacheChoiceChoice {
    #[ooxml(child = "cx:binary", simple)]
    Binary(String),
    #[ooxml(child = "cx:clear")]
    Clear(Box<Clear>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Statistics")]
pub struct Statistics {
    #[ooxml(attr = "quartileMethod")]
    pub quartile_method: Option<QuartileMethod>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(QuartileMethod, "cx:ST_QuartileMethod", { Inclusive => "inclusive", Exclusive => "exclusive" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Subtotals")]
pub struct Subtotals {
    #[ooxml(child = "cx:idx")]
    pub idx: Vec<c::UnsignedInt>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Legend")]
pub struct Legend {
    #[ooxml(attr = "pos")]
    pub pos: Option<SidePos>,
    #[ooxml(attr = "align")]
    pub align: Option<PosAlign>,
    #[ooxml(attr = "overlay")]
    pub overlay: Option<bool>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "cx:offset")]
    pub offset: Option<Box<Offset>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ChartData")]
pub struct ChartData {
    #[ooxml(child = "cx:externalData")]
    pub external_data: Option<Box<ExternalData>>,
    #[ooxml(child = "cx:data", required)]
    pub data: Vec<Data>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ExternalData")]
pub struct ExternalData {
    #[ooxml(attr = "r:id", required)]
    pub r_id: Option<String>,
    #[ooxml(attr = "cx:autoUpdate")]
    pub auto_update: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Data")]
pub struct Data {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(choice, required)]
    pub choice: Vec<DataChoiceChoice>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_NumericDimension")]
pub struct NumericDimension {
    #[ooxml(attr = "type", required)]
    pub type_: Option<NumericDimensionType>,
    #[ooxml(child = "cx:f")]
    pub f: Option<Box<Formula>>,
    #[ooxml(child = "cx:nf")]
    pub nf: Option<Box<Formula>>,
    #[ooxml(child = "cx:lvl")]
    pub lvl: Vec<NumericLevel>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(NumericDimensionType, "cx:ST_NumericDimensionType", { Val => "val", X => "x", Y => "y", Size => "size", ColorVal => "colorVal" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_NumericLevel")]
pub struct NumericLevel {
    #[ooxml(attr = "ptCount", required)]
    pub pt_count: Option<i64>,
    #[ooxml(attr = "formatCode")]
    pub format_code: Option<String>,
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(child = "cx:pt")]
    pub pt: Vec<NumericValue>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_NumericValue")]
pub struct NumericValue {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(text)]
    pub text: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_StringDimension")]
pub struct StringDimension {
    #[ooxml(attr = "type", required)]
    pub type_: Option<StringDimensionType>,
    #[ooxml(child = "cx:f")]
    pub f: Option<Box<Formula>>,
    #[ooxml(child = "cx:nf")]
    pub nf: Option<Box<Formula>>,
    #[ooxml(child = "cx:lvl")]
    pub lvl: Vec<StringLevel>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(StringDimensionType, "cx:ST_StringDimensionType", { Cat => "cat", ColorStr => "colorStr", EntityId => "entityId" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_StringLevel")]
pub struct StringLevel {
    #[ooxml(attr = "ptCount", required)]
    pub pt_count: Option<i64>,
    #[ooxml(attr = "name")]
    pub name: Option<String>,
    #[ooxml(child = "cx:pt")]
    pub pt: Vec<StringValue>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_StringValue")]
pub struct StringValue {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(text)]
    pub text: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum DataChoiceChoice {
    #[ooxml(child = "cx:numDim")]
    NumDim(Box<NumericDimension>),
    #[ooxml(child = "cx:strDim")]
    StrDim(Box<StringDimension>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ChartSpace")]
pub struct ChartSpace {
    #[ooxml(attr = "version")]
    pub version: Option<String>,
    #[ooxml(attr = "featureList")]
    pub feature_list: Option<String>,
    #[ooxml(attr = "fallbackImg")]
    pub fallback_img: Option<String>,
    #[ooxml(child = "cx:chartData", required)]
    pub chart_data: Option<Box<ChartData>>,
    #[ooxml(child = "cx:chart", required)]
    pub chart: Option<Box<Chart>>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "cx:clrMapOvr")]
    pub clr_map_ovr: Option<Box<a::ColorMapping>>,
    #[ooxml(child = "cx:fmtOvrs")]
    pub fmt_ovrs: Option<Box<FormatOverrides>>,
    #[ooxml(child = "cx:printSettings")]
    pub print_settings: Option<Box<PrintSettings>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_FormatOverrides")]
pub struct FormatOverrides {
    #[ooxml(child = "cx:fmtOvr")]
    pub fmt_ovr: Vec<FormatOverride>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_FormatOverride")]
pub struct FormatOverride {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_PrintSettings")]
pub struct PrintSettings {
    #[ooxml(child = "cx:headerFooter")]
    pub header_footer: Option<Box<HeaderFooter>>,
    #[ooxml(child = "cx:pageMargins")]
    pub page_margins: Option<Box<PageMargins>>,
    #[ooxml(child = "cx:pageSetup")]
    pub page_setup: Option<Box<PageSetup>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_HeaderFooter")]
pub struct HeaderFooter {
    #[ooxml(attr = "alignWithMargins")]
    pub align_with_margins: Option<bool>,
    #[ooxml(attr = "differentOddEven")]
    pub different_odd_even: Option<bool>,
    #[ooxml(attr = "differentFirst")]
    pub different_first: Option<bool>,
    #[ooxml(child = "cx:oddHeader", simple)]
    pub odd_header: Option<String>,
    #[ooxml(child = "cx:oddFooter", simple)]
    pub odd_footer: Option<String>,
    #[ooxml(child = "cx:evenHeader", simple)]
    pub even_header: Option<String>,
    #[ooxml(child = "cx:evenFooter", simple)]
    pub even_footer: Option<String>,
    #[ooxml(child = "cx:firstHeader", simple)]
    pub first_header: Option<String>,
    #[ooxml(child = "cx:firstFooter", simple)]
    pub first_footer: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_PageMargins")]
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
#[ooxml(ct = "cx:CT_PageSetup")]
pub struct PageSetup {
    #[ooxml(attr = "paperSize")]
    pub paper_size: Option<i64>,
    #[ooxml(attr = "firstPageNumber")]
    pub first_page_number: Option<i64>,
    #[ooxml(attr = "orientation")]
    pub orientation: Option<PageOrientation>,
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
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(PageOrientation, "cx:ST_PageOrientation", { Default => "default", Portrait => "portrait", Landscape => "landscape" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Gridlines")]
pub struct Gridlines {
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_TickLabels")]
pub struct TickLabels {
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_TickMarks")]
pub struct TickMarks {
    #[ooxml(attr = "type")]
    pub type_: Option<TickMarksType>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TickMarksType, "cx:ST_TickMarksType", { In => "in", Out => "out", Cross => "cross", None => "none" });
