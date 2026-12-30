//! Schema values read into the chart's own: a token the schema does not list reads as
//! not stated, as SlideGlance 1's reader read it.

use crate::chart::axis::NumberFormat;
use crate::chart::axis::{
    AxisCrosses, AxisPosition, BuiltInUnit, CrossBetween, LabelAlign, TickLabelPosition, TickMark,
    TimeUnit,
};
use crate::chart::data::{
    BarDirection, BarShape, BubbleSizeRepresents, ChartGrouping, ChartPictureOptions,
    DisplayBlanksAs, LayoutMode, LayoutTarget, ManualLayout, OfPieSplitType, OfPieType,
    PictureFormat, RadarStyle, ScatterStyle,
};
use crate::chart::labels::{LabelPosition, LegendPosition};
use crate::chart::series::{
    ErrorBarDirection, ErrorBarType, ErrorValueType, MarkerSymbol, TrendlineType,
};
use crate::schema::c;

use super::group::GroupingToken;

/// A `CT_Boolean`: present with no `@val` is `true`, the schema's default.
pub(super) fn flag(b: Option<&c::Boolean>) -> Option<bool> {
    b.map(|b| b.val.unwrap_or(true))
}

/// A whole percent (`c:ST_GapAmount` and kin) as a number.
pub(super) fn percent(v: Option<typecore_ooxml::value::WholePercent>) -> Option<f64> {
    v.map(|p| p.0 as f64)
}

pub(super) fn unsigned(v: Option<&c::UnsignedInt>) -> Option<u32> {
    v.and_then(|v| v.val).and_then(|v| u32::try_from(v).ok())
}

pub(super) fn double(v: Option<&c::Double>) -> Option<f64> {
    v.and_then(|v| v.val).map(f64::from)
}

macro_rules! token {
    ($fn:ident, $schema:ty, $model:ty, { $($from:ident => $to:expr),+ $(,)? }) => {
        pub(super) fn $fn(v: Option<&$schema>) -> Option<$model> {
            type S = $schema;
            match v? {
                $(S::$from => Some($to),)+
                S::Unknown(_) => None,
            }
        }
    };
}

token!(bar_direction, c::BarDir2, BarDirection, { Bar => BarDirection::Bar, Col => BarDirection::Col });
token!(radar_style, c::RadarStyle2, RadarStyle, {
    Standard => RadarStyle::Standard, Marker => RadarStyle::Marker, Filled => RadarStyle::Filled,
});
token!(of_pie_type, c::OfPieType2, OfPieType, { Pie => OfPieType::Pie, Bar => OfPieType::Bar });
token!(scatter_style, c::ScatterStyle2, ScatterStyle, {
    None => ScatterStyle::None, Line => ScatterStyle::Line, LineMarker => ScatterStyle::LineMarker,
    Marker => ScatterStyle::Marker, Smooth => ScatterStyle::Smooth,
    SmoothMarker => ScatterStyle::SmoothMarker,
});
token!(split_type, c::SplitType2, OfPieSplitType, {
    Auto => OfPieSplitType::Auto, Cust => OfPieSplitType::Custom,
    Percent => OfPieSplitType::Percent, Pos => OfPieSplitType::Position,
    Val => OfPieSplitType::Value,
});
token!(size_represents, c::SizeRepresents2, BubbleSizeRepresents, {
    Area => BubbleSizeRepresents::Area, W => BubbleSizeRepresents::Width,
});
token!(display_blanks_as, c::DispBlanksAs2, DisplayBlanksAs, {
    Span => DisplayBlanksAs::Span, Gap => DisplayBlanksAs::Gap, Zero => DisplayBlanksAs::Zero,
});
token!(bar_shape, c::Shape2, BarShape, {
    Cone => BarShape::Cone, ConeToMax => BarShape::ConeToMax, Box => BarShape::Box,
    Cylinder => BarShape::Cylinder, Pyramid => BarShape::Pyramid,
    PyramidToMax => BarShape::PyramidToMax,
});
token!(picture_format, c::PictureFormat2, PictureFormat, {
    Stretch => PictureFormat::Stretch, Stack => PictureFormat::Stack,
    StackScale => PictureFormat::StackScale,
});
token!(layout_target, c::LayoutTarget2, LayoutTarget, {
    Inner => LayoutTarget::Inner, Outer => LayoutTarget::Outer,
});
token!(layout_mode, c::LayoutMode2, LayoutMode, {
    Edge => LayoutMode::Edge, Factor => LayoutMode::Factor,
});
token!(marker_symbol, c::MarkerStyle2, MarkerSymbol, {
    Circle => MarkerSymbol::Circle, Dash => MarkerSymbol::Dash, Diamond => MarkerSymbol::Diamond,
    Dot => MarkerSymbol::Dot, None => MarkerSymbol::None, Picture => MarkerSymbol::Picture,
    Plus => MarkerSymbol::Plus, Square => MarkerSymbol::Square, Star => MarkerSymbol::Star,
    Triangle => MarkerSymbol::Triangle, X => MarkerSymbol::X, Auto => MarkerSymbol::Auto,
});
token!(error_direction, c::ErrDir2, ErrorBarDirection, {
    X => ErrorBarDirection::X, Y => ErrorBarDirection::Y,
});
token!(error_bar_type, c::ErrBarType2, ErrorBarType, {
    Both => ErrorBarType::Both, Minus => ErrorBarType::Minus, Plus => ErrorBarType::Plus,
});
token!(error_value_type, c::ErrValType2, ErrorValueType, {
    Cust => ErrorValueType::Custom, FixedVal => ErrorValueType::FixedValue,
    Percentage => ErrorValueType::Percentage, StdDev => ErrorValueType::StandardDeviation,
    StdErr => ErrorValueType::StandardError,
});
token!(trendline_type, c::TrendlineType2, TrendlineType, {
    Exp => TrendlineType::Exp, Linear => TrendlineType::Linear, Log => TrendlineType::Log,
    MovingAvg => TrendlineType::MovingAvg, Poly => TrendlineType::Poly,
    Power => TrendlineType::Power,
});
token!(tick_mark, c::TickMark2, TickMark, {
    Cross => TickMark::Cross, In => TickMark::In, None => TickMark::None, Out => TickMark::Out,
});
token!(tick_label_position, c::TickLblPos2, TickLabelPosition, {
    High => TickLabelPosition::High, Low => TickLabelPosition::Low,
    NextTo => TickLabelPosition::NextTo, None => TickLabelPosition::None,
});
token!(axis_position, c::AxPos2, AxisPosition, {
    B => AxisPosition::Bottom, L => AxisPosition::Left, R => AxisPosition::Right,
    T => AxisPosition::Top,
});
token!(label_align, c::LblAlgn2, LabelAlign, {
    Ctr => LabelAlign::Ctr, L => LabelAlign::L, R => LabelAlign::R,
});
token!(crosses, c::Crosses2, AxisCrosses, {
    AutoZero => AxisCrosses::AutoZero, Max => AxisCrosses::Max, Min => AxisCrosses::Min,
});
token!(cross_between, c::CrossBetween2, CrossBetween, {
    Between => CrossBetween::Between, MidCat => CrossBetween::MidCat,
});
token!(built_in_unit, c::BuiltInUnit2, BuiltInUnit, {
    Hundreds => BuiltInUnit::Hundreds, Thousands => BuiltInUnit::Thousands,
    TenThousands => BuiltInUnit::TenThousands, HundredThousands => BuiltInUnit::HundredThousands,
    Millions => BuiltInUnit::Millions, TenMillions => BuiltInUnit::TenMillions,
    HundredMillions => BuiltInUnit::HundredMillions, Billions => BuiltInUnit::Billions,
    Trillions => BuiltInUnit::Trillions,
});
token!(time_unit, c::TimeUnit2, TimeUnit, {
    Days => TimeUnit::Days, Months => TimeUnit::Months, Years => TimeUnit::Years,
});
token!(label_position, c::DLblPos2, LabelPosition, {
    OutEnd => LabelPosition::OutEnd, InEnd => LabelPosition::InEnd, Ctr => LabelPosition::Ctr,
    InBase => LabelPosition::InBase, T => LabelPosition::T, B => LabelPosition::B,
    L => LabelPosition::L, R => LabelPosition::R, BestFit => LabelPosition::BestFit,
});
token!(legend_position, c::LegendPos2, LegendPosition, {
    B => LegendPosition::B, Tr => LegendPosition::Tr, L => LegendPosition::L,
    R => LegendPosition::R, T => LegendPosition::T,
});

/// `c:orientation`: `maxMin` is the reversed axis.
pub(super) fn reversed(v: Option<&c::Orientation2>) -> Option<bool> {
    match v? {
        c::Orientation2::MaxMin => Some(true),
        c::Orientation2::MinMax => Some(false),
        c::Orientation2::Unknown(_) => None,
    }
}

/// A group's `c:grouping`, whichever token type its kind states it in.
pub(super) fn grouping(g: Option<GroupingToken<'_>>) -> Option<ChartGrouping> {
    match g? {
        GroupingToken::Bar(b) => match b.val.as_ref()? {
            c::BarGrouping2::PercentStacked => Some(ChartGrouping::PercentStacked),
            c::BarGrouping2::Clustered => Some(ChartGrouping::Clustered),
            c::BarGrouping2::Standard => Some(ChartGrouping::Standard),
            c::BarGrouping2::Stacked => Some(ChartGrouping::Stacked),
            c::BarGrouping2::Unknown(_) => None,
        },
        GroupingToken::Other(o) => match o.val.as_ref()? {
            c::Grouping2::PercentStacked => Some(ChartGrouping::PercentStacked),
            c::Grouping2::Standard => Some(ChartGrouping::Standard),
            c::Grouping2::Stacked => Some(ChartGrouping::Stacked),
            c::Grouping2::Unknown(_) => None,
        },
    }
}

pub(super) fn picture_options(p: &c::PictureOptions) -> ChartPictureOptions {
    ChartPictureOptions {
        apply_to_front: flag(p.apply_to_front.as_deref()),
        apply_to_sides: flag(p.apply_to_sides.as_deref()),
        apply_to_end: flag(p.apply_to_end.as_deref()),
        format: picture_format(p.picture_format.as_deref().and_then(|f| f.val.as_ref())),
        stack_unit: p
            .picture_stack_unit
            .as_deref()
            .and_then(|u| u.val)
            .map(f64::from),
    }
}

/// `c:layout`'s `c:manualLayout`, or `None` for an automatic layout.
pub(super) fn manual_layout(layout: Option<&c::Layout>) -> Option<ManualLayout> {
    let m = layout?.manual_layout.as_deref()?;
    let mode = |v: Option<&c::LayoutMode>| layout_mode(v.and_then(|m| m.val.as_ref()));
    Some(ManualLayout {
        target: layout_target(m.layout_target.as_deref().and_then(|t| t.val.as_ref())),
        x: double(m.x.as_deref()),
        y: double(m.y.as_deref()),
        width: double(m.w.as_deref()),
        height: double(m.h.as_deref()),
        x_mode: mode(m.x_mode.as_deref()),
        y_mode: mode(m.y_mode.as_deref()),
        width_mode: mode(m.w_mode.as_deref()),
        height_mode: mode(m.h_mode.as_deref()),
    })
}

/// The most characters of a cell's number format, as Excel holds it.
const FORMAT_CHARACTERS: usize = 255;

/// `code` where a cell can hold it. One that is empty or longer writes its numbers by `General`, as a cell stating none
/// does.
pub(crate) fn cell_format(code: Option<&str>) -> Option<String> {
    let held = |code: &&str| !code.is_empty() && code.chars().nth(FORMAT_CHARACTERS).is_none();
    code.filter(held).map(str::to_owned)
}

/// What `n` states: `General` where its code is missing or longer than a cell holds. An empty code is one of its own,
/// which writes nothing.
pub(super) fn number_format(n: &c::NumFmt) -> NumberFormat {
    let empty = n.format_code.as_deref() == Some("");
    let general = if empty { "" } else { "General" };
    NumberFormat {
        format_code: cell_format(n.format_code.as_deref()).unwrap_or_else(|| general.to_owned()),
        source_linked: n.source_linked,
    }
}
