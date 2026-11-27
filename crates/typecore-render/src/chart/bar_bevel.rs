//! A chart style bar's top bevel, drawn as a lit face under four edge strips.
//!
//! PowerPoint 16.113 for Mac draws a style bar's bevel (the theme's third
//! effect style's `<a:sp3d>` under its `<a:scene3d>`) as a picture of the
//! bar at 300 dpi. The shapes' own 3D renderer lights a bevel from one
//! colour, and a style bar's gradient runs from dark to light under it, so
//! a bar is drawn here as its own fill lit by [`face_light`] with a strip
//! laid over each edge ([`bevel_overlay`]).

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    Affine, EdgeMode, Fill, FillRule, Filter, FilterSpace, GradientStop, Input, Item,
    LinearGradient, Paint, Path, PathItem, Point, Primitive, Rect, Spread, Stops, Transfer,
};
use typecore_model::schema::a::BevelPresetType;

use crate::error::RenderError;
use crate::three_d::spec::BevelSpec;
use crate::three_d::table::{BEVEL_SAMPLES, bevel_slopes};

/// How a style bar's top bevel lights its face: every channel `v` of the
/// bar becomes `v * FACE_SLOPE + FACE_LIFT * 255`, capped at white, under
/// the edge strips.
///
/// Read from PowerPoint 16.113.2's PDF export of styles 25 to 32 and 41
/// to 48 over a solid third fill style (the Office 2007 theme's bevel, 5
/// pt wide and 2 pt high, under a three-point rig from the top): the flat
/// middle of every bevelled bar was one uniform colour, and over 30
/// distinct bar colours from 60 to 250 per channel the fit
/// `1.0385 v + 4.65` lands within 1.3 units of every channel PowerPoint
/// drew below white (0.59 root mean square).
const FACE_SLOPE: f64 = 1.0385;
const FACE_LIFT: f64 = 4.65 / 255.0;

/// How the bevel's surface changes the bar at each edge, by how steeply
/// the surface there rises from the face: entry `k` is the surface at `5k`
/// degrees, as a grey `(opacity, level)` laid over the lit face.
///
/// Read from the bar pictures of PowerPoint 16.113.2's PDF export of the
/// chart-style probe (styles 25 to 32 and 41 to 48, 176 bars over grey,
/// coloured and gradient faces from 55 to 252 per channel) under a
/// three-point rig from the top, with the theme's bevel changed between
/// documents: `circle` 5 pt wide and 2 pt high, 3 by 2, 10 by 2 and 5 by 6,
/// and `angle` 5 by 2. Each 300 dpi pixel in from an edge was placed at
/// the surface angle of its preset there ([`surface_slope`]), and at each
/// angle every channel `v` against the face `f` beside the band fitted
/// `v = f (1 - a) + c a`. The five documents agree: one table predicts every
/// document's profiles within 1 to 3 units mean on the left, right and bottom
/// and 5 to 8 on the top, where the picture lifts every channel by about
/// the same amount and white laid over approximates that. The light
/// rig's direction does not enter: `dir="tl"` drew the same pictures as
/// `dir="t"`. A surface falling away from its edge (a negative slope, as
/// in `relaxedInset`) takes the opposite edge's table, which matched that
/// preset's left and top within 4 and 6 units mean and its bottom within
/// 21.
const SHADE_LEFT: ShadeTable = [
    (0.0, 0),
    (0.003, 0),
    (0.014, 0),
    (0.036, 0),
    (0.068, 0),
    (0.102, 0),
    (0.142, 0),
    (0.193, 0),
    (0.228, 0),
    (0.269, 0),
    (0.356, 13),
    (0.36, 20),
    (0.431, 41),
    (0.46, 42),
    (0.445, 60),
    (0.445, 60),
    (0.55, 69),
    (0.55, 69),
    (0.55, 69),
];
const SHADE_RIGHT: ShadeTable = [
    (0.002, 0),
    (0.014, 0),
    (0.037, 0),
    (0.069, 0),
    (0.111, 0),
    (0.153, 0),
    (0.199, 0),
    (0.263, 4),
    (0.314, 0),
    (0.365, 12),
    (0.513, 6),
    (0.497, 0),
    (0.639, 3),
    (0.743, 3),
    (0.772, 10),
    (0.772, 10),
    (0.89, 0),
    (0.89, 0),
    (0.89, 0),
];
const SHADE_BOTTOM: ShadeTable = [
    (0.005, 0),
    (0.039, 0),
    (0.07, 0),
    (0.101, 27),
    (0.178, 89),
    (0.208, 86),
    (0.259, 90),
    (0.33, 69),
    (0.381, 72),
    (0.45, 35),
    (0.431, 31),
    (0.505, 8),
    (0.485, 21),
    (0.457, 21),
    (0.417, 47),
    (0.417, 47),
    (0.395, 61),
    (0.395, 61),
    (0.395, 61),
];
const SHADE_TOP: ShadeTable = [
    (0.036, 255),
    (0.261, 255),
    (0.571, 255),
    (0.808, 255),
    (0.935, 255),
    (0.852, 255),
    (0.75, 255),
    (0.546, 255),
    (0.43, 255),
    (0.243, 255),
    (0.114, 255),
    (0.085, 255),
    (0.0, 255),
    (0.0, 255),
    (0.0, 255),
    (0.0, 255),
    (0.0, 255),
    (0.0, 255),
    (0.0, 255),
];
/// The shade tables' entries: every 5 degrees from 0 to 90.
const SHADE_STEPS: usize = 19;
/// A shade table: a grey `(opacity, level)` every 5 degrees.
type ShadeTable = [(f64, u8); SHADE_STEPS];
/// A strip's place over the bar, `(x, y, width, height)`.
type StripRect = (f64, f64, f64, f64);
/// A strip gradient's run from the edge inward, `(x1, y1, x2, y2)`.
type StripRun = (u8, u8, u8, u8);

/// One pixel of PowerPoint's bevel picture, 300 dpi, in pixels at 96 dpi:
/// how finely a strip follows its profile.
const PICTURE_PIXEL: f64 = 96.0 / 300.0;
/// The most stops a strip takes; a wider bevel spaces them further apart.
const MAX_STOPS: f64 = 48.0;

/// The slope of `preset`'s surface `u` of the way across a bevel `w` wide
/// and `h` high (both in any one unit), between the preset's measured
/// samples ([`bevel_slopes`]); 0 past the bevel.
fn surface_slope(preset: &BevelPresetType, u: f64, w: f64, h: f64) -> f64 {
    if !(0.0..1.0).contains(&u) || w <= 0.0 {
        return 0.0;
    }
    let samples = bevel_slopes(preset);
    let at = u * BEVEL_SAMPLES as f64 - 0.5;
    let last = BEVEL_SAMPLES - 1;
    let slope = if at <= 0.0 {
        samples[0]
    } else {
        // Between 0 and the last index by the clamp above and `u < 1`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = (at.floor() as usize).min(last - 1);
        let fr = (at - i as f64).min(1.0);
        samples[i] + (samples[i + 1] - samples[i]) * fr
    };
    slope * h / w
}

/// The grey `(opacity, level)` `table` lays over a surface of slope
/// `slope`, or `opposite` for a surface falling away from the edge.
fn shade(table: &ShadeTable, opposite: &ShadeTable, slope: f64) -> (f64, u8) {
    let (table, slope) = if slope < 0.0 {
        (opposite, -slope)
    } else {
        (table, slope)
    };
    let at = libm::atan(slope).to_degrees() / 5.0;
    // Between 0 and 18 by the atan's range.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = (at.floor() as usize).min(SHADE_STEPS - 2);
    let fr = (at - i as f64).clamp(0.0, 1.0);
    let ((a0, c0), (a1, c1)) = (table[i], table[i + 1]);
    let opacity = a0 + (a1 - a0) * fr;
    // The level runs so that what the grey adds (level times opacity)
    // runs straight between the entries.
    let added = f64::from(c0) * a0 + (f64::from(c1) * a1 - f64::from(c0) * a0) * fr;
    let level = if opacity > 1e-6 { added / opacity } else { 0.0 };
    // A level of one byte by the clamp.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let level = level.round().clamp(0.0, 255.0) as u8;
    (opacity, level)
}

/// An edge of a bar, and the strip its bevel lays along it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Bottom,
    Top,
}

impl Edge {
    /// Every edge, in the order the strips are drawn.
    const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Bottom, Self::Top];

    /// The edge's shade table, and the one a surface falling away from
    /// it takes: the opposite edge's.
    const fn tables(self) -> (&'static ShadeTable, &'static ShadeTable) {
        match self {
            Self::Left => (&SHADE_LEFT, &SHADE_RIGHT),
            Self::Right => (&SHADE_RIGHT, &SHADE_LEFT),
            Self::Bottom => (&SHADE_BOTTOM, &SHADE_TOP),
            Self::Top => (&SHADE_TOP, &SHADE_BOTTOM),
        }
    }

    /// The greys this edge's strip lays at each step in from the edge,
    /// and the step, for `bevel`; no steps for a bevel of no width.
    fn profile(self, bevel: &BevelSpec) -> (Vec<(f64, u8)>, f64) {
        let (table, opposite) = self.tables();
        let (w, h) = (bevel.width, bevel.height);
        if w <= 0.0 {
            return (Vec::new(), 0.0);
        }
        let step = PICTURE_PIXEL.max(w / MAX_STOPS);
        // A count of steps across the bevel, small and positive.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = (w / step).ceil() as usize;
        let mut profile: Vec<(f64, u8)> = (0..count)
            .map(|i| {
                let u = (i as f64 + 0.5) * step / w;
                shade(table, opposite, surface_slope(&bevel.preset, u, w, h))
            })
            .collect();
        while profile.last().is_some_and(|p| p.0 < 0.002) {
            profile.pop();
        }
        (profile, step)
    }

    /// The strip `depth` deep along this edge of a `w` by `h` bar, as
    /// `(x, y, width, height)`, and its gradient's run from the edge
    /// inward, `(x1, y1, x2, y2)` over the strip.
    fn strip(self, w: f64, h: f64, depth: f64) -> (StripRect, StripRun) {
        match self {
            Self::Left => ((0.0, 0.0, depth, h), (0, 0, 1, 0)),
            Self::Right => ((w - depth, 0.0, depth, h), (1, 0, 0, 0)),
            Self::Bottom => ((0.0, h - depth, w, depth), (0, 1, 0, 0)),
            Self::Top => ((0.0, 0.0, w, depth), (0, 0, 0, 1)),
        }
    }
}

/// The filter [`FACE_SLOPE`] and [`FACE_LIFT`] light a bevelled bar's face with, over
/// the bar's own `w` by `h` box.
pub(crate) fn face_light(w: f64, h: f64) -> Result<Filter, RenderError> {
    let func = || Transfer::Linear {
        slope: FACE_SLOPE,
        intercept: FACE_LIFT,
    };
    let transfer = Primitive::ComponentTransfer {
        input: Input::SourceGraphic,
        r: func(),
        g: func(),
        b: func(),
        a: Transfer::Identity,
    };
    Ok(Filter::new(Rect::new(0.0, 0.0, w, h), vec![transfer])?.with_space(FilterSpace::Srgb))
}

/// A grey of `level` at `opacity`.
fn grey(level: u8, opacity: f64) -> ResolvedColor {
    ResolvedColor::new(Rgb::new(level, level, level), opacity.clamp(0.0, 1.0))
}

/// The bevel of a `w` by `h` style bar as strips laid over it. Each strip runs in from
/// its edge as far as the bevel changes the bar ([`Edge::profile`]), at most half across.
pub(crate) fn bevel_overlay(w: f64, h: f64, bevel: &BevelSpec) -> Result<Vec<Item>, RenderError> {
    if w <= 0.0 || h <= 0.0 {
        return Ok(Vec::new());
    }
    let mut strips = Vec::new();
    for edge in Edge::ALL {
        let (profile, step) = edge.profile(bevel);
        if profile.is_empty() {
            continue;
        }
        let span = match edge {
            Edge::Left | Edge::Right => w,
            Edge::Bottom | Edge::Top => h,
        };
        let depth = (profile.len() as f64 * step).min(span / 2.0);
        let ((x, y, sw, sh), dir) = edge.strip(w, h, depth);
        let mut stops = Vec::with_capacity(profile.len() + 1);
        for (i, &(opacity, level)) in profile.iter().enumerate() {
            let at = (i as f64 + 0.5) * step / depth;
            if at > 1.0 {
                break;
            }
            stops.push(GradientStop {
                offset: at,
                color: grey(level, opacity),
            });
        }
        let last = profile.last().map_or(0, |p| p.1);
        stops.push(GradientStop {
            offset: 1.0,
            color: grey(last, 0.0),
        });
        let along = |fx: u8, fy: u8| Point::new(x + f64::from(fx) * sw, y + f64::from(fy) * sh);
        let gradient = LinearGradient {
            start: along(dir.0, dir.1),
            end: along(dir.2, dir.3),
            stops: Stops::new(stops)?,
            spread: Spread::Pad,
            transform: Affine::IDENTITY,
        };
        strips.push(Item::Path(PathItem {
            path: Path::rect(Rect::new(x, y, sw, sh))?,
            fill: Some(Fill {
                paint: Paint::Linear(Box::new(gradient)),
                rule: FillRule::NonZero,
            }),
            stroke: None,
            stroke_first: false,
            edges: EdgeMode::Smooth,
            frame: None,
            growth: None,
        }));
    }
    Ok(strips)
}

#[cfg(test)]
mod tests;
