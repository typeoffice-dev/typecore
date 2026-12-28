//! The values an extended chart part draws.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_color::Rgb;

use super::points::SeriesPoints;
use crate::chart::ShapeLook;
use crate::schema::a;

pub use crate::schema::cx::{
    AxisUnit, DataLabelPos as DataLabelPosition, IntervalClosedSide,
    ParentLabelLayout2 as ParentLabelLayout, PosAlign, QuartileMethod, SeriesLayout,
    SidePos as SidePosition, TickMarksType,
};

/// An extended chart part read into what it draws.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartExData<'a> {
    /// `cx:chart/cx:title`.
    pub title: Option<ChartExTitle<'a>>,
    /// `cx:chart/cx:legend`.
    pub legend: Option<ChartExLegend<'a>>,
    /// `cx:plotAreaRegion/cx:series`, in source order.
    pub series: Vec<ChartExSeries<'a>>,
    /// `cx:plotArea/cx:axis`, in source order.
    pub axes: Vec<ChartExAxis<'a>>,
    /// `cx:chartSpace/cx:spPr`: the chart space's own fill and line.
    pub space: ShapeLook<'a>,
    /// `cx:plotAreaRegion/cx:plotSurface/cx:spPr`: the fill and border of the plot's
    /// rectangle.
    pub plot_surface: ShapeLook<'a>,
    /// `cx:chartSpace/cx:txPr`: the text properties every text of the chart inherits.
    pub text_properties: Option<&'a a::TextBody>,
    /// What the hosting slide's theme gives the chart's unstated parts.
    pub theme: ChartExTheme,
}

impl ChartExData<'_> {
    /// The chart kind the series' layouts make, as PowerPoint names them in its Insert
    /// Chart dialog: the first series' layout, a `clusteredColumn` series being a
    /// histogram, and a Pareto chart where a `paretoLine` series is beside it. `None` for a
    /// chart with no series, or whose first series names a layout the schema does not
    /// list.
    #[must_use]
    pub fn kind(&self) -> Option<ChartExKind> {
        let first = &self.series.first()?.layout;
        Some(match first {
            SeriesLayout::ClusteredColumn | SeriesLayout::ParetoLine => {
                if self
                    .series
                    .iter()
                    .any(|s| s.layout == SeriesLayout::ParetoLine)
                {
                    ChartExKind::Pareto
                } else {
                    ChartExKind::Histogram
                }
            }
            SeriesLayout::BoxWhisker => ChartExKind::BoxWhisker,
            SeriesLayout::Funnel => ChartExKind::Funnel,
            SeriesLayout::RegionMap => ChartExKind::RegionMap,
            SeriesLayout::Sunburst => ChartExKind::Sunburst,
            SeriesLayout::Treemap => ChartExKind::Treemap,
            SeriesLayout::Waterfall => ChartExKind::Waterfall,
            SeriesLayout::Unknown(_) => return None,
        })
    }

    /// The first series drawn as `layout`.
    #[must_use]
    pub fn series_of(&self, layout: &SeriesLayout) -> Option<&ChartExSeries<'_>> {
        self.series.iter().find(|s| s.layout == *layout)
    }
}

/// The chart kind an extended chart part draws ([`ChartExData::kind`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartExKind {
    Waterfall,
    Treemap,
    Sunburst,
    /// `clusteredColumn` alone.
    Histogram,
    /// `clusteredColumn` with `paretoLine`.
    Pareto,
    BoxWhisker,
    Funnel,
    RegionMap,
}

/// The theme facts an extended chart draws its unstated parts with, as the hosting slide's
/// theme and colour map resolve them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartExTheme {
    /// `accent1` to `accent6`, which the series and points cycle through.
    pub accents: Vec<Rgb>,
    /// `tx1`, which the chart's text and lines are tints of.
    pub text: Rgb,
    /// `bg1`: the chart space's fill and the line between neighbouring series shapes.
    pub background: Rgb,
    /// The minor Latin face, which every text of the chart is set in unless it names its
    /// own.
    pub minor_font: Option<String>,
    /// The minor East Asian face, where the theme names one.
    pub minor_font_ea: Option<String>,
}

/// `cx:offset`: how far a title or a legend a person moved stands from the place the
/// chart puts it, in inches, `left` to the right and `top` down, a negative value the
/// other way. Measured by SlideGlance 1 in PowerPoint 16.113 on `chartex-offset.pptx`:
/// `left="0.2"` moved a chart title and a legend 14.4 pt right, `top="0.2"` 14.4 pt down.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChartExOffset {
    pub left: f64,
    pub top: f64,
}

/// `cx:title` of the chart.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartExTitle<'a> {
    /// The text `cx:tx` holds: a cell's cached value, or a typed body's runs, its
    /// paragraphs joined by a space.
    pub text: String,
    /// `cx:txPr`.
    pub text_properties: Option<&'a a::TextBody>,
    pub offset: ChartExOffset,
    /// `@pos`; `None` reads as `t`.
    pub position: Option<SidePosition>,
    /// `@overlay`: the title stands over the plot rather than taking room above it.
    pub overlay: bool,
    /// `@align`: where along its side the title stands; `None` reads as `ctr`.
    pub align: Option<PosAlign>,
    /// `cx:spPr`: the fill and border of the title's box.
    pub look: ShapeLook<'a>,
}

/// `cx:legend`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartExLegend<'a> {
    /// `cx:txPr`.
    pub text_properties: Option<&'a a::TextBody>,
    pub offset: ChartExOffset,
    /// `@pos`, `r` where unstated.
    pub position: SidePosition,
    /// `@overlay`.
    pub overlay: bool,
    /// `@align`: where along its side the legend stands; `None` reads as `ctr`.
    pub align: Option<PosAlign>,
    /// `cx:spPr`: the fill and border of the legend's box.
    pub look: ShapeLook<'a>,
}

/// `cx:series`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartExSeries<'a> {
    /// `@layoutId`: what the series draws as.
    pub layout: SeriesLayout,
    /// `@hidden`.
    pub hidden: bool,
    /// `@ownerIdx`: the series a `paretoLine` series belongs to.
    pub owner_index: Option<u32>,
    /// `@formatIdx`: the automatic colour the series takes, the accent of that index, and
    /// the chart space's `cx:fmtOvr` of that index it is formatted with.
    pub format_index: Option<u32>,
    /// The series' name, from `cx:tx`; empty where it states none.
    pub name: String,
    /// `cx:spPr`, each of its fill and line, where it states none, the chart space's
    /// `cx:fmtOvr` of the series' format index.
    pub look: ShapeLook<'a>,
    /// `cx:dataPt`: the shape properties each point states for itself, by point index,
    /// the first `cx:dataPt` of an index counting. A point stating `cx:dataPt` with no
    /// `cx:spPr` holds `None` and draws as the series does.
    pub point_looks: BTreeMap<usize, Option<ShapeLook<'a>>>,
    /// `cx:dataLabels`.
    pub data_labels: Option<ChartExDataLabels<'a>>,
    /// `cx:layoutPr`.
    pub layout_properties: SeriesLayoutProperties,
    /// What the series reads through `cx:dataId` from the part's `cx:data`.
    /// Shared by the series that read the same `cx:data`.
    pub points: Arc<SeriesPoints>,
}

impl<'a> ChartExSeries<'a> {
    /// The shape properties of point `index`: its own, else the series'.
    #[must_use]
    pub fn look_of(&self, index: usize) -> ShapeLook<'a> {
        self.point_looks
            .get(&index)
            .copied()
            .flatten()
            .unwrap_or(self.look)
    }
}

/// What `cx:dataLabels` and each `cx:dataLabel` state in common.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LabelFormat<'a> {
    /// `@pos`.
    pub position: Option<DataLabelPosition>,
    /// `cx:numFmt @formatCode`.
    pub format_code: Option<String>,
    /// `cx:txPr`.
    pub text_properties: Option<&'a a::TextBody>,
    /// `cx:visibility`.
    pub visibility: Option<LabelVisibility>,
    /// `cx:separator`.
    pub separator: Option<String>,
    /// `cx:spPr`: the fill and border of each label's box.
    pub look: ShapeLook<'a>,
}

/// `cx:dataLabels`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartExDataLabels<'a> {
    /// What the labels of the series state.
    pub format: LabelFormat<'a>,
    /// `cx:dataLabel`: a point's own label, by point index, the first of an index
    /// counting.
    pub points: BTreeMap<usize, LabelFormat<'a>>,
    /// `cx:dataLabelHidden @idx`: the points whose label is not drawn.
    pub hidden: BTreeSet<usize>,
}

impl ChartExDataLabels<'_> {
    /// Whether the labels show values: unless their visibility turns values off.
    #[must_use]
    pub fn shows_values(&self) -> bool {
        self.format
            .visibility
            .is_none_or(|v| v.value != Some(false))
    }
}

/// `cx:visibility` of a data label.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LabelVisibility {
    pub series_name: Option<bool>,
    pub category_name: Option<bool>,
    pub value: Option<bool>,
}

/// `cx:layoutPr`: what a layout takes beyond its data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesLayoutProperties {
    /// `cx:parentLabelLayout @val`: how a treemap labels a parent.
    pub parent_label_layout: Option<ParentLabelLayout>,
    /// `cx:visibility`: the parts of a waterfall or box and whisker series drawn.
    pub visibility: ElementVisibility,
    /// `cx:aggregation`: a histogram counts its categories as they are.
    pub aggregation: bool,
    /// `cx:binning`: a histogram puts its values into bins.
    pub binning: Option<Binning>,
    /// `cx:statistics @quartileMethod`.
    pub quartile_method: Option<QuartileMethod>,
    /// `cx:subtotals/cx:idx @val`: the points a waterfall draws as totals standing on the
    /// axis.
    pub subtotals: Vec<usize>,
}

/// `cx:visibility` of a layout.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ElementVisibility {
    /// `@connectorLines`: a waterfall's lines between bars.
    pub connector_lines: Option<bool>,
    pub mean_line: Option<bool>,
    pub mean_marker: Option<bool>,
    pub nonoutliers: Option<bool>,
    pub outliers: Option<bool>,
}

/// `cx:binning`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Binning {
    /// `@intervalClosed`: which side of a bin includes its bound.
    pub interval_closed: Option<IntervalClosedSide>,
    /// `@underflow`: the bound below which values share one bin.
    pub underflow: Option<DoubleOrAuto>,
    /// `@overflow`: the bound above which values share one bin.
    pub overflow: Option<DoubleOrAuto>,
    /// `cx:binSize` or `cx:binCount`.
    pub bins: Option<BinRule>,
}

/// `cx:binSize` or `cx:binCount`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinRule {
    /// Each bin is this wide.
    Size(f64),
    /// The values are split into this many bins.
    Count(u32),
}

/// `ST_DoubleOrAutomatic`: a number or the word `auto`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DoubleOrAuto {
    Auto,
    Value(f64),
}

impl DoubleOrAuto {
    /// The number stated, where it is a finite one.
    #[must_use]
    pub fn value(self) -> Option<f64> {
        match self {
            Self::Value(v) if v.is_finite() => Some(v),
            _ => None,
        }
    }
}

/// `cx:axis`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartExAxis<'a> {
    /// `@id`.
    pub id: Option<i64>,
    /// `@hidden`.
    pub hidden: bool,
    /// `cx:catScaling` or `cx:valScaling`; an axis stating neither reads as a category
    /// axis with no gap width.
    pub scaling: AxisScaling,
    /// `cx:units @unit`.
    pub unit: Option<AxisUnit>,
    /// `cx:units/cx:unitsLabel`: the label naming the unit the axis is shown in.
    pub units_label: Option<ChartExUnitsLabel<'a>>,
    /// `cx:title`.
    pub title: Option<ChartExAxisTitle<'a>>,
    /// `cx:majorGridlines`, with its `cx:spPr`.
    pub major_gridlines: Option<ShapeLook<'a>>,
    /// `cx:minorGridlines`, with its `cx:spPr`.
    pub minor_gridlines: Option<ShapeLook<'a>>,
    /// `cx:majorTickMarks @type`, `cross` where the element states none.
    pub major_tick_marks: Option<TickMarksType>,
    /// `cx:minorTickMarks @type`, `cross` where the element states none.
    pub minor_tick_marks: Option<TickMarksType>,
    /// `cx:spPr`: the axis line.
    pub line: ShapeLook<'a>,
    /// `cx:tickLabels` is present: the axis draws its labels.
    pub tick_labels: bool,
    /// `cx:numFmt @formatCode`.
    pub format_code: Option<String>,
    /// `cx:txPr`.
    pub text_properties: Option<&'a a::TextBody>,
}

/// `cx:title` of an axis.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartExAxisTitle<'a> {
    /// The text drawn: a typed body's runs, else the paragraphs of `cx:txPr` (PowerPoint
    /// draws them in place of a cell's value), else the cell's value.
    pub text: String,
    /// `cx:tx/cx:rich`: a typed body, whose runs state how the text is drawn.
    pub rich: Option<&'a a::TextBody>,
    /// `cx:txPr`.
    pub text_properties: Option<&'a a::TextBody>,
    /// `cx:spPr`: the fill and border of the title's box.
    pub look: ShapeLook<'a>,
    /// `cx:offset`: how far a person moved the title, as a chart title's. PowerPoint
    /// 16.114 drew axis titles moved by `left="0.5" top="0.5"` half an inch right and down
    /// (`testing/powerpoint-probes/chartex-drawing`, `risky-offset`).
    pub offset: ChartExOffset,
}

/// `cx:unitsLabel` of an axis.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartExUnitsLabel<'a> {
    /// The text drawn, as an axis title's; `None` where the label states neither text nor
    /// a paragraph of text properties, and names the unit.
    pub text: Option<String>,
    /// `cx:tx/cx:rich`: a typed body, whose runs state how the text is drawn.
    pub rich: Option<&'a a::TextBody>,
    /// `cx:txPr`.
    pub text_properties: Option<&'a a::TextBody>,
    /// `cx:spPr`: the fill and border of the label's box.
    pub look: ShapeLook<'a>,
}

impl ChartExAxis<'_> {
    /// Whether the axis draws its labels: shown and stating `cx:tickLabels`.
    #[must_use]
    pub fn shows_labels(&self) -> bool {
        !self.hidden && self.tick_labels
    }
}

/// The scaling an axis states.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AxisScaling {
    /// `cx:catScaling`.
    Category {
        /// `@gapWidth`: the gap between bars as a ratio of a bar's width, or `auto`.
        gap_width: Option<DoubleOrAuto>,
    },
    /// `cx:valScaling`.
    Value {
        max: Option<DoubleOrAuto>,
        min: Option<DoubleOrAuto>,
        major_unit: Option<DoubleOrAuto>,
        minor_unit: Option<DoubleOrAuto>,
    },
}
