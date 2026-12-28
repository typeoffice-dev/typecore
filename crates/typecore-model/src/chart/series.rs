//! A chart's series and what they carry: data points, markers, error bars, trendlines.

use typecore_color::{ResolvedColor, Rgb};

use super::axis::NumberFormat;
use super::data::{AxisGroup, BarShape, ChartPictureOptions, ChartType, ManualLayout, ShapeLook};
use super::labels::ChartDataLabels;
use crate::schema::a;

/// One series, its caches read into values.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSeries<'a> {
    /// The name its `c:tx` gives: the cached cell text, or the literal value.
    pub name: Option<String>,
    /// The values (`c:val`, or `c:yVal` of a scatter or bubble series) by point, `NaN` for a
    /// blank: a point its cache does not hold, or one of a cell holding `#N/A`.
    pub values: Vec<f64>,
    /// The points of [`Self::values`] that are blank as its caches give them, in order.
    pub blanks: Vec<usize>,
    /// The points that have a cell holding `#N/A`, in order.
    pub not_available: Vec<usize>,
    /// `c:xVal` of a scatter or bubble series by point, `NaN` for a blank.
    pub x_values: Option<Vec<f64>>,
    /// `c:bubbleSize` of a bubble series by point, `NaN` for a blank.
    pub bubble_sizes: Option<Vec<f64>>,
    /// The colour the series draws in: its `c:spPr` solid fill's, else the automatic
    /// colour of its place (`c:idx`) under the chart style. A series filling its bars,
    /// slices, areas or bubbles with `a:noFill` keeps the colour at no alpha.
    pub color: ResolvedColor,
    /// Whether `c:spPr` states a fill of any kind.
    pub color_stated: bool,
    /// `c:idx`.
    pub index: Option<u32>,
    pub data_labels: Option<ChartDataLabels<'a>>,
    pub trendlines: Vec<ChartTrendline<'a>>,
    /// The sub-chart a combo chart's series belongs to.
    pub sub_chart_type: Option<ChartType>,
    pub axis_group: Option<AxisGroup>,
    pub smooth: Option<bool>,
    /// What single points state of their own (`c:dPt`), in order of the points
    /// ([`Self::points_at`]).
    pub data_points: Vec<ChartDataPoint<'a>>,
    pub explosion: Option<f64>,
    pub marker: Option<ChartMarker<'a>>,
    pub error_bars: Vec<ChartErrorBars<'a>>,
    pub invert_if_negative: Option<bool>,
    pub bubble_3d: Option<bool>,
    pub bar_shape: Option<BarShape>,
    pub picture_options: Option<ChartPictureOptions>,
    /// The series' `c:spPr`.
    pub look: ShapeLook<'a>,
    /// The `c:formatCode` of its values' cache.
    pub value_format: Option<String>,
    /// Each value's own `@formatCode` in its cache, in point order as [`Self::values`].
    pub point_formats: Vec<Option<String>>,
    /// `c:order`.
    pub order: Option<u32>,
    /// The cached texts of `c15:datalabelsRange`, in point order (`c15:dlblRangeCache`); a
    /// point the cache leaves out has none, and a series stating no range has no list.
    pub label_range: Option<Vec<Option<String>>>,
}

impl<'a> ChartSeries<'a> {
    /// Every `c:dPt` of point `index`, in the order written.
    pub fn points_at(&self, index: u32) -> &[ChartDataPoint<'a>] {
        let of = &self.data_points;
        let first = of.partition_point(|point| point.idx < index);
        let after = of.partition_point(|point| point.idx <= index);
        of.get(first..after).unwrap_or_default()
    }

    /// The `c:dPt` of point `index`: the first written, where several name it.
    pub fn data_point(&self, index: u32) -> Option<&ChartDataPoint<'a>> {
        self.points_at(index).first()
    }
}

impl Default for ChartSeries<'_> {
    fn default() -> Self {
        Self {
            name: None,
            values: Vec::new(),
            blanks: Vec::new(),
            not_available: Vec::new(),
            x_values: None,
            bubble_sizes: None,
            color: ResolvedColor::opaque(Rgb::new(0, 0, 0)),
            color_stated: true,
            index: None,
            data_labels: None,
            trendlines: Vec::new(),
            sub_chart_type: None,
            axis_group: None,
            smooth: None,
            data_points: Vec::new(),
            explosion: None,
            marker: None,
            error_bars: Vec::new(),
            invert_if_negative: None,
            bubble_3d: None,
            bar_shape: None,
            picture_options: None,
            look: ShapeLook::default(),
            value_format: None,
            point_formats: Vec::new(),
            order: None,
            label_range: None,
        }
    }
}

/// `c:marker`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChartMarker<'a> {
    pub symbol: Option<MarkerSymbol>,
    pub size: Option<u32>,
    pub look: ShapeLook<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerSymbol {
    Circle,
    Dash,
    Diamond,
    Dot,
    None,
    Picture,
    Plus,
    Square,
    Star,
    Triangle,
    X,
    Auto,
}

/// `c:errBars`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartErrorBars<'a> {
    pub direction: Option<ErrorBarDirection>,
    pub bar_type: Option<ErrorBarType>,
    pub value_type: Option<ErrorValueType>,
    pub no_end_cap: Option<bool>,
    pub value: Option<f64>,
    /// `c:plus` by point, 0 for a blank.
    pub plus: Vec<f64>,
    /// `c:minus` by point, 0 for a blank.
    pub minus: Vec<f64>,
    pub line: Option<&'a a::LineProperties>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorBarDirection {
    X,
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorBarType {
    Both,
    Minus,
    Plus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorValueType {
    Custom,
    FixedValue,
    Percentage,
    StandardDeviation,
    StandardError,
}

/// The most outer levels of a multi-level category axis kept.
pub const MAX_CATEGORY_LEVELS: usize = 8;

/// The most empty categories the forecasts of a chart's trendlines add to its axis.
pub const MAX_FORECAST_CATEGORIES: usize = 10_000;

/// One label of an outer category level, at the first point of the group it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartCategoryLabel {
    pub idx: u32,
    pub label: String,
}

/// `c:dPt`: what one point states of its own.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChartDataPoint<'a> {
    pub idx: u32,
    /// Its `c:spPr` solid fill's colour.
    pub color: Option<ResolvedColor>,
    pub explosion: Option<f64>,
    pub invert_if_negative: Option<bool>,
    pub bubble_3d: Option<bool>,
    pub marker: Option<ChartMarker<'a>>,
    pub bar_shape: Option<BarShape>,
    pub picture_options: Option<ChartPictureOptions>,
    /// Its `c:spPr`.
    pub look: ShapeLook<'a>,
}

/// `c:trendline`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartTrendline<'a> {
    pub trendline_type: TrendlineType,
    pub period: Option<u32>,
    pub name: Option<String>,
    pub order: Option<u32>,
    pub forward: Option<f64>,
    pub backward: Option<f64>,
    pub intercept: Option<f64>,
    pub display_r_squared: Option<bool>,
    pub display_equation: Option<bool>,
    pub label: Option<ChartTrendlineLabel<'a>>,
    pub line: Option<&'a a::LineProperties>,
}

/// `c:trendlineLbl`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartTrendlineLabel<'a> {
    pub layout: Option<ManualLayout>,
    pub text: Option<&'a a::TextBody>,
    pub number_format: Option<NumberFormat>,
    pub text_properties: Option<&'a a::TextBody>,
    /// Its `c:spPr`: the label box's fill and border.
    pub look: ShapeLook<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrendlineType {
    #[default]
    Linear,
    Exp,
    Log,
    Poly,
    Power,
    MovingAvg,
}
