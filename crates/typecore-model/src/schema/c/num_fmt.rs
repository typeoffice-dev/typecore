//! Schema types `NumFmt` to `ScatterSerExtensionList`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_NumFmt")]
pub struct NumFmt {
    #[ooxml(attr = "formatCode", required)]
    pub format_code: Option<String>,
    #[ooxml(attr = "sourceLinked")]
    pub source_linked: Option<bool>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DLblPos")]
pub struct DLblPos {
    #[ooxml(attr = "val", required)]
    pub val: Option<DLblPos2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(DLblPos2, "c:ST_DLblPos", { BestFit => "bestFit", B => "b", Ctr => "ctr", InBase => "inBase", InEnd => "inEnd", L => "l", OutEnd => "outEnd", R => "r", T => "t" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DLblExtensionList")]
pub struct DLblExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<DLblExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DLblExtension")]
pub struct DLblExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:dlblFieldTable")]
    pub dlbl_field_table: Option<Box<c15::DataLabelFieldTable>>,
    #[ooxml(child = "c15:xForSave")]
    pub x_for_save: Option<Box<Boolean>>,
    #[ooxml(child = "c15:showDataLabelsRange")]
    pub show_data_labels_range: Option<Box<Boolean>>,
    #[ooxml(child = "c15:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "c15:layout")]
    pub layout: Option<Box<Layout>>,
    #[ooxml(child = "c16:uniqueId")]
    pub unique_id: Option<Box<c16::ChartUniqueID>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ChartLines")]
pub struct ChartLines {
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DLblsExtensionList")]
pub struct DLblsExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<DLblsExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_DLblsExtension")]
pub struct DLblsExtension {
    #[ooxml(attr = "uri", required)]
    pub uri: Option<String>,
    #[ooxml(child = "c15:tx")]
    pub tx: Option<Box<Tx>>,
    #[ooxml(child = "c15:dlblFieldTable")]
    pub dlbl_field_table: Option<Box<c15::DataLabelFieldTable>>,
    #[ooxml(child = "c15:showDataLabelsRange")]
    pub show_data_labels_range: Option<Box<Boolean>>,
    #[ooxml(child = "c15:spPr")]
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    #[ooxml(child = "c15:layout")]
    pub layout: Option<Box<Layout>>,
    #[ooxml(child = "c15:showLeaderLines")]
    pub show_leader_lines: Option<Box<Boolean>>,
    #[ooxml(child = "c15:leaderLines")]
    pub leader_lines: Option<Box<ChartLines>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_AxDataSource")]
pub struct AxDataSource {
    #[ooxml(choice, required)]
    pub choice: Option<AxDataSourceChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_MultiLvlStrRef")]
pub struct MultiLvlStrRef {
    #[ooxml(child = "c:f", simple, required)]
    pub f: Option<String>,
    #[ooxml(child = "c:multiLvlStrCache")]
    pub multi_lvl_str_cache: Option<Box<MultiLvlStrData>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<MultiLvlStrRefExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_MultiLvlStrData")]
pub struct MultiLvlStrData {
    #[ooxml(child = "c:ptCount")]
    pub pt_count: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:lvl")]
    pub lvl: Vec<Lvl>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Lvl")]
pub struct Lvl {
    #[ooxml(child = "c:pt")]
    pub pt: Vec<StrVal>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_MultiLvlStrRefExtensionList")]
pub struct MultiLvlStrRefExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<MultiLvlStrRefExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_MultiLvlStrRefExtension")]
pub struct MultiLvlStrRefExtension {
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

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_NumRef")]
pub struct NumRef {
    #[ooxml(child = "c:f", simple, required)]
    pub f: Option<String>,
    #[ooxml(child = "c:numCache")]
    pub num_cache: Option<Box<NumData>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<NumRefExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_NumData")]
pub struct NumData {
    #[ooxml(child = "c:formatCode", simple)]
    pub format_code: Option<String>,
    #[ooxml(child = "c:ptCount")]
    pub pt_count: Option<Box<UnsignedInt>>,
    #[ooxml(child = "c:pt")]
    pub pt: Vec<NumVal>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_NumVal")]
pub struct NumVal {
    #[ooxml(attr = "idx", required)]
    pub idx: Option<i64>,
    #[ooxml(attr = "formatCode")]
    pub format_code: Option<String>,
    #[ooxml(child = "c:v", simple, required)]
    pub v: Option<String>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_NumRefExtensionList")]
pub struct NumRefExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<NumRefExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_NumRefExtension")]
pub struct NumRefExtension {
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
pub enum AxDataSourceChoiceChoice {
    #[ooxml(child = "c:multiLvlStrRef")]
    MultiLvlStrRef(Box<MultiLvlStrRef>),
    #[ooxml(child = "c:numRef")]
    NumRef(Box<NumRef>),
    #[ooxml(child = "c:numLit")]
    NumLit(Box<NumData>),
    #[ooxml(child = "c:strRef")]
    StrRef(Box<StrRef>),
    #[ooxml(child = "c:strLit")]
    StrLit(Box<StrData>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_NumDataSource")]
pub struct NumDataSource {
    #[ooxml(choice, required)]
    pub choice: Option<NumDataSourceChoiceChoice>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice)]
pub enum NumDataSourceChoiceChoice {
    #[ooxml(child = "c:numRef")]
    NumRef(Box<NumRef>),
    #[ooxml(child = "c:numLit")]
    NumLit(Box<NumData>),
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PieSerExtensionList")]
pub struct PieSerExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<PieSerExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_PieSerExtension")]
pub struct PieSerExtension {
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
#[ooxml(ct = "c:CT_ScatterSer")]
pub struct ScatterSer {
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
    #[ooxml(child = "c:smooth")]
    pub smooth: Option<Box<Boolean>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ScatterSerExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Trendline")]
pub struct Trendline {
    #[ooxml(child = "c:name", simple)]
    pub name: Option<String>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:trendlineType", required)]
    pub trendline_type: Option<Box<TrendlineType>>,
    #[ooxml(child = "c:order")]
    pub order: Option<Box<Order>>,
    #[ooxml(child = "c:period")]
    pub period: Option<Box<Period>>,
    #[ooxml(child = "c:forward")]
    pub forward: Option<Box<Double>>,
    #[ooxml(child = "c:backward")]
    pub backward: Option<Box<Double>>,
    #[ooxml(child = "c:intercept")]
    pub intercept: Option<Box<Double>>,
    #[ooxml(child = "c:dispRSqr")]
    pub disp_r_sqr: Option<Box<Boolean>>,
    #[ooxml(child = "c:dispEq")]
    pub disp_eq: Option<Box<Boolean>>,
    #[ooxml(child = "c:trendlineLbl")]
    pub trendline_lbl: Option<Box<TrendlineLbl>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_TrendlineType")]
pub struct TrendlineType {
    #[ooxml(attr = "val")]
    pub val: Option<TrendlineType2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(TrendlineType2, "c:ST_TrendlineType", { Exp => "exp", Linear => "linear", Log => "log", MovingAvg => "movingAvg", Poly => "poly", Power => "power" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Order")]
pub struct Order {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_Period")]
pub struct Period {
    #[ooxml(attr = "val", required)]
    pub val: Option<i64>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_TrendlineLbl")]
pub struct TrendlineLbl {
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
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ErrBars")]
pub struct ErrBars {
    #[ooxml(child = "c:errDir")]
    pub err_dir: Option<Box<ErrDir>>,
    #[ooxml(child = "c:errBarType", required)]
    pub err_bar_type: Option<Box<ErrBarType>>,
    #[ooxml(child = "c:errValType", required)]
    pub err_val_type: Option<Box<ErrValType>>,
    #[ooxml(child = "c:noEndCap")]
    pub no_end_cap: Option<Box<Boolean>>,
    #[ooxml(child = "c:plus")]
    pub plus: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:minus")]
    pub minus: Option<Box<NumDataSource>>,
    #[ooxml(child = "c:val")]
    pub val: Option<Box<Double>>,
    #[ooxml(child = "c:spPr")]
    pub sp_pr: Option<Box<a::ChartShapeProperties>>,
    #[ooxml(child = "c:extLst")]
    pub ext_lst: Option<Box<ExtensionList>>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ErrDir")]
pub struct ErrDir {
    #[ooxml(attr = "val", required)]
    pub val: Option<ErrDir2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ErrDir2, "c:ST_ErrDir", { X => "x", Y => "y" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ErrBarType")]
pub struct ErrBarType {
    #[ooxml(attr = "val", required)]
    pub val: Option<ErrBarType2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ErrBarType2, "c:ST_ErrBarType", { Both => "both", Minus => "minus", Plus => "plus" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ErrValType")]
pub struct ErrValType {
    #[ooxml(attr = "val", required)]
    pub val: Option<ErrValType2>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

slideglance_ooxml::token_enum!(ErrValType2, "c:ST_ErrValType", { Cust => "cust", FixedVal => "fixedVal", Percentage => "percentage", StdDev => "stdDev", StdErr => "stdErr" });

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_ScatterSerExtensionList")]
pub struct ScatterSerExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<ScatterSerExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
