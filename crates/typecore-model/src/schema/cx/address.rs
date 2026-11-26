//! Schema types `Address` to `DataPoint`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Address")]
pub struct Address {
    #[ooxml(attr = "address1")]
    pub address1: Option<String>,
    #[ooxml(attr = "countryRegion")]
    pub country_region: Option<String>,
    #[ooxml(attr = "adminDistrict1")]
    pub admin_district1: Option<String>,
    #[ooxml(attr = "adminDistrict2")]
    pub admin_district2: Option<String>,
    #[ooxml(attr = "postalCode")]
    pub postal_code: Option<String>,
    #[ooxml(attr = "locality")]
    pub locality: Option<String>,
    #[ooxml(attr = "isoCountryCode")]
    pub iso_country_code: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Aggregation")]
pub struct Aggregation {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Axis")]
pub struct Axis {
    #[ooxml(attr = "id", required)]
    pub id: Option<i64>,
    #[ooxml(attr = "hidden")]
    pub hidden: Option<bool>,
    #[ooxml(choice, required)]
    pub choice: Option<AxisChoiceChoice>,
    #[ooxml(child = "cx:title")]
    pub title: Option<Box<AxisTitle>>,
    #[ooxml(child = "cx:units")]
    pub units: Option<Box<AxisUnits>>,
    #[ooxml(child = "cx:majorGridlines")]
    pub major_gridlines: Option<Box<Gridlines>>,
    #[ooxml(child = "cx:minorGridlines")]
    pub minor_gridlines: Option<Box<Gridlines>>,
    #[ooxml(child = "cx:majorTickMarks")]
    pub major_tick_marks: Option<Box<TickMarks>>,
    #[ooxml(child = "cx:minorTickMarks")]
    pub minor_tick_marks: Option<Box<TickMarks>>,
    #[ooxml(child = "cx:tickLabels")]
    pub tick_labels: Option<Box<TickLabels>>,
    #[ooxml(child = "cx:numFmt")]
    pub num_fmt: Option<Box<NumberFormat>>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_CategoryAxisScaling")]
pub struct CategoryAxisScaling {
    #[ooxml(attr = "gapWidth")]
    pub gap_width: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ValueAxisScaling")]
pub struct ValueAxisScaling {
    #[ooxml(attr = "max")]
    pub max: Option<String>,
    #[ooxml(attr = "min")]
    pub min: Option<String>,
    #[ooxml(attr = "majorUnit")]
    pub major_unit: Option<String>,
    #[ooxml(attr = "minorUnit")]
    pub minor_unit: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum AxisChoiceChoice {
    #[ooxml(child = "cx:catScaling")]
    CatScaling(Box<CategoryAxisScaling>),
    #[ooxml(child = "cx:valScaling")]
    ValScaling(Box<ValueAxisScaling>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_AxisTitle")]
pub struct AxisTitle {
    #[ooxml(child = "cx:tx")]
    pub tx: Option<Box<Text>>,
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
#[ooxml(ct = "cx:CT_Text")]
pub struct Text {
    #[ooxml(choice, required)]
    pub choice: Option<TextChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_TextData")]
pub struct TextData {
    #[ooxml(child = "cx:f")]
    pub f: Option<Box<Formula>>,
    #[ooxml(child = "cx:v", simple)]
    pub v: Vec<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Formula")]
pub struct Formula {
    #[ooxml(attr = "dir")]
    pub dir: Option<FormulaDirection>,
    #[ooxml(text)]
    pub text: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(FormulaDirection, "cx:ST_FormulaDirection", { Col => "col", Row => "row" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum TextChoiceChoice {
    #[ooxml(child = "cx:txData")]
    TxData(Box<TextData>),
    #[ooxml(child = "cx:rich")]
    Rich(Box<a::TextBody>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Offset")]
pub struct Offset {
    #[ooxml(attr = "top", required)]
    pub top: Option<units::XsdDouble>,
    #[ooxml(attr = "left", required)]
    pub left: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ExtensionList")]
pub struct ExtensionList {
    #[ooxml(child = "cx:ext")]
    pub ext: Vec<Extension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Extension")]
pub struct Extension {
    #[ooxml(attr = "uri")]
    pub uri: Option<String>,
    #[ooxml(choice)]
    pub content: Vec<ExtensionContentChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_AxisUnits")]
pub struct AxisUnits {
    #[ooxml(attr = "unit")]
    pub unit: Option<AxisUnit>,
    #[ooxml(child = "cx:unitsLabel")]
    pub units_label: Option<Box<AxisUnitsLabel>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(AxisUnit, "cx:ST_AxisUnit", { Hundreds => "hundreds", Thousands => "thousands", TenThousands => "tenThousands", HundredThousands => "hundredThousands", Millions => "millions", TenMillions => "tenMillions", HundredMillions => "hundredMillions", Billions => "billions", Trillions => "trillions", Percentage => "percentage" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_AxisUnitsLabel")]
pub struct AxisUnitsLabel {
    #[ooxml(child = "cx:tx")]
    pub tx: Option<Box<Text>>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Binning")]
pub struct Binning {
    #[ooxml(attr = "intervalClosed")]
    pub interval_closed: Option<IntervalClosedSide>,
    #[ooxml(attr = "underflow")]
    pub underflow: Option<String>,
    #[ooxml(attr = "overflow")]
    pub overflow: Option<String>,
    #[ooxml(choice)]
    pub choice: Option<BinningChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(IntervalClosedSide, "cx:ST_IntervalClosedSide", { L => "l", R => "r" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum BinningChoiceChoice {
    #[ooxml(child = "cx:binSize", simple, value_attr = "val")]
    BinSize(units::XsdDouble),
    #[ooxml(child = "cx:binCount", simple, value_attr = "val")]
    BinCount(i64),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Chart")]
pub struct Chart {
    #[ooxml(child = "cx:title")]
    pub title: Option<Box<ChartTitle>>,
    #[ooxml(child = "cx:plotArea", required)]
    pub plot_area: Option<Box<PlotArea>>,
    #[ooxml(child = "cx:legend")]
    pub legend: Option<Box<Legend>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ChartTitle")]
pub struct ChartTitle {
    #[ooxml(attr = "pos")]
    pub pos: Option<SidePos>,
    #[ooxml(attr = "align")]
    pub align: Option<PosAlign>,
    #[ooxml(attr = "overlay")]
    pub overlay: Option<bool>,
    #[ooxml(child = "cx:tx")]
    pub tx: Option<Box<Text>>,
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

slideglance_ooxml::token_enum!(SidePos, "cx:ST_SidePos", { L => "l", T => "t", R => "r", B => "b" });

slideglance_ooxml::token_enum!(PosAlign, "cx:ST_PosAlign", { Min => "min", Ctr => "ctr", Max => "max" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_PlotArea")]
pub struct PlotArea {
    #[ooxml(child = "cx:plotAreaRegion", required)]
    pub plot_area_region: Option<Box<PlotAreaRegion>>,
    #[ooxml(child = "cx:axis")]
    pub axis: Vec<Axis>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_PlotAreaRegion")]
pub struct PlotAreaRegion {
    #[ooxml(child = "cx:plotSurface")]
    pub plot_surface: Option<Box<PlotSurface>>,
    #[ooxml(child = "cx:series")]
    pub series: Vec<Series>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_PlotSurface")]
pub struct PlotSurface {
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_Series")]
pub struct Series {
    #[ooxml(attr = "layoutId", required)]
    pub layout_id: Option<SeriesLayout>,
    #[ooxml(attr = "hidden")]
    pub hidden: Option<bool>,
    #[ooxml(attr = "ownerIdx")]
    pub owner_idx: Option<i64>,
    #[ooxml(attr = "uniqueId")]
    pub unique_id: Option<String>,
    #[ooxml(attr = "formatIdx")]
    pub format_idx: Option<i64>,
    #[ooxml(child = "cx:tx")]
    pub tx: Option<Box<Text>>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:valueColors")]
    pub value_colors: Option<Box<ValueColors>>,
    #[ooxml(child = "cx:valueColorPositions")]
    pub value_color_positions: Option<Box<ValueColorPositions>>,
    #[ooxml(child = "cx:dataPt")]
    pub data_pt: Vec<DataPoint>,
    #[ooxml(child = "cx:dataLabels")]
    pub data_labels: Option<Box<DataLabels>>,
    #[ooxml(child = "cx:dataId")]
    pub data_id: Option<Box<DataId>>,
    #[ooxml(child = "cx:layoutPr")]
    pub layout_pr: Option<Box<SeriesLayoutProperties>>,
    #[ooxml(child = "cx:axisId", simple, value_attr = "val")]
    pub axis_id: Vec<String>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(SeriesLayout, "cx:ST_SeriesLayout", { BoxWhisker => "boxWhisker", ClusteredColumn => "clusteredColumn", Funnel => "funnel", ParetoLine => "paretoLine", RegionMap => "regionMap", Sunburst => "sunburst", Treemap => "treemap", Waterfall => "waterfall" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ValueColors")]
pub struct ValueColors {
    #[ooxml(child = "cx:minColor")]
    pub min_color: Option<Box<a::SolidColorFillProperties>>,
    #[ooxml(child = "cx:midColor")]
    pub mid_color: Option<Box<a::SolidColorFillProperties>>,
    #[ooxml(child = "cx:maxColor")]
    pub max_color: Option<Box<a::SolidColorFillProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ValueColorPositions")]
pub struct ValueColorPositions {
    #[ooxml(attr = "count")]
    pub count: Option<i64>,
    #[ooxml(child = "cx:min")]
    pub min: Option<Box<ValueColorEndPosition>>,
    #[ooxml(child = "cx:mid")]
    pub mid: Option<Box<ValueColorMiddlePosition>>,
    #[ooxml(child = "cx:max")]
    pub max: Option<Box<ValueColorEndPosition>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ValueColorEndPosition")]
pub struct ValueColorEndPosition {
    #[ooxml(choice, required)]
    pub choice: Option<ValueColorEndPositionChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ExtremeValueColorPosition")]
pub struct ExtremeValueColorPosition {
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_NumberColorPosition")]
pub struct NumberColorPosition {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_PercentageColorPosition")]
pub struct PercentageColorPosition {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ValueColorEndPositionChoiceChoice {
    #[ooxml(child = "cx:extremeValue")]
    ExtremeValue(Box<ExtremeValueColorPosition>),
    #[ooxml(child = "cx:number")]
    Number(Box<NumberColorPosition>),
    #[ooxml(child = "cx:percent")]
    Percent(Box<PercentageColorPosition>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_ValueColorMiddlePosition")]
pub struct ValueColorMiddlePosition {
    #[ooxml(choice, required)]
    pub choice: Option<ValueColorMiddlePositionChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ValueColorMiddlePositionChoiceChoice {
    #[ooxml(child = "cx:number")]
    Number(Box<NumberColorPosition>),
    #[ooxml(child = "cx:percent")]
    Percent(Box<PercentageColorPosition>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "cx:CT_DataPoint")]
pub struct DataPoint {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(child = "cx:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "cx:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
