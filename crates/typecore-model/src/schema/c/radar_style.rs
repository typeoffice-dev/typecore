//! Schema types `RadarStyle` to `Surface3DChartExtensionList`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RadarStyle")]
pub struct RadarStyle {
    #[ooxml(attr = "val", required)]
    pub val: Option<RadarStyle2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(RadarStyle2, "c:ST_RadarStyle", { Standard => "standard", Marker => "marker", Filled => "filled" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RadarChartExtensionList")]
pub struct RadarChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<RadarChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RadarChartExtension")]
pub struct RadarChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredRadarSeries")]
    pub filtered_radar_series: Option<Box<c15::FilteredRadarSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ScatterChart")]
pub struct ScatterChart {
    #[ooxml(child = "c:scatterStyle", required)]
    pub scatter_style: Option<Box<ScatterStyle>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<ScatterSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ScatterChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ScatterStyle")]
pub struct ScatterStyle {
    #[ooxml(attr = "val")]
    pub val: Option<ScatterStyle2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ScatterStyle2, "c:ST_ScatterStyle", { None => "none", Line => "line", LineMarker => "lineMarker", Marker => "marker", Smooth => "smooth", SmoothMarker => "smoothMarker" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ScatterChartExtensionList")]
pub struct ScatterChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<ScatterChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ScatterChartExtension")]
pub struct ScatterChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredScatterSeries")]
    pub filtered_scatter_series: Option<Box<c15::FilteredScatterSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PieChart")]
pub struct PieChart {
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<PieSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:firstSliceAng")]
    pub first_slice_ang: Option<Box<FirstSliceAng>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<PieChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_FirstSliceAng")]
pub struct FirstSliceAng {
    #[ooxml(attr = "val")]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PieChartExtensionList")]
pub struct PieChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<PieChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PieChartExtension")]
pub struct PieChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredPieSeries")]
    pub filtered_pie_series: Option<Box<c15::FilteredPieSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Pie3DChart")]
pub struct Pie3DChart {
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<PieSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<Pie3DChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Pie3DChartExtensionList")]
pub struct Pie3DChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<Pie3DChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Pie3DChartExtension")]
pub struct Pie3DChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredPieSeries")]
    pub filtered_pie_series: Option<Box<c15::FilteredPieSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DoughnutChart")]
pub struct DoughnutChart {
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<PieSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:firstSliceAng")]
    pub first_slice_ang: Option<Box<FirstSliceAng>>,
    #[ooxml(child = "c:holeSize", required)]
    pub hole_size: Option<Box<HoleSize>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_HoleSize")]
pub struct HoleSize {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::WholePercent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BarChart")]
pub struct BarChart {
    #[ooxml(child = "c:barDir", required)]
    pub bar_dir: Option<Box<BarDir>>,
    #[ooxml(child = "c:grouping")]
    pub grouping: Option<Box<BarGrouping>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<BarSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:gapWidth")]
    pub gap_width: Option<Box<GapAmount>>,
    #[ooxml(child = "c:overlap")]
    pub overlap: Option<Box<Overlap>>,
    #[ooxml(child = "c:serLines")]
    pub ser_lines: Vec<ChartLines>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<BarChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BarDir")]
pub struct BarDir {
    #[ooxml(attr = "val", required)]
    pub val: Option<BarDir2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(BarDir2, "c:ST_BarDir", { Bar => "bar", Col => "col" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BarGrouping")]
pub struct BarGrouping {
    #[ooxml(attr = "val")]
    pub val: Option<BarGrouping2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(BarGrouping2, "c:ST_BarGrouping", { PercentStacked => "percentStacked", Clustered => "clustered", Standard => "standard", Stacked => "stacked" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Overlap")]
pub struct Overlap {
    #[ooxml(attr = "val")]
    pub val: Option<units::WholePercent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BarChartExtensionList")]
pub struct BarChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<BarChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BarChartExtension")]
pub struct BarChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredBarSeries")]
    pub filtered_bar_series: Option<Box<c15::FilteredBarSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Bar3DChart")]
pub struct Bar3DChart {
    #[ooxml(child = "c:barDir", required)]
    pub bar_dir: Option<Box<BarDir>>,
    #[ooxml(child = "c:grouping")]
    pub grouping: Option<Box<BarGrouping>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<BarSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:gapWidth")]
    pub gap_width: Option<Box<GapAmount>>,
    #[ooxml(child = "c:gapDepth")]
    pub gap_depth: Option<Box<GapAmount>>,
    #[ooxml(child = "c:shape")]
    pub shape: Option<Box<Shape>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<Bar3DChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Bar3DChartExtensionList")]
pub struct Bar3DChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<Bar3DChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Bar3DChartExtension")]
pub struct Bar3DChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredBarSeries")]
    pub filtered_bar_series: Option<Box<c15::FilteredBarSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_OfPieChart")]
pub struct OfPieChart {
    #[ooxml(child = "c:ofPieType", required)]
    pub of_pie_type: Option<Box<OfPieType>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<PieSer>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:gapWidth")]
    pub gap_width: Option<Box<GapAmount>>,
    #[ooxml(child = "c:splitType")]
    pub split_type: Option<Box<SplitType>>,
    #[ooxml(child = "c:splitPos")]
    pub split_pos: Option<Box<Double>>,
    #[ooxml(child = "c:custSplit")]
    pub cust_split: Option<Box<CustSplit>>,
    #[ooxml(child = "c:secondPieSize")]
    pub second_pie_size: Option<Box<SecondPieSize>>,
    #[ooxml(child = "c:serLines")]
    pub ser_lines: Vec<ChartLines>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_OfPieType")]
pub struct OfPieType {
    #[ooxml(attr = "val", required)]
    pub val: Option<OfPieType2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(OfPieType2, "c:ST_OfPieType", { Pie => "pie", Bar => "bar" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SplitType")]
pub struct SplitType {
    #[ooxml(attr = "val", required)]
    pub val: Option<SplitType2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(SplitType2, "c:ST_SplitType", { Auto => "auto", Cust => "cust", Percent => "percent", Pos => "pos", Val => "val" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_CustSplit")]
pub struct CustSplit {
    #[ooxml(child = "c:secondPiePt")]
    pub second_pie_pt: Vec<UnsignedInt>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SecondPieSize")]
pub struct SecondPieSize {
    #[ooxml(attr = "val")]
    pub val: Option<units::WholePercent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SurfaceChart")]
pub struct SurfaceChart {
    #[ooxml(child = "c:wireframe")]
    pub wireframe: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<SurfaceSer>,
    #[ooxml(child = "c:bandFmts")]
    pub band_fmts: Option<Box<BandFmts>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<SurfaceChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BandFmts")]
pub struct BandFmts {
    #[ooxml(child = "c:bandFmt")]
    pub band_fmt: Vec<BandFmt>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BandFmt")]
pub struct BandFmt {
    #[ooxml(child = "c:idx", required)]
    pub idx: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SurfaceChartExtensionList")]
pub struct SurfaceChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<SurfaceChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SurfaceChartExtension")]
pub struct SurfaceChartExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredSurfaceSeries")]
    pub filtered_surface_series: Option<Box<c15::FilteredSurfaceSer>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Surface3DChart")]
pub struct Surface3DChart {
    #[ooxml(child = "c:wireframe")]
    pub wireframe: Option<Box<Boolean>>,
    #[ooxml(child = "c:varyColors")]
    pub vary_colors: Option<Box<Boolean>>,
    #[ooxml(child = "c:ser")]
    pub ser: Vec<SurfaceSer>,
    #[ooxml(child = "c:bandFmts")]
    pub band_fmts: Option<Box<BandFmts>>,
    #[ooxml(child = "c:axId", required)]
    pub ax_id: Vec<UnsignedInt>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<Surface3DChartExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Surface3DChartExtensionList")]
pub struct Surface3DChartExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<Surface3DChartExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
