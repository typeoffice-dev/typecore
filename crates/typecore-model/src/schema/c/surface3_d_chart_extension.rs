//! Schema types `Surface3DChartExtension` to `CatAxExtension`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Surface3DChartExtension")]
pub struct Surface3DChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredSurfaceSeries")]
    pub filtered_surface_series: Option<Box<c15::FilteredSurfaceSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BubbleChart")]
pub struct BubbleChart {
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<BubbleSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:bubble3D")]
    pub bubble3_d: Option<Box<Boolean>>,
    #[ooxml(child = "c:bubbleScale")]
    pub bubble_scale: Option<Box<BubbleScale>>,
    #[ooxml(child = "c:showNegBubbles")]
    pub show_neg_bubbles: Option<Box<Boolean>>,
    #[ooxml(child = "c:sizeRepresents")]
    pub size_represents: Option<Box<SizeRepresents>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<BubbleChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BubbleScale")]
pub struct BubbleScale {
    #[ooxml(attr = "val")]
    pub val: Option<units::WholePercent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SizeRepresents")]
pub struct SizeRepresents {
    #[ooxml(attr = "val")]
    pub val: Option<SizeRepresents2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(SizeRepresents2, "c:ST_SizeRepresents", { Area => "area", W => "w" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BubbleChartExtensionList")]
pub struct BubbleChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<BubbleChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BubbleChartExtension")]
pub struct BubbleChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredBubbleSeries")]
    pub filtered_bubble_series: Option<Box<c15::FilteredBubbleSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum PlotAreaChoiceChoice {
    #[ooxml(child = "c:areaChart")]
    AreaChart(Box<AreaChart>),
    #[ooxml(child = "c:area3DChart")]
    Area3DChart(Box<Area3DChart>),
    #[ooxml(child = "c:lineChart")]
    LineChart(Box<LineChart>),
    #[ooxml(child = "c:line3DChart")]
    Line3DChart(Box<Line3DChart>),
    #[ooxml(child = "c:stockChart")]
    StockChart(Box<StockChart>),
    #[ooxml(child = "c:radarChart")]
    RadarChart(Box<RadarChart>),
    #[ooxml(child = "c:scatterChart")]
    ScatterChart(Box<ScatterChart>),
    #[ooxml(child = "c:pieChart")]
    PieChart(Box<PieChart>),
    #[ooxml(child = "c:pie3DChart")]
    Pie3DChart(Box<Pie3DChart>),
    #[ooxml(child = "c:doughnutChart")]
    DoughnutChart(Box<DoughnutChart>),
    #[ooxml(child = "c:barChart")]
    BarChart(Box<BarChart>),
    #[ooxml(child = "c:bar3DChart")]
    Bar3DChart(Box<Bar3DChart>),
    #[ooxml(child = "c:ofPieChart")]
    OfPieChart(Box<OfPieChart>),
    #[ooxml(child = "c:surfaceChart")]
    SurfaceChart(Box<SurfaceChart>),
    #[ooxml(child = "c:surface3DChart")]
    Surface3DChart(Box<Surface3DChart>),
    #[ooxml(child = "c:bubbleChart")]
    BubbleChart(Box<BubbleChart>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ValAx")]
pub struct ValAx {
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
    pub choice: Option<ValAxChoiceChoice>,
    #[ooxml(child = "c:crossBetween")]
    pub cross_between: Option<Box<CrossBetween>>,
    #[ooxml(child = "c:majorUnit")]
    pub major_unit: Option<Box<AxisUnit>>,
    #[ooxml(child = "c:minorUnit")]
    pub minor_unit: Option<Box<AxisUnit>>,
    #[ooxml(child = "c:dispUnits")]
    pub disp_units: Option<Box<DispUnits>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ValAxExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Scaling")]
pub struct Scaling {
    #[ooxml(child = "c:logBase")]
    pub log_base: Option<Box<LogBase>>,
    #[ooxml(child = "c:orientation")]
    pub orientation: Option<Box<Orientation>>,
    #[ooxml(child = "c:max")]
    pub max: Option<Box<Double>>,
    #[ooxml(child = "c:min")]
    pub min: Option<Box<Double>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LogBase")]
pub struct LogBase {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Orientation")]
pub struct Orientation {
    #[ooxml(attr = "val")]
    pub val: Option<Orientation2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Orientation2, "c:ST_Orientation", { MaxMin => "maxMin", MinMax => "minMax" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_AxPos")]
pub struct AxPos {
    #[ooxml(attr = "val", required)]
    pub val: Option<AxPos2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(AxPos2, "c:ST_AxPos", { B => "b", L => "l", R => "r", T => "t" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_TickMark")]
pub struct TickMark {
    #[ooxml(attr = "val")]
    pub val: Option<TickMark2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TickMark2, "c:ST_TickMark", { Cross => "cross", In => "in", None => "none", Out => "out" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_TickLblPos")]
pub struct TickLblPos {
    #[ooxml(attr = "val")]
    pub val: Option<TickLblPos2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TickLblPos2, "c:ST_TickLblPos", { High => "high", Low => "low", NextTo => "nextTo", None => "none" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Crosses")]
pub struct Crosses {
    #[ooxml(attr = "val", required)]
    pub val: Option<Crosses2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Crosses2, "c:ST_Crosses", { AutoZero => "autoZero", Max => "max", Min => "min" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ValAxChoiceChoice {
    #[ooxml(child = "c:crosses")]
    Crosses(Box<Crosses>),
    #[ooxml(child = "c:crossesAt")]
    CrossesAt(Box<Double>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_CrossBetween")]
pub struct CrossBetween {
    #[ooxml(attr = "val", required)]
    pub val: Option<CrossBetween2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(CrossBetween2, "c:ST_CrossBetween", { Between => "between", MidCat => "midCat" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_AxisUnit")]
pub struct AxisUnit {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::XsdDouble>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DispUnits")]
pub struct DispUnits {
    #[ooxml(choice, required)]
    pub choice: Option<DispUnitsChoiceChoice>,
    #[ooxml(child = "c:dispUnitsLbl")]
    pub disp_units_lbl: Option<Box<DispUnitsLbl>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BuiltInUnit")]
pub struct BuiltInUnit {
    #[ooxml(attr = "val")]
    pub val: Option<BuiltInUnit2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(BuiltInUnit2, "c:ST_BuiltInUnit", { Hundreds => "hundreds", Thousands => "thousands", TenThousands => "tenThousands", HundredThousands => "hundredThousands", Millions => "millions", TenMillions => "tenMillions", HundredMillions => "hundredMillions", Billions => "billions", Trillions => "trillions" });

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum DispUnitsChoiceChoice {
    #[ooxml(child = "c:custUnit")]
    CustUnit(Box<Double>),
    #[ooxml(child = "c:builtInUnit")]
    BuiltInUnit(Box<BuiltInUnit>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DispUnitsLbl")]
pub struct DispUnitsLbl {
    #[ooxml(child = "c:layout")]
    pub layout: Option<Box<Layout>>,
    #[ooxml(child = "c:tx")]
    pub tx: Option<Box<Tx>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ValAxExtensionList")]
pub struct ValAxExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<ValAxExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ValAxExtension")]
pub struct ValAxExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:numFmt")]
    pub num_fmt: Option<Box<NumFmt>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_CatAx")]
pub struct CatAx {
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
    pub choice: Option<CatAxChoiceChoice>,
    #[ooxml(child = "c:auto")]
    pub auto: Option<Box<Boolean>>,
    #[ooxml(child = "c:lblAlgn")]
    pub lbl_algn: Option<Box<LblAlgn>>,
    #[ooxml(child = "c:lblOffset")]
    pub lbl_offset: Option<Box<LblOffset>>,
    #[ooxml(child = "c:tickLblSkip")]
    pub tick_lbl_skip: Option<Box<Skip>>,
    #[ooxml(child = "c:tickMarkSkip")]
    pub tick_mark_skip: Option<Box<Skip>>,
    #[ooxml(child = "c:noMultiLvlLbl")]
    pub no_multi_lvl_lbl: Option<Box<Boolean>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<CatAxExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum CatAxChoiceChoice {
    #[ooxml(child = "c:crosses")]
    Crosses(Box<Crosses>),
    #[ooxml(child = "c:crossesAt")]
    CrossesAt(Box<Double>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LblAlgn")]
pub struct LblAlgn {
    #[ooxml(attr = "val", required)]
    pub val: Option<LblAlgn2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(LblAlgn2, "c:ST_LblAlgn", { Ctr => "ctr", L => "l", R => "r" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LblOffset")]
pub struct LblOffset {
    #[ooxml(attr = "val")]
    pub val: Option<units::WholePercent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Skip")]
pub struct Skip {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_CatAxExtensionList")]
pub struct CatAxExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<CatAxExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_CatAxExtension")]
pub struct CatAxExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:numFmt")]
    pub num_fmt: Option<Box<NumFmt>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
