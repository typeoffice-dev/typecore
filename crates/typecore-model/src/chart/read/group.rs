//! The sub-charts of a plot area and their series, each kind's schema type read into one
//! shape: the schema declares a group and a series type per chart kind, and the reading
//! asks the same questions of all of them.

use crate::chart::data::ChartType;
use crate::schema::{a, c, c14, c15};

/// One `c:*Chart` of a plot area, its fields as the kind declares them.
#[derive(Default)]
pub(super) struct Group<'a> {
    pub kind: ChartType,
    /// The group is a 3D kind (`c:bar3DChart`, `c:line3DChart`, `c:area3DChart`,
    /// `c:pie3DChart`, `c:surface3DChart`).
    pub three_d: bool,
    pub series: Vec<Series<'a>>,
    pub grouping: Option<GroupingToken<'a>>,
    pub vary_colors: Option<&'a c::Boolean>,
    pub d_lbls: Option<&'a c::DLbls>,
    pub gap_width: Option<&'a c::GapAmount>,
    pub overlap: Option<&'a c::Overlap>,
    pub bar_dir: Option<&'a c::BarDir>,
    pub hole_size: Option<&'a c::HoleSize>,
    pub first_slice_ang: Option<&'a c::FirstSliceAng>,
    pub radar_style: Option<&'a c::RadarStyle>,
    pub scatter_style: Option<&'a c::ScatterStyle>,
    pub of_pie_type: Option<&'a c::OfPieType>,
    pub split_type: Option<&'a c::SplitType>,
    pub split_pos: Option<&'a c::Double>,
    pub cust_split: Option<&'a c::CustSplit>,
    pub second_pie_size: Option<&'a c::SecondPieSize>,
    pub ser_lines: Option<&'a c::ChartLines>,
    pub drop_lines: Option<&'a c::ChartLines>,
    pub hi_low_lines: Option<&'a c::ChartLines>,
    pub up_down_bars: Option<&'a c::UpDownBars>,
    pub bubble_scale: Option<&'a c::BubbleScale>,
    pub show_neg_bubbles: Option<&'a c::Boolean>,
    pub size_represents: Option<&'a c::SizeRepresents>,
    pub gap_depth: Option<&'a c::GapAmount>,
    pub shape: Option<&'a c::Shape>,
    pub wireframe: Option<&'a c::Boolean>,
    pub band_fmts: Option<&'a c::BandFmts>,
    pub ax_ids: Vec<i64>,
}

/// A group's `c:grouping`, which a bar chart states in its own token type.
#[derive(Clone, Copy)]
pub(super) enum GroupingToken<'a> {
    Bar(&'a c::BarGrouping),
    Other(&'a c::Grouping),
}

/// One `c:ser` of any kind.
#[derive(Default)]
pub(super) struct Series<'a> {
    pub idx: Option<&'a c::UnsignedInt>,
    pub order: Option<&'a c::UnsignedInt>,
    pub tx: Option<&'a c::SerTx>,
    pub sp_pr: Option<&'a a::ChartShapeProperties>,
    pub marker: Option<&'a c::Marker>,
    pub picture_options: Option<&'a c::PictureOptions>,
    pub d_pt: &'a [c::DPt],
    pub d_lbls: Option<&'a c::DLbls>,
    pub trendline: &'a [c::Trendline],
    pub err_bars: Vec<&'a c::ErrBars>,
    pub cat: Option<&'a c::AxDataSource>,
    pub val: Option<&'a c::NumDataSource>,
    pub x_val: Option<&'a c::AxDataSource>,
    pub y_val: Option<&'a c::NumDataSource>,
    pub bubble_size: Option<&'a c::NumDataSource>,
    pub smooth: Option<&'a c::Boolean>,
    pub explosion: Option<&'a c::UnsignedInt>,
    pub invert_if_negative: Option<&'a c::Boolean>,
    /// `c14:invertSolidFillFmt`: the solid fill of its bars below nought.
    pub inverted: Option<&'a c14::InvertSolidFillFmt>,
    pub shape: Option<&'a c::Shape>,
    pub bubble_3d: Option<&'a c::Boolean>,
    /// `c15:datalabelsRange`: the cells its labels may show.
    pub label_range: Option<&'a c15::SeriesDataLabelsRange>,
}

/// The `c15:datalabelsRange` the first extension of a series' list holding one states.
macro_rules! label_range {
    ($s:expr) => {
        $s.ext_lst
            .as_deref()
            .and_then(|l| l.ext.iter().find_map(|e| e.datalabels_range.as_deref()))
    };
}

/// The `c14:invertSolidFillFmt` the first extension of a series' list holding one states.
macro_rules! inverted {
    ($s:expr) => {
        $s.ext_lst.as_deref().and_then(|l| {
            l.ext
                .iter()
                .find_map(|e| e.invert_solid_fill_fmt.as_deref())
        })
    };
}

/// The most sub-charts of a chart that are read, and the most series of all of them together:
/// four times the 255 series Excel holds in a chart. Each series takes a row of the legend and
/// a place in every category whatever it states, so what a chart takes to draw grows with them.
const MAX_SERIES: usize = 1_024;

/// The sub-charts of `plot`, in the order written, up to [`MAX_SERIES`] series.
pub(super) fn groups(plot: &c::PlotArea) -> Vec<Group<'_>> {
    let mut left = MAX_SERIES;
    let read = plot.choice.iter().take(MAX_SERIES).map(|choice| {
        let group = group(choice, left);
        left -= group.series.len();
        group
    });
    read.collect()
}

/// The most axes a sub-chart names: a surface's three, which the others' two are within.
const MOST_AXES: usize = 3;

fn ids(ax_id: &[c::UnsignedInt]) -> Vec<i64> {
    ax_id.iter().filter_map(|a| a.val).take(MOST_AXES).collect()
}

/// One sub-chart with up to `most` of its series.
fn group(choice: &c::PlotAreaChoiceChoice, most: usize) -> Group<'_> {
    use c::PlotAreaChoiceChoice as P;
    match choice {
        P::BarChart(g) => Group {
            kind: ChartType::Bar,
            series: g.ser.iter().take(most).map(bar).collect(),
            grouping: g.grouping.as_deref().map(GroupingToken::Bar),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            gap_width: g.gap_width.as_deref(),
            overlap: g.overlap.as_deref(),
            bar_dir: g.bar_dir.as_deref(),
            ser_lines: g.ser_lines.first(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::Bar3DChart(g) => Group {
            three_d: true,
            kind: ChartType::Bar,
            series: g.ser.iter().take(most).map(bar).collect(),
            grouping: g.grouping.as_deref().map(GroupingToken::Bar),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            gap_width: g.gap_width.as_deref(),
            gap_depth: g.gap_depth.as_deref(),
            shape: g.shape.as_deref(),
            bar_dir: g.bar_dir.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::LineChart(g) => Group {
            kind: ChartType::Line,
            series: g.ser.iter().take(most).map(line).collect(),
            grouping: g.grouping.as_deref().map(GroupingToken::Other),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            drop_lines: g.drop_lines.as_deref(),
            hi_low_lines: g.hi_low_lines.as_deref(),
            up_down_bars: g.up_down_bars.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::Line3DChart(g) => Group {
            three_d: true,
            kind: ChartType::Line,
            series: g.ser.iter().take(most).map(line).collect(),
            grouping: g.grouping.as_deref().map(GroupingToken::Other),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            drop_lines: g.drop_lines.as_deref(),
            gap_depth: g.gap_depth.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::StockChart(g) => Group {
            kind: ChartType::Stock,
            series: g.ser.iter().take(most).map(line).collect(),
            d_lbls: g.d_lbls.as_deref(),
            drop_lines: g.drop_lines.as_deref(),
            hi_low_lines: g.hi_low_lines.as_deref(),
            up_down_bars: g.up_down_bars.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::AreaChart(g) => Group {
            kind: ChartType::Area,
            series: g.ser.iter().take(most).map(area).collect(),
            grouping: g.grouping.as_deref().map(GroupingToken::Other),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            drop_lines: g.drop_lines.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::Area3DChart(g) => Group {
            three_d: true,
            kind: ChartType::Area,
            series: g.ser.iter().take(most).map(area).collect(),
            grouping: g.grouping.as_deref().map(GroupingToken::Other),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            drop_lines: g.drop_lines.as_deref(),
            gap_depth: g.gap_depth.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::RadarChart(g) => Group {
            kind: ChartType::Radar,
            series: g.ser.iter().take(most).map(radar).collect(),
            radar_style: g.radar_style.as_deref(),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::ScatterChart(g) => Group {
            kind: ChartType::Scatter,
            series: g.ser.iter().take(most).map(scatter).collect(),
            scatter_style: g.scatter_style.as_deref(),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::PieChart(g) => Group {
            kind: ChartType::Pie,
            series: g.ser.iter().take(most).map(pie).collect(),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            first_slice_ang: g.first_slice_ang.as_deref(),
            ..Group::default()
        },
        P::Pie3DChart(g) => Group {
            three_d: true,
            kind: ChartType::Pie,
            series: g.ser.iter().take(most).map(pie).collect(),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            ..Group::default()
        },
        P::DoughnutChart(g) => Group {
            kind: ChartType::Doughnut,
            series: g.ser.iter().take(most).map(pie).collect(),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            first_slice_ang: g.first_slice_ang.as_deref(),
            hole_size: g.hole_size.as_deref(),
            ..Group::default()
        },
        P::OfPieChart(g) => Group {
            kind: ChartType::OfPie,
            series: g.ser.iter().take(most).map(pie).collect(),
            of_pie_type: g.of_pie_type.as_deref(),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            gap_width: g.gap_width.as_deref(),
            split_type: g.split_type.as_deref(),
            split_pos: g.split_pos.as_deref(),
            cust_split: g.cust_split.as_deref(),
            second_pie_size: g.second_pie_size.as_deref(),
            ser_lines: g.ser_lines.first(),
            ..Group::default()
        },
        P::SurfaceChart(g) => Group {
            kind: ChartType::Surface,
            series: g.ser.iter().take(most).map(surface).collect(),
            wireframe: g.wireframe.as_deref(),
            band_fmts: g.band_fmts.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::Surface3DChart(g) => Group {
            three_d: true,
            kind: ChartType::Surface,
            series: g.ser.iter().take(most).map(surface).collect(),
            wireframe: g.wireframe.as_deref(),
            band_fmts: g.band_fmts.as_deref(),
            vary_colors: g.vary_colors.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
        P::BubbleChart(g) => Group {
            kind: ChartType::Bubble,
            series: g.ser.iter().take(most).map(bubble).collect(),
            vary_colors: g.vary_colors.as_deref(),
            d_lbls: g.d_lbls.as_deref(),
            bubble_scale: g.bubble_scale.as_deref(),
            show_neg_bubbles: g.show_neg_bubbles.as_deref(),
            size_represents: g.size_represents.as_deref(),
            ax_ids: ids(&g.ax_id),
            ..Group::default()
        },
    }
}

fn bar(s: &c::BarSer) -> Series<'_> {
    Series {
        idx: s.idx.as_deref(),
        order: s.order.as_deref(),
        tx: s.tx.as_deref(),
        sp_pr: s.sp_pr.as_deref(),
        picture_options: s.picture_options.as_deref(),
        d_pt: &s.d_pt,
        d_lbls: s.d_lbls.as_deref(),
        trendline: &s.trendline,
        err_bars: s.err_bars.as_deref().into_iter().collect(),
        cat: s.cat.as_deref(),
        val: s.val.as_deref(),
        invert_if_negative: s.invert_if_negative.as_deref(),
        inverted: inverted!(s),
        shape: s.shape.as_deref(),
        label_range: label_range!(s),
        ..Series::default()
    }
}

fn line(s: &c::LineSer) -> Series<'_> {
    Series {
        idx: s.idx.as_deref(),
        order: s.order.as_deref(),
        tx: s.tx.as_deref(),
        sp_pr: s.sp_pr.as_deref(),
        marker: s.marker.as_deref(),
        picture_options: s.picture_options.as_deref(),
        d_pt: &s.d_pt,
        d_lbls: s.d_lbls.as_deref(),
        trendline: &s.trendline,
        err_bars: s.err_bars.as_deref().into_iter().collect(),
        cat: s.cat.as_deref(),
        val: s.val.as_deref(),
        smooth: s.smooth.as_deref(),
        label_range: label_range!(s),
        ..Series::default()
    }
}

fn area(s: &c::AreaSer) -> Series<'_> {
    Series {
        idx: s.idx.as_deref(),
        order: s.order.as_deref(),
        tx: s.tx.as_deref(),
        sp_pr: s.sp_pr.as_deref(),
        picture_options: s.picture_options.as_deref(),
        d_pt: &s.d_pt,
        d_lbls: s.d_lbls.as_deref(),
        trendline: &s.trendline,
        err_bars: s.err_bars.iter().collect(),
        cat: s.cat.as_deref(),
        val: s.val.as_deref(),
        label_range: label_range!(s),
        ..Series::default()
    }
}

fn radar(s: &c::RadarSer) -> Series<'_> {
    Series {
        idx: s.idx.as_deref(),
        order: s.order.as_deref(),
        tx: s.tx.as_deref(),
        sp_pr: s.sp_pr.as_deref(),
        marker: s.marker.as_deref(),
        picture_options: s.picture_options.as_deref(),
        d_pt: &s.d_pt,
        d_lbls: s.d_lbls.as_deref(),
        cat: s.cat.as_deref(),
        val: s.val.as_deref(),
        label_range: label_range!(s),
        ..Series::default()
    }
}

fn scatter(s: &c::ScatterSer) -> Series<'_> {
    Series {
        idx: s.idx.as_deref(),
        order: s.order.as_deref(),
        tx: s.tx.as_deref(),
        sp_pr: s.sp_pr.as_deref(),
        marker: s.marker.as_deref(),
        d_pt: &s.d_pt,
        d_lbls: s.d_lbls.as_deref(),
        trendline: &s.trendline,
        err_bars: s.err_bars.iter().collect(),
        x_val: s.x_val.as_deref(),
        y_val: s.y_val.as_deref(),
        smooth: s.smooth.as_deref(),
        label_range: label_range!(s),
        ..Series::default()
    }
}

fn pie(s: &c::PieSer) -> Series<'_> {
    Series {
        idx: s.idx.as_deref(),
        order: s.order.as_deref(),
        tx: s.tx.as_deref(),
        sp_pr: s.sp_pr.as_deref(),
        picture_options: s.picture_options.as_deref(),
        d_pt: &s.d_pt,
        d_lbls: s.d_lbls.as_deref(),
        cat: s.cat.as_deref(),
        val: s.val.as_deref(),
        explosion: s.explosion.as_deref(),
        label_range: label_range!(s),
        ..Series::default()
    }
}

fn surface(s: &c::SurfaceSer) -> Series<'_> {
    Series {
        idx: s.idx.as_deref(),
        order: s.order.as_deref(),
        tx: s.tx.as_deref(),
        sp_pr: s.sp_pr.as_deref(),
        picture_options: s.picture_options.as_deref(),
        cat: s.cat.as_deref(),
        val: s.val.as_deref(),
        bubble_3d: s.bubble3_d.as_deref(),
        ..Series::default()
    }
}

fn bubble(s: &c::BubbleSer) -> Series<'_> {
    Series {
        idx: s.idx.as_deref(),
        order: s.order.as_deref(),
        tx: s.tx.as_deref(),
        sp_pr: s.sp_pr.as_deref(),
        picture_options: s.picture_options.as_deref(),
        d_pt: &s.d_pt,
        d_lbls: s.d_lbls.as_deref(),
        trendline: &s.trendline,
        err_bars: s.err_bars.iter().collect(),
        x_val: s.x_val.as_deref(),
        y_val: s.y_val.as_deref(),
        bubble_size: s.bubble_size.as_deref(),
        invert_if_negative: s.invert_if_negative.as_deref(),
        inverted: inverted!(s),
        bubble_3d: s.bubble3_d.as_deref(),
        label_range: label_range!(s),
        ..Series::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_SERIES, c, groups};

    #[test]
    fn the_series_of_all_sub_charts_are_bounded_together() {
        let bars = |series: usize| {
            c::PlotAreaChoiceChoice::BarChart(Box::new(c::BarChart {
                ser: vec![c::BarSer::default(); series],
                ..c::BarChart::default()
            }))
        };
        let read = |series: &[usize]| {
            let plot = c::PlotArea {
                choice: series.iter().map(|n| bars(*n)).collect(),
                ..c::PlotArea::default()
            };
            groups(&plot)
                .iter()
                .map(|g| g.series.len())
                .collect::<Vec<_>>()
        };
        assert_eq!(read(&[3, 255]), [3, 255]);
        assert_eq!(read(&[600, 600, 600]), [600, MAX_SERIES - 600, 0]);
        assert_eq!(read(&vec![0; 5_000]).len(), MAX_SERIES);
    }
}
