//! A chart as it draws: the plot-level values of [`ChartData`] and the small values its
//! elements share.

use std::collections::BTreeMap;

use typecore_color::Rgb;

use super::axis::ChartAxis;
use super::labels::{ChartDataLabels, ChartLegend};
use super::read::{point_names, under};
use super::series::{CategoryNumbers, ChartCategoryLabel, ChartSeries, PointName};
use crate::resolve::{Effects, Fill};
use crate::schema::a;

/// The kind of a chart, or of one sub-chart of a combo chart; [`ChartData::three_d`] tells
/// a 3D variant of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartType {
    #[default]
    Bar,
    Line,
    Pie,
    Doughnut,
    Scatter,
    Bubble,
    Area,
    Radar,
    Stock,
    Surface,
    OfPie,
}

impl ChartType {
    /// Whether such a chart draws its series as lines rather than as shapes it fills: a line chart
    /// but in depth (`three_d`), where they are ribbons, and a radar chart but a filled one.
    pub fn draws_lines(self, three_d: bool, radar: Option<RadarStyle>) -> bool {
        match self {
            Self::Line => !three_d,
            Self::Scatter | Self::Stock => true,
            Self::Radar => radar != Some(RadarStyle::Filled),
            Self::Bar
            | Self::Pie
            | Self::Doughnut
            | Self::Bubble
            | Self::Area
            | Self::Surface
            | Self::OfPie => false,
        }
    }
}

/// A chart's values, read from its `c:chartSpace` with the hosting slide's theme.
///
/// Numbers, text and colours are resolved; fills, lines, effects and text bodies are the
/// schema values the part states, borrowed from it ([`ShapeLook`], `a::TextBody`), which
/// the renderer reads with the slide's palette.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartData<'a> {
    /// The first sub-chart's kind (the one a non-combo chart draws).
    pub chart_type: ChartType,
    /// The title's text: its rich body's runs joined, or its cell reference's cached text.
    pub title: Option<String>,
    /// The title's rich body (`c:tx/c:rich`).
    pub title_rich: Option<&'a a::TextBody>,
    /// Whether the chart states a `c:title`, with or without its own text.
    pub title_stated: bool,
    /// The chart space's `c:lang`: the language its text was edited in.
    pub language: Option<String>,
    /// The first sub-chart is a 3D kind (`c:bar3DChart`, `c:line3DChart`, `c:area3DChart`,
    /// `c:pie3DChart`, `c:surface3DChart`).
    pub three_d: bool,
    pub series: Vec<ChartSeries<'a>>,
    /// The category labels, from the first series of the first sub-chart stating any; a
    /// multi-level axis gives its innermost level here.
    pub categories: Vec<String>,
    /// The cells the categories are read from, one for each, where they hold numbers, days among them.
    pub category_numbers: Option<CategoryNumbers>,
    /// The categories the series on the second pair of axes state, where the pair has a category axis and they are
    /// not the chart's own: that axis writes them where it is drawn.
    pub second_categories: Option<SecondCategories>,
    /// The outer levels of a multi-level category axis, innermost first, each label at
    /// the first point of the group it names.
    pub category_levels: Vec<Vec<ChartCategoryLabel>>,
    /// The point count a multi-level category cache states (`c:ptCount`): the last group
    /// of each outer level reaches it.
    pub category_level_count: Option<u32>,
    /// `c:barDir` of a bar chart (`col` where it states none).
    pub bar_direction: Option<BarDirection>,
    /// `c:holeSize` of a doughnut chart in percent (50 where it states none).
    pub hole_size: Option<f64>,
    pub radar_style: Option<RadarStyle>,
    pub of_pie_type: Option<OfPieType>,
    /// `c:secondPieSize` in percent (75 where it states none).
    pub second_pie_size: Option<f64>,
    /// `c:splitPos` as stated.
    pub split_pos: Option<f64>,
    pub legend: Option<ChartLegend<'a>>,
    /// The category axis; for a scatter or bubble chart, its first value axis (x).
    pub category_axis: Option<ChartAxis<'a>>,
    pub value_axis: Option<ChartAxis<'a>>,
    pub secondary_value_axis: Option<ChartAxis<'a>>,
    /// The category axis the secondary sub-charts lay along, when it is not the primary.
    pub secondary_category_axis: Option<ChartAxis<'a>>,
    /// The first sub-chart's `c:dLbls`.
    pub data_labels: Option<ChartDataLabels<'a>>,
    /// More than one sub-chart.
    pub is_combo: bool,
    /// Each sub-chart of a combo chart; empty otherwise.
    pub sub_charts: Vec<ChartSubChart<'a>>,
    pub grouping: Option<ChartGrouping>,
    pub vary_colors: Option<bool>,
    /// Accents 1 to 6 under the slide's theme and colour map.
    pub theme_accents: Vec<Rgb>,
    /// `tx1` under the slide's theme and colour map.
    pub theme_text_color: Option<Rgb>,
    /// The theme's `dk1`, whatever the slide's colour map says.
    pub theme_dark_color: Option<Rgb>,
    /// The theme's minor Latin face.
    pub theme_minor_font: Option<String>,
    /// The theme's minor East Asian face, where it names one.
    pub theme_minor_font_ea: Option<String>,
    /// The theme's minor face of each script it names.
    pub theme_minor_script_fonts: BTreeMap<String, String>,
    pub gap_width: Option<f64>,
    pub overlap: Option<f64>,
    /// `c:gapDepth` of a 3D chart in percent.
    pub gap_depth: Option<f64>,
    pub first_slice_angle: Option<u32>,
    pub scatter_style: Option<ScatterStyle>,
    /// `c:shape` of a 3D bar chart.
    pub bar_shape: Option<BarShape>,
    /// `c:wireframe` of a surface chart.
    pub wireframe: Option<bool>,
    /// `c:bandFmts` of a surface chart.
    pub band_formats: Vec<ChartBandFormat<'a>>,
    pub bubble_scale: Option<f64>,
    pub show_negative_bubbles: Option<bool>,
    pub bubble_size_represents: Option<BubbleSizeRepresents>,
    pub split_type: Option<OfPieSplitType>,
    pub custom_split: Vec<u32>,
    /// Any sub-chart's `c:dropLines`.
    pub drop_lines: Option<ChartLines<'a>>,
    /// Any sub-chart's `c:hiLowLines`.
    pub hi_low_lines: Option<ChartLines<'a>>,
    /// The first sub-chart's first `c:serLines`.
    pub series_lines: Option<ChartLines<'a>>,
    /// Any sub-chart's `c:upDownBars`.
    pub up_down_bars: Option<ChartUpDownBars<'a>>,
    /// The built-in chart style (`c:style`, 1 to 48).
    pub style: Option<u32>,
    pub rounded_corners: Option<bool>,
    pub date_1904: Option<bool>,
    /// The chart space's `c:txPr`.
    pub text_properties: Option<&'a a::TextBody>,
    pub auto_title_deleted: Option<bool>,
    /// `c:dispBlanksAs`: what a chart draws at a blank.
    pub display_blanks_as: Option<DisplayBlanksAs>,
    /// `c16r3:dispNaAsBlank`: a point of a cell holding `#N/A` is drawn as a blank is.
    pub not_available_as_blank: Option<bool>,
    pub show_data_labels_over_max: Option<bool>,
    pub view_3d: Option<ChartView3d>,
    pub floor: Option<ChartSurface<'a>>,
    pub back_wall: Option<ChartSurface<'a>>,
    pub side_wall: Option<ChartSurface<'a>>,
    pub series_axis: Option<ChartAxis<'a>>,
    /// The chart space's `c:spPr`.
    pub space: ShapeLook<'a>,
    /// The plot area's `c:spPr`.
    pub plot_area: ShapeLook<'a>,
    pub plot_area_layout: Option<ManualLayout>,
    pub title_layout: Option<ManualLayout>,
    pub title_text_properties: Option<&'a a::TextBody>,
    pub title_overlay: Option<bool>,
    /// The title's `c:spPr`: its box's fill and border.
    pub title_look: ShapeLook<'a>,
    pub data_table: Option<ChartDataTable<'a>>,
}

impl ChartData<'_> {
    /// Whether the chart draws its series as lines ([`ChartType::draws_lines`]); a combined chart
    /// as its first sub-chart does.
    pub fn draws_lines(&self) -> bool {
        self.chart_type.draws_lines(self.three_d, self.radar_style)
    }

    /// The names of the points of the first series, one for each of its values: those the caches the
    /// categories are read from give, each empty where they hold none, and the points' own numbers
    /// from 1 where no series states any.
    pub fn point_names(&self) -> Vec<PointName> {
        let count = self.series.first().map_or(0, |series| series.values.len());
        point_names(self.series.iter().map(|series| series.across), count)
    }

    /// The names of the categories, each after the names of the groups it stands in, the outermost
    /// first and a blank between two: what a category is called where no row of the groups' names
    /// stands beside its own.
    pub fn grouped_names(&self) -> Vec<String> {
        under(self.categories.clone(), &self.category_levels)
    }
}

/// What a chart element's `c:spPr` states, each part `None` where it states none.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ShapeLook<'a> {
    pub fill: Option<Fill<'a>>,
    pub line: Option<&'a a::LineProperties>,
    pub effects: Option<Effects<'a>>,
    /// The camera and the light the element is seen under (`a:scene3d`).
    pub scene: Option<&'a a::Scene3D>,
    /// The bevels and the depth of the element itself (`a:sp3d`).
    pub solid: Option<&'a a::Shape3D>,
}

macro_rules! look_from {
    ($props:ty, $fill:ty, $effects:ty) => {
        impl<'a> From<&'a $props> for ShapeLook<'a> {
            fn from(sp: &'a $props) -> Self {
                type F = $fill;
                type E = $effects;
                let fill = sp.choice_2.as_ref().map(|c| match c {
                    F::NoFill(_) => Fill::None,
                    F::SolidFill(f) => Fill::Solid(f),
                    F::GradFill(f) => Fill::Gradient(f),
                    F::BlipFill(f) => Fill::Picture(f),
                    F::PattFill(f) => Fill::Pattern(f),
                    F::GrpFill(_) => Fill::Group,
                });
                let effects = sp.choice_3.as_ref().map(|c| match c {
                    E::EffectLst(l) => Effects::List(l),
                    E::EffectDag(d) => Effects::Container(d),
                });
                ShapeLook {
                    fill,
                    line: sp.ln.as_deref(),
                    effects,
                    scene: sp.scene3d.as_deref(),
                    solid: sp.sp3d.as_deref(),
                }
            }
        }
    };
}

look_from!(
    a::ShapeProperties,
    a::ShapePropertiesChoice2Choice,
    a::ShapePropertiesChoice3Choice
);
look_from!(
    a::ChartShapeProperties,
    a::ChartShapePropertiesChoice2Choice,
    a::ChartShapePropertiesChoice3Choice
);

impl<'a> ShapeLook<'a> {
    /// What `sp`, where stated, states.
    pub fn of<P>(sp: Option<&'a P>) -> Self
    where
        &'a P: Into<ShapeLook<'a>>,
    {
        sp.map(Into::into).unwrap_or_default()
    }

    /// Whether a fill of any kind is stated.
    pub fn states_fill(&self) -> bool {
        self.fill.is_some()
    }
}

/// `c:barDir`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarDirection {
    Col,
    Bar,
}

/// `c:grouping` of a bar, line or area chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartGrouping {
    Standard,
    Clustered,
    Stacked,
    PercentStacked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScatterStyle {
    None,
    Line,
    LineMarker,
    Marker,
    Smooth,
    SmoothMarker,
}

/// `c:shape` of a 3D bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarShape {
    Cone,
    ConeToMax,
    Box,
    Cylinder,
    Pyramid,
    PyramidToMax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleSizeRepresents {
    Area,
    Width,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfPieSplitType {
    Auto,
    Custom,
    Percent,
    Position,
    Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayBlanksAs {
    Span,
    Gap,
    Zero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadarStyle {
    Standard,
    Marker,
    Filled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfPieType {
    Pie,
    Bar,
}

/// A `CT_ChartLines`: drop lines, high-low lines, series lines, leader lines.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChartLines<'a> {
    pub line: Option<&'a a::LineProperties>,
}

/// `c:upDownBars`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartUpDownBars<'a> {
    pub gap_width: Option<f64>,
    pub up_bars: Option<ChartSurface<'a>>,
    pub down_bars: Option<ChartSurface<'a>>,
}

/// A surface: a floor or wall, an up or down bar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartSurface<'a> {
    /// `c:thickness` in percent.
    pub thickness: Option<u32>,
    pub look: ShapeLook<'a>,
    pub picture_options: Option<ChartPictureOptions>,
}

/// One `c:bandFmt` of a surface chart.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartBandFormat<'a> {
    pub idx: u32,
    pub look: ShapeLook<'a>,
}

/// `c:view3D`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChartView3d {
    pub rotation_x: Option<i32>,
    pub rotation_y: Option<u32>,
    pub depth_percent: Option<u32>,
    pub right_angle_axes: Option<bool>,
    pub perspective: Option<u32>,
    pub height_percent: Option<u32>,
}

/// `c:pictureOptions`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChartPictureOptions {
    pub apply_to_front: Option<bool>,
    pub apply_to_sides: Option<bool>,
    pub apply_to_end: Option<bool>,
    pub format: Option<PictureFormat>,
    pub stack_unit: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureFormat {
    Stretch,
    Stack,
    StackScale,
}

/// `c:dTable`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartDataTable<'a> {
    pub show_horizontal_border: Option<bool>,
    pub show_vertical_border: Option<bool>,
    pub show_outline: Option<bool>,
    pub show_legend_keys: Option<bool>,
    pub line: Option<&'a a::LineProperties>,
    pub text_properties: Option<&'a a::TextBody>,
}

/// The categories of a second pair of axes, as many as the chart has.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SecondCategories {
    pub labels: Vec<String>,
    /// The cells they are read from, one for each, where they hold numbers.
    pub numbers: Option<CategoryNumbers>,
}

/// `c:manualLayout`: where an element stands, as fractions of the chart space.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ManualLayout {
    pub target: Option<LayoutTarget>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub x_mode: Option<LayoutMode>,
    pub y_mode: Option<LayoutMode>,
    pub width_mode: Option<LayoutMode>,
    pub height_mode: Option<LayoutMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutTarget {
    Inner,
    Outer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Edge,
    Factor,
}

/// One sub-chart of a combo chart.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSubChart<'a> {
    pub chart_type: ChartType,
    pub axis_group: AxisGroup,
    pub grouping: Option<ChartGrouping>,
    pub bar_direction: Option<BarDirection>,
    pub gap_width: Option<f64>,
    pub overlap: Option<f64>,
    /// The sub-chart's own `c:dropLines`.
    pub drop_lines: Option<ChartLines<'a>>,
    /// Its own `c:hiLowLines`.
    pub hi_low_lines: Option<ChartLines<'a>>,
    /// Its own `c:upDownBars`.
    pub up_down_bars: Option<ChartUpDownBars<'a>>,
    /// Its own first `c:serLines`.
    pub series_lines: Option<ChartLines<'a>>,
}

impl ChartSubChart<'_> {
    /// A sub-chart of `chart_type` on `axis_group` that states nothing more.
    #[must_use]
    pub const fn of(chart_type: ChartType, axis_group: AxisGroup) -> Self {
        Self {
            chart_type,
            axis_group,
            grouping: None,
            bar_direction: None,
            gap_width: None,
            overlap: None,
            drop_lines: None,
            hi_low_lines: None,
            up_down_bars: None,
            series_lines: None,
        }
    }
}

/// Which axis pair a series is drawn against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AxisGroup {
    #[default]
    Primary,
    Secondary,
}
