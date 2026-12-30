//! A chart's axes.

use super::data::{ManualLayout, ShapeLook};
use crate::schema::a;

/// One axis of a chart.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartAxis<'a> {
    /// `c:axId`.
    pub id: Option<i64>,
    /// `c:crossAx`: the id of the axis this one crosses, which its `crosses` and
    /// `crossesAt` name a place on.
    pub crossed: Option<i64>,
    /// The place of the axis among those its plot area states, the first at 0.
    pub order: usize,
    /// The title's text, as [`super::ChartData::title`] reads a chart's.
    pub title: Option<String>,
    pub title_rich: Option<&'a a::TextBody>,
    /// `c:majorGridlines` is stated (the element's presence is all it says).
    pub major_gridlines: bool,
    pub minor_gridlines: bool,
    pub major_tick_mark: Option<TickMark>,
    /// The element the axis was written as.
    pub kind: AxisKind,
    /// `c:auto` of a category or a date axis: whether the cells of its categories decide which of the two
    /// it is.
    pub auto: Option<bool>,
    pub minor_tick_mark: Option<TickMark>,
    pub delete: Option<bool>,
    pub tick_label_position: Option<TickLabelPosition>,
    /// `c:axPos`: the side of the plot the axis is written for.
    pub position: Option<AxisPosition>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub log_base: Option<f64>,
    /// `c:orientation` `maxMin`.
    pub reverse_order: Option<bool>,
    pub major_unit: Option<f64>,
    pub minor_unit: Option<f64>,
    pub cross_between: Option<CrossBetween>,
    pub crosses: Option<AxisCrosses>,
    pub crosses_at: Option<f64>,
    pub number_format: Option<NumberFormat>,
    pub display_units: Option<DisplayUnits<'a>>,
    pub tick_label_skip: Option<u32>,
    pub tick_mark_skip: Option<u32>,
    pub no_multi_level_labels: Option<bool>,
    pub base_time_unit: Option<TimeUnit>,
    pub major_time_unit: Option<TimeUnit>,
    pub minor_time_unit: Option<TimeUnit>,
    pub text_properties: Option<&'a a::TextBody>,
    /// The axis line (`c:spPr/a:ln`); a stated `a:noFill` is kept, an axis line that
    /// draws nothing.
    pub line: Option<&'a a::LineProperties>,
    pub major_gridline: Option<&'a a::LineProperties>,
    pub minor_gridline: Option<&'a a::LineProperties>,
    pub title_layout: Option<ManualLayout>,
    pub title_text_properties: Option<&'a a::TextBody>,
    /// The turn the title's body states, in degrees: the rich body's `a:bodyPr @rot`,
    /// else its `c:txPr`'s.
    pub title_rotation: Option<f64>,
    /// The title's `c:spPr`: its box's fill and border.
    pub title_look: ShapeLook<'a>,
    /// `c:lblAlgn`: where a category axis's labels stand in their categories' slots.
    pub label_align: Option<LabelAlign>,
    /// `c:lblOffset`: how far a category or date axis's labels stand from it, in percent of
    /// the distance it gives at 100.
    pub label_offset: Option<u32>,
}

/// The element an axis is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AxisKind {
    #[default]
    Category,
    Value,
    Date,
    Series,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossBetween {
    Between,
    MidCat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisCrosses {
    AutoZero,
    Max,
    Min,
}

/// `c:lblAlgn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelAlign {
    Ctr,
    L,
    R,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisPosition {
    Bottom,
    Left,
    Right,
    Top,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickLabelPosition {
    High,
    Low,
    NextTo,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    Days,
    Months,
    Years,
}

/// `c:numFmt`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NumberFormat {
    pub format_code: String,
    pub source_linked: Option<bool>,
}

impl NumberFormat {
    /// The code its numbers are written by; `None` where they take that of their cells.
    ///
    /// PowerPoint 16.114 for Mac wrote the numbers of axes and labels by the code stated beside `sourceLinked="0"` alone:
    /// one left without the attribute follows its cells as one under `sourceLinked="1"` does
    /// (`testing/powerpoint-probes/number-formats` of the `TypeSlides` builder).
    pub fn stated(&self) -> Option<&str> {
        (self.source_linked == Some(false)).then_some(self.format_code.as_str())
    }
}

/// `c:dispUnits`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayUnits<'a> {
    pub built_in: Option<BuiltInUnit>,
    pub custom: Option<f64>,
    pub label: Option<DisplayUnitsLabel<'a>>,
}

/// `c:dispUnitsLbl`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayUnitsLabel<'a> {
    pub text: Option<String>,
    pub rich: Option<&'a a::TextBody>,
    pub layout: Option<ManualLayout>,
    pub text_properties: Option<&'a a::TextBody>,
    /// Its `c:spPr`: the label box's fill and border.
    pub look: ShapeLook<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltInUnit {
    Hundreds,
    Thousands,
    TenThousands,
    HundredThousands,
    Millions,
    TenMillions,
    HundredMillions,
    Billions,
    Trillions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TickMark {
    None,
    In,
    #[default]
    Out,
    Cross,
}
