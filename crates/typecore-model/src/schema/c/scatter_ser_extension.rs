//! Schema types `ScatterSerExtension` to `Protection`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ScatterSerExtension")]
pub struct ScatterSerExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredSeriesTitle")]
    pub filtered_series_title: Option<Box<c15::FilteredSeriesTitle>>,
    #[ooxml(child = "c15:filteredCategoryTitle")]
    pub filtered_category_title: Option<Box<c15::FilteredCategoryTitle>>,
    #[ooxml(child = "c15:datalabelsRange")]
    pub datalabels_range: Option<Box<c15::SeriesDataLabelsRange>>,
    #[ooxml(child = "c15:categoryFilterExceptions")]
    pub category_filter_exceptions: Option<Box<c15::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:categoryFilterExceptions")]
    pub category_filter_exceptions_2: Option<Box<c16::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:datapointuniqueidmap")]
    pub datapointuniqueidmap: Option<Box<c16::ChartDataPointUniqueIDMap>>,
    #[ooxml(child = "c16:uniqueId")]
    pub unique_id: Option<Box<c16::ChartUniqueID>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RadarSer")]
pub struct RadarSer {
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
    #[ooxml(child = "c:marker")]
    pub marker: Option<Box<Marker>>,
    #[ooxml(child = "c:dPt")]
    pub d_pt: Vec<DPt>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:cat")]
    pub cat: Option<Box<AxDataSource>>,
    #[ooxml(child = "c:val")]
    pub val: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<RadarSerExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RadarSerExtensionList")]
pub struct RadarSerExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<RadarSerExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_RadarSerExtension")]
pub struct RadarSerExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredSeriesTitle")]
    pub filtered_series_title: Option<Box<c15::FilteredSeriesTitle>>,
    #[ooxml(child = "c15:filteredCategoryTitle")]
    pub filtered_category_title: Option<Box<c15::FilteredCategoryTitle>>,
    #[ooxml(child = "c15:datalabelsRange")]
    pub datalabels_range: Option<Box<c15::SeriesDataLabelsRange>>,
    #[ooxml(child = "c15:categoryFilterExceptions")]
    pub category_filter_exceptions: Option<Box<c15::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:categoryFilterExceptions")]
    pub category_filter_exceptions_2: Option<Box<c16::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:datapointuniqueidmap")]
    pub datapointuniqueidmap: Option<Box<c16::ChartDataPointUniqueIDMap>>,
    #[ooxml(child = "c16:uniqueId")]
    pub unique_id: Option<Box<c16::ChartUniqueID>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BarSer")]
pub struct BarSer {
    #[ooxml(child = "c:idx", required)]
    pub idx: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:order", required)]
    pub order: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:tx")]
    pub tx: Option<Box<SerTx>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:invertIfNegative")]
    pub invert_if_negative: Option<Box<Boolean>>,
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
    #[ooxml(child = "c:shape")]
    pub shape: Option<Box<Shape>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<BarSerExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Shape")]
pub struct Shape {
    #[ooxml(attr = "val")]
    pub val: Option<Shape2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(Shape2, "c:ST_Shape", { Cone => "cone", ConeToMax => "coneToMax", Box => "box", Cylinder => "cylinder", Pyramid => "pyramid", PyramidToMax => "pyramidToMax" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BarSerExtensionList")]
pub struct BarSerExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<BarSerExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BarSerExtension")]
pub struct BarSerExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c14:invertSolidFillFmt")]
    pub invert_solid_fill_fmt: Option<Box<c14::InvertSolidFillFmt>>,
    #[ooxml(child = "c15:filteredSeriesTitle")]
    pub filtered_series_title: Option<Box<c15::FilteredSeriesTitle>>,
    #[ooxml(child = "c15:filteredCategoryTitle")]
    pub filtered_category_title: Option<Box<c15::FilteredCategoryTitle>>,
    #[ooxml(child = "c15:datalabelsRange")]
    pub datalabels_range: Option<Box<c15::SeriesDataLabelsRange>>,
    #[ooxml(child = "c15:categoryFilterExceptions")]
    pub category_filter_exceptions: Option<Box<c15::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:categoryFilterExceptions")]
    pub category_filter_exceptions_2: Option<Box<c16::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:datapointuniqueidmap")]
    pub datapointuniqueidmap: Option<Box<c16::ChartDataPointUniqueIDMap>>,
    #[ooxml(child = "c16:uniqueId")]
    pub unique_id: Option<Box<c16::ChartUniqueID>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_AreaSer")]
pub struct AreaSer {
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
    #[ooxml(child = "c:dPt")]
    pub d_pt: Vec<DPt>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:trendline")]
    pub trendline: Vec<Trendline>,
    #[ooxml(child = "c:errBars")]
    pub err_bars: Vec<ErrBars>,
    #[ooxml(child = "c:cat")]
    pub cat: Option<Box<AxDataSource>>,
    #[ooxml(child = "c:val")]
    pub val: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<AreaSerExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_AreaSerExtensionList")]
pub struct AreaSerExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<AreaSerExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_AreaSerExtension")]
pub struct AreaSerExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredSeriesTitle")]
    pub filtered_series_title: Option<Box<c15::FilteredSeriesTitle>>,
    #[ooxml(child = "c15:filteredCategoryTitle")]
    pub filtered_category_title: Option<Box<c15::FilteredCategoryTitle>>,
    #[ooxml(child = "c15:datalabelsRange")]
    pub datalabels_range: Option<Box<c15::SeriesDataLabelsRange>>,
    #[ooxml(child = "c15:categoryFilterExceptions")]
    pub category_filter_exceptions: Option<Box<c15::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:categoryFilterExceptions")]
    pub category_filter_exceptions_2: Option<Box<c16::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:datapointuniqueidmap")]
    pub datapointuniqueidmap: Option<Box<c16::ChartDataPointUniqueIDMap>>,
    #[ooxml(child = "c16:uniqueId")]
    pub unique_id: Option<Box<c16::ChartUniqueID>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BubbleSer")]
pub struct BubbleSer {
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
    #[ooxml(child = "c:invertIfNegative")]
    pub invert_if_negative: Option<Box<Boolean>>,
    #[ooxml(child = "c:dPt")]
    pub d_pt: Vec<DPt>,
    #[ooxml(child = "c:dLbls")]
    pub d_lbls: Option<Box<DLbls>>,
    #[ooxml(child = "c:trendline")]
    pub trendline: Vec<Trendline>,
    #[ooxml(child = "c:errBars")]
    pub err_bars: Vec<ErrBars>,
    #[ooxml(child = "c:xVal")]
    pub x_val: Option<Box<AxDataSource>>,
    #[ooxml(child = "c:yVal")]
    pub y_val: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:bubbleSize")]
    pub bubble_size: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:bubble3D")]
    pub bubble3_d: Option<Box<Boolean>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<BubbleSerExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BubbleSerExtensionList")]
pub struct BubbleSerExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<BubbleSerExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_BubbleSerExtension")]
pub struct BubbleSerExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c14:invertSolidFillFmt")]
    pub invert_solid_fill_fmt: Option<Box<c14::InvertSolidFillFmt>>,
    #[ooxml(child = "c15:filteredCategoryTitle")]
    pub filtered_category_title: Option<Box<c15::FilteredCategoryTitle>>,
    #[ooxml(child = "c15:datalabelsRange")]
    pub datalabels_range: Option<Box<c15::SeriesDataLabelsRange>>,
    #[ooxml(child = "c15:categoryFilterExceptions")]
    pub category_filter_exceptions: Option<Box<c15::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:categoryFilterExceptions")]
    pub category_filter_exceptions_2: Option<Box<c16::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:datapointuniqueidmap")]
    pub datapointuniqueidmap: Option<Box<c16::ChartDataPointUniqueIDMap>>,
    #[ooxml(child = "c16:uniqueId")]
    pub unique_id: Option<Box<c16::ChartUniqueID>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SurfaceSer")]
pub struct SurfaceSer {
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
    #[ooxml(child = "c:cat")]
    pub cat: Option<Box<AxDataSource>>,
    #[ooxml(child = "c:val")]
    pub val: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:bubble3D")]
    pub bubble3_d: Option<Box<Boolean>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<SurfaceSerExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SurfaceSerExtensionList")]
pub struct SurfaceSerExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<SurfaceSerExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_SurfaceSerExtension")]
pub struct SurfaceSerExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:filteredSeriesTitle")]
    pub filtered_series_title: Option<Box<c15::FilteredSeriesTitle>>,
    #[ooxml(child = "c15:filteredCategoryTitle")]
    pub filtered_category_title: Option<Box<c15::FilteredCategoryTitle>>,
    #[ooxml(child = "c15:categoryFilterExceptions")]
    pub category_filter_exceptions: Option<Box<c15::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:categoryFilterExceptions")]
    pub category_filter_exceptions_2: Option<Box<c16::CategoryFilterExceptions>>,
    #[ooxml(child = "c16:datapointuniqueidmap")]
    pub datapointuniqueidmap: Option<Box<c16::ChartDataPointUniqueIDMap>>,
    #[ooxml(child = "c16:uniqueId")]
    pub unique_id: Option<Box<c16::ChartUniqueID>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PivotSource")]
pub struct PivotSource {
    #[ooxml(child = "c:name", simple, required)]
    pub name: Option<String>,
    #[ooxml(child = "c:fmtId", required)]
    pub fmt_id: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ChartSpace")]
pub struct ChartSpace {
    #[ooxml(attr = "version")]
    pub version: Option<String>,
    #[ooxml(attr = "featureList")]
    pub feature_list: Option<String>,
    #[ooxml(attr = "fallbackImg")]
    pub fallback_img: Option<String>,
    #[ooxml(child = "c:date1904")]
    pub date1904: Option<Box<Boolean>>,
    #[ooxml(child = "c:lang")]
    pub lang: Option<Box<TextLanguageID>>,
    #[ooxml(child = "c:roundedCorners")]
    pub rounded_corners: Option<Box<Boolean>>,
    #[ooxml(choice)]
    pub choice: Option<ChartSpaceChoiceChoice>,
    #[ooxml(child = "c:clrMapOvr")]
    pub clr_map_ovr: Option<Box<a::ColorMapping>>,
    #[ooxml(child = "c:pivotSource")]
    pub pivot_source: Option<Box<PivotSource>>,
    #[ooxml(child = "c:protection")]
    pub protection: Option<Box<Protection>>,
    #[ooxml(child = "c:chart", required)]
    pub chart: Option<Box<Chart>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "c:txPr")]
    pub tx_pr: Option<Box<a::TextBody>>,
    #[ooxml(child = "c:externalData")]
    pub external_data: Option<Box<ExternalData>>,
    #[ooxml(child = "c:printSettings")]
    pub print_settings: Option<Box<PrintSettings>>,
    #[ooxml(child = "c:userShapes")]
    pub user_shapes: Option<Box<RelId>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ChartSpaceExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_TextLanguageID")]
pub struct TextLanguageID {
    #[ooxml(attr = "val", required)]
    pub val: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Style")]
pub struct Style {
    #[ooxml(attr = "val")]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum ChartSpaceChoiceChoice {
    #[ooxml(child = "c14:style")]
    Style(Box<c14::Style>),
    #[ooxml(child = "c:style")]
    Style2(Box<Style>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Protection")]
pub struct Protection {
    #[ooxml(child = "c:chartObject")]
    pub chart_object: Option<Box<Boolean>>,
    #[ooxml(child = "c:data")]
    pub data: Option<Box<Boolean>>,
    #[ooxml(child = "c:formatting")]
    pub formatting: Option<Box<Boolean>>,
    #[ooxml(child = "c:selection")]
    pub selection: Option<Box<Boolean>>,
    #[ooxml(child = "c:userInterface")]
    pub user_interface: Option<Box<Boolean>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
