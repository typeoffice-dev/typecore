//! Axes read into [`ChartAxis`]: the four axis elements declare the same fields with
//! a few of their own, read here through one view.

use crate::chart::axis::{AxisKind, ChartAxis, DisplayUnits, DisplayUnitsLabel};
use crate::chart::data::ShapeLook;
use crate::chart::labels::stated_turn;
use crate::schema::{a, c};

use super::cache::{plain_text, rich};
use super::tokens::{
    axis_position, built_in_unit, cross_between, crosses, double, flag, label_align, manual_layout,
    number_format, reversed, tick_label_position, tick_mark, time_unit,
};

/// The fields every axis element declares, and the ones some do.
#[derive(Default)]
pub(super) struct AxisView<'a> {
    pub id: Option<i64>,
    /// `c:crossAx`: the id of the axis this one crosses.
    pub cross_ax: Option<i64>,
    /// Its place among the axes of the plot area.
    pub order: usize,
    pub scaling: Option<&'a c::Scaling>,
    pub delete: Option<&'a c::Boolean>,
    pub major_gridlines: Option<&'a c::ChartLines>,
    pub minor_gridlines: Option<&'a c::ChartLines>,
    pub title: Option<&'a c::Title>,
    pub num_fmt: Option<&'a c::NumFmt>,
    pub major_tick_mark: Option<&'a c::TickMark>,
    pub minor_tick_mark: Option<&'a c::TickMark>,
    pub tick_lbl_pos: Option<&'a c::TickLblPos>,
    pub ax_pos: Option<&'a c::AxPos>,
    pub sp_pr: Option<&'a a::ChartShapeProperties>,
    pub tx_pr: Option<&'a a::TextBody>,
    pub crosses: Option<&'a c::Crosses>,
    pub crosses_at: Option<&'a c::Double>,
    pub cross_between: Option<&'a c::CrossBetween>,
    pub major_unit: Option<&'a c::AxisUnit>,
    pub minor_unit: Option<&'a c::AxisUnit>,
    pub disp_units: Option<&'a c::DispUnits>,
    pub tick_lbl_skip: Option<&'a c::Skip>,
    pub tick_mark_skip: Option<&'a c::Skip>,
    pub lbl_algn: Option<&'a c::LblAlgn>,
    pub lbl_offset: Option<&'a c::LblOffset>,
    pub no_multi_lvl_lbl: Option<&'a c::Boolean>,
    pub auto: Option<&'a c::Boolean>,
    pub base_time_unit: Option<&'a c::TimeUnit>,
    pub major_time_unit: Option<&'a c::TimeUnit>,
    pub minor_time_unit: Option<&'a c::TimeUnit>,
}

macro_rules! common {
    ($ax:expr, $order:expr, $choice:ty) => {{
        let ax = $ax;
        type C = $choice;
        let (crosses, crosses_at) = match ax.choice.as_ref() {
            Some(C::Crosses(c)) => (Some(&**c), None),
            Some(C::CrossesAt(d)) => (None, Some(&**d)),
            None => (None, None),
        };
        AxisView {
            id: ax.ax_id.as_deref().and_then(|i| i.val),
            cross_ax: ax.cross_ax.as_deref().and_then(|i| i.val),
            order: $order,
            scaling: ax.scaling.as_deref(),
            delete: ax.delete.as_deref(),
            major_gridlines: ax.major_gridlines.as_deref(),
            minor_gridlines: ax.minor_gridlines.as_deref(),
            title: ax.title.as_deref(),
            num_fmt: ax.num_fmt.as_deref(),
            major_tick_mark: ax.major_tick_mark.as_deref(),
            minor_tick_mark: ax.minor_tick_mark.as_deref(),
            tick_lbl_pos: ax.tick_lbl_pos.as_deref(),
            ax_pos: ax.ax_pos.as_deref(),
            sp_pr: ax.sp_pr.as_deref(),
            tx_pr: ax.tx_pr.as_deref(),
            crosses,
            crosses_at,
            ..AxisView::default()
        }
    }};
}

/// The most axes of a kind that are read. A chart draws two pairs of them and a series axis; each
/// sub-chart looks its own up among all.
const MOST_OF_A_KIND: usize = 64;

/// The axes of `plot` written as `kind`'s element, in the order written, up to
/// [`MOST_OF_A_KIND`].
pub(super) fn axes_of(plot: &c::PlotArea, kind: AxisKind) -> Vec<AxisView<'_>> {
    use c::PlotAreaChoice2Choice as P;
    plot.choice_2
        .iter()
        .enumerate()
        .filter_map(|(order, choice)| match (choice, kind) {
            (P::ValAx(ax), AxisKind::Value) => Some(AxisView {
                cross_between: ax.cross_between.as_deref(),
                major_unit: ax.major_unit.as_deref(),
                minor_unit: ax.minor_unit.as_deref(),
                disp_units: ax.disp_units.as_deref(),
                ..common!(ax, order, c::ValAxChoiceChoice)
            }),
            (P::CatAx(ax), AxisKind::Category) => Some(AxisView {
                lbl_algn: ax.lbl_algn.as_deref(),
                lbl_offset: ax.lbl_offset.as_deref(),
                tick_lbl_skip: ax.tick_lbl_skip.as_deref(),
                tick_mark_skip: ax.tick_mark_skip.as_deref(),
                no_multi_lvl_lbl: ax.no_multi_lvl_lbl.as_deref(),
                auto: ax.auto.as_deref(),
                ..common!(ax, order, c::CatAxChoiceChoice)
            }),
            (P::DateAx(ax), AxisKind::Date) => Some(AxisView {
                lbl_offset: ax.lbl_offset.as_deref(),
                major_unit: ax.major_unit.as_deref(),
                minor_unit: ax.minor_unit.as_deref(),
                base_time_unit: ax.base_time_unit.as_deref(),
                major_time_unit: ax.major_time_unit.as_deref(),
                minor_time_unit: ax.minor_time_unit.as_deref(),
                auto: ax.auto.as_deref(),
                ..common!(ax, order, c::DateAxChoiceChoice)
            }),
            (P::SerAx(ax), AxisKind::Series) => Some(AxisView {
                tick_lbl_skip: ax.tick_lbl_skip.as_deref(),
                tick_mark_skip: ax.tick_mark_skip.as_deref(),
                ..common!(ax, order, c::SerAxChoiceChoice)
            }),
            _ => None,
        })
        .take(MOST_OF_A_KIND)
        .collect()
}

/// The id of the first axis `plot` writes.
pub(super) fn first_axis(plot: &c::PlotArea) -> Option<i64> {
    use c::PlotAreaChoice2Choice as P;
    let id = plot.choice_2.first().and_then(|choice| match choice {
        P::ValAx(ax) => ax.ax_id.as_deref(),
        P::CatAx(ax) => ax.ax_id.as_deref(),
        P::DateAx(ax) => ax.ax_id.as_deref(),
        P::SerAx(ax) => ax.ax_id.as_deref(),
    });
    id.and_then(|id| id.val)
}

/// The axis `view` describes, read as an axis of `kind` (an x-y chart's first value axis
/// is read as its category axis would be, keeping its kind).
pub(super) fn axis<'a>(view: &AxisView<'a>, kind: AxisKind) -> ChartAxis<'a> {
    let scaling = view.scaling;
    let skip = |s: Option<&c::Skip>| s.and_then(|s| s.val).and_then(|v| u32::try_from(v).ok());
    ChartAxis {
        id: view.id,
        crossed: view.cross_ax,
        order: view.order,
        title: view
            .title
            .and_then(|t| t.tx.as_deref())
            .and_then(plain_text),
        title_rich: rich(view.title.and_then(|t| t.tx.as_deref())),
        major_gridlines: view.major_gridlines.is_some(),
        minor_gridlines: view.minor_gridlines.is_some(),
        major_tick_mark: tick_mark(view.major_tick_mark.and_then(|t| t.val.as_ref())),
        kind,
        auto: flag(view.auto),
        minor_tick_mark: tick_mark(view.minor_tick_mark.and_then(|t| t.val.as_ref())),
        delete: flag(view.delete),
        tick_label_position: tick_label_position(view.tick_lbl_pos.and_then(|t| t.val.as_ref())),
        position: axis_position(view.ax_pos.and_then(|p| p.val.as_ref())),
        min: scaling.and_then(|s| double(s.min.as_deref())),
        max: scaling.and_then(|s| double(s.max.as_deref())),
        log_base: scaling
            .and_then(|s| s.log_base.as_deref())
            .and_then(|l| l.val)
            .map(f64::from),
        reverse_order: scaling
            .and_then(|s| s.orientation.as_deref())
            .and_then(|o| reversed(o.val.as_ref())),
        major_unit: view.major_unit.and_then(|u| u.val).map(f64::from),
        minor_unit: view.minor_unit.and_then(|u| u.val).map(f64::from),
        cross_between: cross_between(view.cross_between.and_then(|c| c.val.as_ref())),
        crosses: crosses(view.crosses.and_then(|c| c.val.as_ref())),
        crosses_at: double(view.crosses_at),
        number_format: view.num_fmt.map(number_format),
        display_units: view.disp_units.map(display_units),
        tick_label_skip: skip(view.tick_lbl_skip),
        tick_mark_skip: skip(view.tick_mark_skip),
        no_multi_level_labels: flag(view.no_multi_lvl_lbl),
        base_time_unit: time_unit(view.base_time_unit.and_then(|t| t.val.as_ref())),
        major_time_unit: time_unit(view.major_time_unit.and_then(|t| t.val.as_ref())),
        minor_time_unit: time_unit(view.minor_time_unit.and_then(|t| t.val.as_ref())),
        text_properties: view.tx_pr,
        line: view.sp_pr.and_then(|sp| sp.ln.as_deref()),
        major_gridline: view
            .major_gridlines
            .and_then(|g| g.sp_pr.as_deref())
            .and_then(|sp| sp.ln.as_deref()),
        minor_gridline: view
            .minor_gridlines
            .and_then(|g| g.sp_pr.as_deref())
            .and_then(|sp| sp.ln.as_deref()),
        title_layout: manual_layout(view.title.and_then(|t| t.layout.as_deref())),
        title_text_properties: view.title.and_then(|t| t.tx_pr.as_deref()),
        title_look: ShapeLook::of(view.title.and_then(|t| t.sp_pr.as_deref())),
        title_rotation: view.title.and_then(title_rotation),
        label_align: label_align(view.lbl_algn.and_then(|a| a.val.as_ref())),
        label_offset: view
            .lbl_offset
            .and_then(|o| o.val)
            .and_then(|o| u32::try_from(o.0).ok()),
    }
}

fn display_units(d: &c::DispUnits) -> DisplayUnits<'_> {
    let (built_in, custom) = match d.choice.as_ref() {
        Some(c::DispUnitsChoiceChoice::BuiltInUnit(b)) => (built_in_unit(b.val.as_ref()), None),
        Some(c::DispUnitsChoiceChoice::CustUnit(u)) => (None, u.val.map(f64::from)),
        None => (None, None),
    };
    DisplayUnits {
        built_in,
        custom,
        label: d.disp_units_lbl.as_deref().map(|l| DisplayUnitsLabel {
            text: l.tx.as_deref().and_then(plain_text),
            rich: rich(l.tx.as_deref()),
            layout: manual_layout(l.layout.as_deref()),
            text_properties: l.tx_pr.as_deref(),
            look: ShapeLook::of(l.sp_pr.as_deref()),
        }),
    }
}

/// The turn a title's body states in degrees: the rich body's `a:bodyPr @rot`, else its
/// `c:txPr`'s.
pub(super) fn title_rotation(title: &c::Title) -> Option<f64> {
    rich(title.tx.as_deref())
        .and_then(stated_turn)
        .or_else(|| title.tx_pr.as_deref().and_then(stated_turn))
}
