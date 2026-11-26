//! Schema types `Chart` to `RadarChart`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Chart")]
pub struct Chart {
    #[ooxml(child = "c:title")]
    pub title: Option<Box<Title>>,
    #[ooxml(child = "c:autoTitleDeleted")]
    pub auto_title_deleted: Option<Box<Boolean>>,
    #[ooxml(child = "c:pivotFmts")]
    pub pivot_fmts: Option<Box<PivotFmts>>,
    #[ooxml(child = "c:view3D")]
    pub view3_d: Option<Box<View3D>>,
    #[ooxml(child = "c:floor")]
    pub floor: Option<Box<Surface>>,
    #[ooxml(child = "c:sideWall")]
    pub side_wall: Option<Box<Surface>>,
    #[ooxml(child = "c:backWall")]
    pub back_wall: Option<Box<Surface>>,
    #[ooxml(child = "c:plotArea", required)]
    pub plot_area: Option<Box<PlotArea>>,
    #[ooxml(child = "c:legend")]
    pub legend: Option<Box<Legend>>,
    #[ooxml(child = "c:plotVisOnly")]
    pub plot_vis_only: Option<Box<Boolean>>,
    #[ooxml(child = "c:dispBlanksAs")]
    pub disp_blanks_as: Option<Box<DispBlanksAs>>,
    #[ooxml(child = "c:showDLblsOverMax")]
    pub show_d_lbls_over_max: Option<Box<Boolean>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Title")]
pub struct Title {
    #[ooxml(child = "c:tx")]
    pub tx: Option<Box<Tx>>,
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
#[ooxml(ct = "c:CT_PivotFmts")]
pub struct PivotFmts {
    #[ooxml(child = "c:pivotFmt")]
    pub pivot_fmt: Vec<PivotFmt>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PivotFmt")]
pub struct PivotFmt {
    #[ooxml(child = "c:idx", required)]
    pub idx: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "c:marker")]
    pub marker: Option<Box<Marker>>,
    #[ooxml(child = "c:dLbl")]
    pub d_lbl: Option<Box<DLbl>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_View3D")]
pub struct View3D {
    #[ooxml(child = "c:rotX")]
    pub rot_x: Option<Box<RotX>>,
    #[ooxml(child = "c:hPercent")]
    pub h_percent: Option<Box<HPercent>>,
    #[ooxml(child = "c:rotY")]
    pub rot_y: Option<Box<RotY>>,
    #[ooxml(child = "c:depthPercent")]
    pub depth_percent: Option<Box<DepthPercent>>,
    #[ooxml(child = "c:rAngAx")]
    pub r_ang_ax: Option<Box<Boolean>>,
    #[ooxml(child = "c:perspective")]
    pub perspective: Option<Box<Perspective>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RotX")]
pub struct RotX {
    #[ooxml(attr = "val")]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_HPercent")]
pub struct HPercent {
    #[ooxml(attr = "val")]
    pub val: Option<units::WholePercent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RotY")]
pub struct RotY {
    #[ooxml(attr = "val")]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DepthPercent")]
pub struct DepthPercent {
    #[ooxml(attr = "val")]
    pub val: Option<units::WholePercent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Perspective")]
pub struct Perspective {
    #[ooxml(attr = "val")]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Surface")]
pub struct Surface {
    /// `c:CT_Thickness` as the XSD declares it; the Open XML SDK gives a surface's
    /// thickness a type of its own whose value is not a whole percent.
    #[ooxml(child = "c:thickness")]
    pub thickness: Option<Box<Thickness>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "c:pictureOptions")]
    pub picture_options: Option<Box<PictureOptions>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PlotArea")]
pub struct PlotArea {
    #[ooxml(child = "c:layout")]
    pub layout: Option<Box<Layout>>,
    #[ooxml(choice, required)]
    pub choice: Vec<PlotAreaChoiceChoice>,
    #[ooxml(choice)]
    pub choice_2: Vec<PlotAreaChoice2Choice>,
    #[ooxml(child = "c:dTable")]
    pub d_table: Option<Box<DTable>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_AreaChart")]
pub struct AreaChart {
    #[ooxml(child = "c:grouping")]
    pub grouping: Option<Box<Grouping>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<AreaSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:dropLines")]
    pub drop_lines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<AreaChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Grouping")]
pub struct Grouping {
    #[ooxml(attr = "val")]
    pub val: Option<Grouping2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Grouping2, "c:ST_Grouping", { PercentStacked => "percentStacked", Standard => "standard", Stacked => "stacked" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_AreaChartExtensionList")]
pub struct AreaChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<AreaChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_AreaChartExtension")]
pub struct AreaChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredAreaSeries")]
    pub filtered_area_series: Option<Box<c15::FilteredAreaSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Area3DChart")]
pub struct Area3DChart {
    #[ooxml(child = "c:grouping")]
    pub grouping: Option<Box<Grouping>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<AreaSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:dropLines")]
    pub drop_lines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:gapDepth")]
    pub gap_depth: Option<Box<GapAmount>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<Area3DChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_GapAmount")]
pub struct GapAmount {
    #[ooxml(attr = "val")]
    pub val: Option<units::WholePercent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Area3DChartExtensionList")]
pub struct Area3DChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<Area3DChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Area3DChartExtension")]
pub struct Area3DChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredAreaSeries")]
    pub filtered_area_series: Option<Box<c15::FilteredAreaSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LineChart")]
pub struct LineChart {
    #[ooxml(child = "c:grouping", required)]
    pub grouping: Option<Box<Grouping>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<LineSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:dropLines")]
    pub drop_lines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:hiLowLines")]
    pub hi_low_lines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:upDownBars")]
    pub up_down_bars: Option<Box<UpDownBars>>,
    #[ooxml(child = "c:marker")]
    pub marker: Option<Box<Boolean>>,
    #[ooxml(child = "c:smooth")]
    pub smooth: Option<Box<Boolean>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<LineChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_UpDownBars")]
pub struct UpDownBars {
    #[ooxml(child = "c:gapWidth")]
    pub gap_width: Option<Box<GapAmount>>,
    #[ooxml(child = "c:upBars")]
    pub up_bars: Option<Box<UpDownBar>>,
    #[ooxml(child = "c:downBars")]
    pub down_bars: Option<Box<UpDownBar>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_UpDownBar")]
pub struct UpDownBar {
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LineChartExtensionList")]
pub struct LineChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<LineChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LineChartExtension")]
pub struct LineChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredLineSeries")]
    pub filtered_line_series: Option<Box<c15::FilteredLineSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Line3DChart")]
pub struct Line3DChart {
    #[ooxml(child = "c:grouping", required)]
    pub grouping: Option<Box<Grouping>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<LineSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:dropLines")]
    pub drop_lines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:gapDepth")]
    pub gap_depth: Option<Box<GapAmount>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<Line3DChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Line3DChartExtensionList")]
pub struct Line3DChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<Line3DChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Line3DChartExtension")]
pub struct Line3DChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredLineSeries")]
    pub filtered_line_series: Option<Box<c15::FilteredLineSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StockChart")]
pub struct StockChart {
    #[ooxml(child = "c:ser", required)]
    pub ser: Vec<LineSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:dropLines")]
    pub drop_lines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:hiLowLines")]
    pub hi_low_lines: Option<Box<ChartLines>>,
    #[ooxml(child = "c:upDownBars")]
    pub up_down_bars: Option<Box<UpDownBars>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<StockChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StockChartExtensionList")]
pub struct StockChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<StockChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_StockChartExtension")]
pub struct StockChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredLineSeries")]
    pub filtered_line_series: Option<Box<c15::FilteredLineSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RadarChart")]
pub struct RadarChart {
    #[ooxml(child = "c:radarStyle", required)]
    pub radar_style: Option<Box<RadarStyle>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<RadarSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<RadarChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
