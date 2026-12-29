//! A chart for an output of black and white alone: the fills its series state no colour for
//! are told apart by patterns, and what stands on them is ruled in black.
//!
//! Measured in PowerPoint 16.114 for Mac on slides printed in pure black and white: an
//! automatic fill takes the pattern of the place its colour would come from (the series'
//! `c:idx`, or the point's where the points vary), a shape stating no line is ruled in black
//! 0.75 pt wide, and the lines and markers of a series stating no colour are black.

use std::sync::LazyLock;

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::chart::{
    ChartData, ChartDataPoint, ChartSeries, ChartType, RadarStyle, ShapeLook,
};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::common::colors::{places_vary, varies_by_point};

/// How an automatic fill is drawn.
enum Automatic {
    Solid(a::SolidColorFillProperties),
    Pattern(a::PatternFillProperties),
}

impl Automatic {
    fn fill(&self) -> Fill<'_> {
        match self {
            Self::Solid(fill) => Fill::Solid(fill),
            Self::Pattern(fill) => Fill::Pattern(fill),
        }
    }
}

const BLACK: &str = "000000";
const WHITE: &str = "FFFFFF";

fn srgb(value: &str) -> Box<a::SRgbColor> {
    Box::new(a::SRgbColor {
        val: Some(value.to_owned()),
        ..a::SRgbColor::default()
    })
}

fn solid(value: &str) -> a::SolidColorFillProperties {
    a::SolidColorFillProperties {
        choice: Some(a::SolidColorFillPropertiesChoiceChoice::SrgbClr(srgb(
            value,
        ))),
        ..a::SolidColorFillProperties::default()
    }
}

fn color(value: &str) -> Option<Box<a::Color>> {
    Some(Box::new(a::Color {
        choice: Some(a::ColorChoiceChoice::SrgbClr(srgb(value))),
        ..a::Color::default()
    }))
}

fn pattern(preset: a::PresetPatternVal) -> Automatic {
    Automatic::Pattern(a::PatternFillProperties {
        prst: Some(preset),
        fg_clr: color(BLACK),
        bg_clr: color(WHITE),
        ..a::PatternFillProperties::default()
    })
}

/// The automatic fills in the order of their places, begun again after the last.
static FILLS: LazyLock<Vec<Automatic>> = LazyLock::new(|| {
    use a::PresetPatternVal as P;
    let mut fills = vec![
        Automatic::Solid(solid(BLACK)),
        Automatic::Solid(solid(WHITE)),
    ];
    fills.extend(
        [
            P::Pct50,
            P::Pct75,
            P::Pct25,
            P::Pct10,
            P::DkHorz,
            P::DkVert,
            P::DkDnDiag,
            P::DkUpDiag,
            P::SmCheck,
            P::Trellis,
            P::LtHorz,
            P::LtVert,
            P::LtDnDiag,
            P::LtUpDiag,
            P::SmGrid,
            P::DiagCross,
            P::Pct5,
        ]
        .map(pattern),
    );
    fills
});

/// The line of a shape that states none: black, at the width a line states none of.
static RULE: LazyLock<a::LineProperties> = LazyLock::new(|| a::LineProperties {
    choice: Some(a::LinePropertiesChoiceChoice::SolidFill(Box::new(solid(
        BLACK,
    )))),
    ..a::LineProperties::default()
});

/// The fill of place `place` and the colour that stands for it where one colour is drawn.
fn automatic(place: usize) -> (Fill<'static>, ResolvedColor) {
    let place = place % FILLS.len();
    let level = if place == 1 { u8::MAX } else { 0 };
    let color = ResolvedColor::opaque(Rgb::new(level, level, level));
    (FILLS[place].fill(), color)
}

/// Whether `series` is drawn as shapes that are filled, rather than as a line.
fn fills_shapes(data: &ChartData<'_>, series: &ChartSeries<'_>) -> bool {
    match series.sub_chart_type.unwrap_or(data.chart_type) {
        ChartType::Bar
        | ChartType::Pie
        | ChartType::Doughnut
        | ChartType::OfPie
        | ChartType::Bubble
        | ChartType::Area => true,
        ChartType::Radar => data.radar_style == Some(RadarStyle::Filled),
        ChartType::Line | ChartType::Scatter | ChartType::Stock | ChartType::Surface => false,
    }
}

/// The points of a series of `count` values, in their order, where `stated` are the ones it states: each
/// one completed by `complete`, which is given its place.
fn every_point<'a>(
    stated: Vec<ChartDataPoint<'a>>,
    count: usize,
    complete: impl Fn(usize, &mut ChartDataPoint<'a>),
) -> Vec<ChartDataPoint<'a>> {
    let mut points = Vec::with_capacity(stated.len().max(count));
    let mut stated = stated.into_iter().peekable();
    for place in 0..count {
        let idx = place as u32;
        let own = stated.next_if(|point| point.idx == idx);
        let mut point = own.unwrap_or_else(|| ChartDataPoint {
            idx,
            ..ChartDataPoint::default()
        });
        complete(place, &mut point);
        points.push(point);
        while let Some(again) = stated.next_if(|point| point.idx == idx) {
            points.push(again);
        }
    }
    points.extend(stated);
    points
}

/// `data` with what its series leave to the chart stated as black and white draw it.
pub(super) fn state(data: &mut ChartData<'_>) {
    let places_vary = places_vary(data);
    let kinds: Vec<(bool, bool)> = data
        .series
        .iter()
        .map(|s| (fills_shapes(data, s), varies_by_point(data, s)))
        .collect();
    let black = ResolvedColor::opaque(Rgb::new(0, 0, 0));
    for (place, (series, (filled, varies))) in data.series.iter_mut().zip(kinds).enumerate() {
        if !filled {
            if varies {
                let stated = std::mem::take(&mut series.data_points);
                series.data_points = every_point(stated, series.values.len(), |_, point| {
                    point.color.get_or_insert(black);
                });
            }
            if !series.color_stated {
                series.color = black;
            }
            series.automatic = black;
            continue;
        }
        series.look.line.get_or_insert(&*RULE);
        let shared = series.look;
        if varies {
            let stated = std::mem::take(&mut series.data_points);
            series.data_points = every_point(stated, series.values.len(), |place, point| {
                let look = point.look.get_or_insert(shared);
                complete(look, &mut point.color, place);
            });
            continue;
        }
        let place = series.index.map_or(place, |i| i as usize);
        for point in &mut series.data_points {
            if let Some(look) = &mut point.look {
                let place = if places_vary {
                    point.idx as usize
                } else {
                    place
                };
                complete(look, &mut point.color, place);
            }
        }
        if !series.color_stated {
            let (fill, color) = automatic(place);
            series.look.fill = Some(fill);
            series.color = color;
            series.color_stated = true;
        }
    }
}

/// States what `look`, the shape of a point drawn in `color`, leaves out: the fill of place `place`
/// and a black line.
fn complete(look: &mut ShapeLook<'_>, color: &mut Option<ResolvedColor>, place: usize) {
    look.line.get_or_insert(&*RULE);
    if look.fill.is_none() {
        let (fill, tone) = automatic(place);
        look.fill = Some(fill);
        *color = Some(tone);
    }
}
