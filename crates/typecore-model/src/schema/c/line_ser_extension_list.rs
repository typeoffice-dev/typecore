//! Schema types `LineSerExtensionList` to `Thickness`.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LineSerExtensionList")]
pub struct LineSerExtensionList {
    #[ooxml(child = "c:ext")]
    pub ext: Vec<LineSerExtension>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Ooxml)]
#[ooxml(ct = "c:CT_LineSerExtension")]
pub struct LineSerExtension {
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
#[ooxml(ct = "c:CT_Thickness")]
pub struct Thickness {
    #[ooxml(attr = "val", required)]
    pub val: Option<units::WholePercent>,
    #[ooxml(unknown)]
    pub unknown: Unknown,
}
