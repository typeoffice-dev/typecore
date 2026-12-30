//! A chart part read into the values it draws ([`ChartData`]): series caches into
//! values, categories and their levels, axes and their scaling, number formats, the
//! legend, data labels, layouts and the automatic series colours under the hosting
//! slide's theme.
//!
//! Fills, lines, effects and text bodies stay the schema values the part states,
//! borrowed from it: the renderer resolves them with the slide's palette, and the chart's
//! text with the text crate, as it does a shape's.

mod axis;
mod data;
pub mod formula;
mod labels;
mod order;
mod read;
mod series;

pub use axis::{
    AxisCrosses, AxisKind, AxisPosition, BuiltInUnit, ChartAxis, CrossBetween, DisplayUnits,
    DisplayUnitsLabel, LabelAlign, NumberFormat, TickLabelPosition, TickMark, TimeUnit,
};
pub use data::{
    AxisGroup, BarDirection, BarShape, BubbleSizeRepresents, ChartBandFormat, ChartData,
    ChartDataTable, ChartGrouping, ChartLines, ChartPictureOptions, ChartSubChart, ChartSurface,
    ChartType, ChartUpDownBars, ChartView3d, DisplayBlanksAs, LayoutMode, LayoutTarget,
    ManualLayout, OfPieSplitType, OfPieType, PictureFormat, RadarStyle, ScatterStyle,
    SecondCategories, ShapeLook,
};
pub use labels::{
    ChartDataLabel, ChartDataLabels, ChartLegend, ChartLegendEntry, LabelField, LabelPosition,
    LegendPosition, stated_turn, tick_label_turn,
};
pub use order::PointOrder;
pub use read::{MAX_BLANKS, palette, read, stated_points};
pub(crate) use read::{cell_format, held, scheme_rgb, stated_runs};
pub use series::{
    CategoryNumbers, CellFormats, ChartCategoryLabel, ChartDataPoint, ChartErrorBars, ChartMarker,
    ChartSeries, ChartTrendline, ChartTrendlineLabel, ErrorBarDirection, ErrorBarType,
    ErrorValueType, MAX_CATEGORY_LEVELS, MAX_FORECAST_CATEGORIES, MarkerSymbol, PointName,
    TrendlineType,
};
