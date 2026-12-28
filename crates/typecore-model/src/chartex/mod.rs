//! An extended chart part (`cx:chartSpace`, [MS-ODRAWXML] 2.24) read into the values it
//! draws ([`ChartExData`]): each series' points from the part's caches, its layout and the
//! properties the layout takes, the axes, the title, the legend and the theme facts the
//! chart's unstated parts are drawn with; and the statistics a layout computes from its
//! points (histogram bins, quartiles).
//!
//! Waterfall, treemap, sunburst, histogram, Pareto, box and whisker, funnel and region map
//! charts are stored in an extended chart part rather than a `c:` chart part. The kind of
//! chart is not stated on its own: each series names its layout (`@layoutId`), and a
//! histogram is a `clusteredColumn` series, a Pareto chart that series with a `paretoLine`
//! series beside it ([`ChartExData::kind`]).
//!
//! Fills, lines and text bodies stay the schema values the part states, borrowed from it:
//! the renderer resolves them with the slide's palette and the text crate, as it does a
//! chart's. The part's chart style and colors parts (`cs:`) state the formatting
//! PowerPoint gives the elements when it restyles them; the chart part states what it
//! draws, so they are kept for editing and not read here.

mod data;
mod points;
mod read;
mod stats;

pub use data::{
    AxisScaling, AxisUnit, BinRule, Binning, ChartExAxis, ChartExAxisTitle, ChartExData,
    ChartExDataLabels, ChartExKind, ChartExLegend, ChartExOffset, ChartExSeries, ChartExTheme,
    ChartExTitle, ChartExUnitsLabel, DataLabelPosition, DoubleOrAuto, ElementVisibility,
    IntervalClosedSide, LabelFormat, LabelVisibility, ParentLabelLayout, PosAlign, QuartileMethod,
    SeriesLayout, SeriesLayoutProperties, SidePosition, TickMarksType,
};
pub use points::{MAX_LEVELS, MAX_POINTS, SeriesPoints};
pub use read::{palette, read, stated_points};
pub use stats::{Bin, BinRange, MAX_BINS, bins, quartile};
