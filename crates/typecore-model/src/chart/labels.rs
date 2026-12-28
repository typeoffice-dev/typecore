//! A chart's data labels and legend.

use std::sync::Arc;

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
    /// field's id (`c15:txfldGUID`). Shared, as [`Self::per_point`] is: every point's label
    /// takes the settings of its series.
    pub fields: Arc<[LabelField]>,
    /// The `c:dLbl` of single points, in order of their points ([`Self::point`]).
    pub per_point: Arc<[ChartDataLabel<'a>]>,
}

impl<'a> ChartDataLabels<'a> {
    /// The `c:dLbl` of point `index`: the first written, where several name it.
    pub fn point(&self, index: u32) -> Option<&ChartDataLabel<'a>> {
        let first = self.per_point.partition_point(|label| label.idx < index);
        self.per_point.get(first).filter(|label| label.idx == index)
    }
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

/// The `a:bodyPr @rot` of tick labels whose turn the application picks. PowerPoint writes it into
/// the axes it makes.
const AUTOMATIC_TURN: i64 = -60_000_000;

/// The turn a chart text's `a:bodyPr @rot` states, in degrees clockwise from -180 up to 180 with the
/// whole turns left out; `None` where it states none. PowerPoint 16.114 for Mac drew titles, data
/// labels and display-unit labels stating -60000000 (-1000 degrees) 80 degrees clockwise
/// (`testing/powerpoint-probes/axis-readings`, `stated-turns`).
#[must_use]
pub fn stated_turn(body: &a::TextBody) -> Option<f64> {
    let turn = (body.body_pr.as_deref()?.rot?.0 as f64 / 60_000.0).rem_euclid(360.0);
    Some(if turn > 180.0 { turn - 360.0 } else { turn })
}

/// The turn the tick labels of an axis state in their `c:txPr` `body` ([`stated_turn`]); `None` also
/// where they leave it to the application ([`AUTOMATIC_TURN`]).
#[must_use]
pub fn tick_label_turn(body: &a::TextBody) -> Option<f64> {
    let rot = body.body_pr.as_deref()?.rot?.0;
    (rot != AUTOMATIC_TURN).then(|| stated_turn(body)).flatten()
}
