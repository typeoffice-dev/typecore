//! A chart's data labels and legend.

use super::axis::NumberFormat;
use super::data::{ChartLines, ManualLayout, ShapeLook};
use crate::schema::a;

/// The settings of a `c:dLbls` or a `c:dLbl`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartDataLabels<'a> {
    pub show_value: Option<bool>,
    pub show_category_name: Option<bool>,
    pub show_series_name: Option<bool>,
    pub show_percent: Option<bool>,
    pub show_legend_key: Option<bool>,
    /// `c:dLblPos @val`.
    pub position: Option<LabelPosition>,
    pub separator: Option<String>,
    pub show_bubble_size: Option<bool>,
    pub show_leader_lines: Option<bool>,
    pub leader_lines: Option<ChartLines<'a>>,
    pub number_format: Option<NumberFormat>,
    pub text_properties: Option<&'a a::TextBody>,
    /// Its `c:spPr`: the label box's fill and border.
    pub look: ShapeLook<'a>,
    pub delete: Option<bool>,
    /// `c15:showDataLabelsRange`: whether the label shows its point's text from the series'
    /// label range ([`super::ChartSeries::label_range`]).
    pub show_range: Option<bool>,
    /// `c15:dlblFieldTable`: the cached text of each cell field its rich text names, by the
    /// field's id (`c15:txfldGUID`).
    pub fields: Vec<LabelField>,
    /// The `c:dLbl` of single points.
    pub per_point: Vec<ChartDataLabel<'a>>,
}

/// One entry of a `c15:dlblFieldTable`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LabelField {
    /// `c15:txfldGUID`: the id of the `a:fld` it fills.
    pub id: String,
    /// The first point of `c15:dlblFieldTableCache`.
    pub text: String,
}

/// One `c:dLbl`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartDataLabel<'a> {
    pub idx: u32,
    /// Its own rich text (`c:tx/c:rich`).
    pub text: Option<&'a a::TextBody>,
    pub layout: Option<ManualLayout>,
    pub labels: ChartDataLabels<'a>,
}

/// `c:legend`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartLegend<'a> {
    pub position: LegendPosition,
    pub overlay: Option<bool>,
    pub layout: Option<ManualLayout>,
    pub text_properties: Option<&'a a::TextBody>,
    pub entries: Vec<ChartLegendEntry<'a>>,
    /// Its `c:spPr`: the legend box's fill and border.
    pub look: ShapeLook<'a>,
}

/// `c:legendEntry`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartLegendEntry<'a> {
    pub idx: u32,
    pub delete: Option<bool>,
    pub text_properties: Option<&'a a::TextBody>,
}

/// `c:dLblPos`: where a data label stands against its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelPosition {
    OutEnd,
    InEnd,
    Ctr,
    InBase,
    T,
    B,
    L,
    R,
    BestFit,
}

/// `c:legendPos`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LegendPosition {
    B,
    T,
    L,
    #[default]
    R,
    Tr,
}
