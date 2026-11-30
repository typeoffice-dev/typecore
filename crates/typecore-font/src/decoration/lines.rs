//! Decoration lines and the pieces they are cut into.

use super::*;

/// How a decoration line is stroked along its length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineStroke {
    /// One band the whole length of the run.
    Solid,
    /// Dashes and gaps of `pattern` units of `unit` px each, alternating
    /// from a dash at the run's start; the last dash is cut at the run's
    /// end.
    Dashed {
        /// The length one unit stands for: the single line's thickness.
        unit: f64,
        /// Dash, gap, dash, gap, ... in units.
        pattern: &'static [f64],
    },
    /// A 45-degree zigzag filling the line's band: its upper edge runs
    /// from the band's top down `amplitude` and back every two
    /// `amplitude`s, its lower edge `stroke` below it, starting at a crest
    /// and running whole periods until it passes the run's end.
    Wave {
        /// The vertical distance between the zigzag's two edges.
        stroke: f64,
        /// How far each edge falls or rises over half a period, which is
        /// also that half period's length.
        amplitude: f64,
    },
}

/// One line of a decoration, in px: `top` below the baseline (negative
/// above it), `height` its thickness (a wave's whole band), and how it is
/// stroked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecorationLine {
    /// The line's top edge, measured down from the baseline.
    pub top: f64,
    /// The line's thickness.
    pub height: f64,
    /// How the line is stroked along the run.
    pub stroke: LineStroke,
}

impl DecorationLine {
    const fn solid(top: f64, height: f64) -> Self {
        Self {
            top,
            height,
            stroke: LineStroke::Solid,
        }
    }
}

/// A piece of a decoration line under a run, in px: `x` from the run's
/// start and `y` down from the baseline.
#[derive(Clone, Debug, PartialEq)]
pub enum DecorationPiece {
    /// A filled rectangle.
    Rect {
        /// Left edge.
        x: f64,
        /// Top edge.
        y: f64,
        /// Width.
        w: f64,
        /// Height.
        h: f64,
    },
    /// A filled polygon, its corners in order.
    Polygon(Vec<(f64, f64)>),
}

/// The filled pieces `line` draws under a run `width` px long.
///
/// A solid or dashed line ends a whole number of points from the run's
/// start ([`line_end_px`]); a dashed one lays its pattern from the start
/// and cuts the piece that end falls in. A wave runs whole periods from
/// the run's start until it passes a point [`WAVE_END_SLACK_PT`] short of
/// the run's end, and at least one period.
#[must_use]
pub fn line_pieces(line: &DecorationLine, width: f64) -> Vec<DecorationPiece> {
    if width <= 0.0 || line.height <= 0.0 {
        return Vec::new();
    }
    let run_width = width;
    let width = line_end_px(run_width);
    match line.stroke {
        LineStroke::Solid => vec![DecorationPiece::Rect {
            x: 0.0,
            y: line.top,
            w: width,
            h: line.height,
        }],
        LineStroke::Dashed { unit, pattern } => {
            let mut out = Vec::new();
            let period: f64 = pattern.iter().sum::<f64>() * unit;
            if unit <= 0.0 || period <= 0.0 {
                return out;
            }
            let mut x = 0.0;
            'runs: loop {
                for (i, len) in pattern.iter().enumerate() {
                    // The end and the pattern both lie on whole points, so
                    // a piece meeting the end exactly is reached through
                    // two sums of px that may differ in the last bit; it
                    // would be a sliver of nothing, and is not drawn.
                    if x >= width - 1e-6 {
                        break 'runs;
                    }
                    let len = len * unit;
                    if i.is_multiple_of(2) {
                        out.push(DecorationPiece::Rect {
                            x,
                            y: line.top,
                            w: len.min(width - x),
                            h: line.height,
                        });
                    }
                    x += len;
                }
            }
            out
        }
        LineStroke::Wave { stroke, amplitude } => {
            if amplitude <= 0.0 {
                return Vec::new();
            }
            let periods = ((run_width - WAVE_END_SLACK_PT * PX_PER_PT) / (2.0 * amplitude))
                .ceil()
                .max(1.0);
            let halves = 2 * periods as usize;
            let crest = |i: usize| line.top + if i.is_multiple_of(2) { 0.0 } else { amplitude };
            let mut points: Vec<(f64, f64)> = (0..=halves)
                .map(|i| (i as f64 * amplitude, crest(i)))
                .collect();
            points.extend(
                (0..=halves)
                    .rev()
                    .map(|i| (i as f64 * amplitude, crest(i) + stroke)),
            );
            vec![DecorationPiece::Polygon(points)]
        }
    }
}

/// How far short of its run's end, in pt, a wave may stop on a whole
/// period instead of drawing one more.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Calibri at 10 to 54
/// pt, wavy, heavy and double, about 150 runs: a run passing a whole
/// period by 0.435 pt or less stopped on it (40.435 pt under a 4 pt
/// period ended at 40, 26.222 under 2 pt at 26, 6.23 at 6) and one
/// passing it by 0.46 pt or more drew the next (48.46 ended at 50, 12.48
/// at 14; 99.936 under a 6 pt period at 102). One run, 16.467 pt, stopped at
/// 16; its width as PowerPoint laid it out is not the one its PDF states.
pub const WAVE_END_SLACK_PT: f64 = 0.45;

/// Where a solid or dashed line under a run `width_px` long ends, in px
/// from the run's start: on the whole point nearest to the run's end, a
/// half going on ([`crate::line_metrics::baseline_on_whole_point_pt`] rounds
/// the same way).
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs, Calibri `HHHH` and
/// `HHHHHHH` at 10 to 54 pt in every dashed kind and a single line: the
/// runs are 25, 27.5, 43.75, 52.5, 61.25, 99.5, 134.5, 174.125 and
/// 235.375 pt long and their lines end 25, 28, 44, 53, 61, 100, 135, 174
/// and 235 pt from the start. A dash the end falls in is cut there
/// (`dash` at 14 pt: 60 to 61 of a dash from 60 to 63), and a dash
/// starting before it is drawn past the run's own end (`dash` at 12 pt: 50
/// to 53 under a run 52.5 pt long).
#[must_use]
pub fn line_end_px(width_px: f64) -> f64 {
    crate::line_metrics::baseline_on_whole_point_pt(width_px / PX_PER_PT) * PX_PER_PT
}

/// The dash patterns of the dashed kinds, in units of the single line's
/// thickness: dash, gap, dash, gap.
const DOTTED: &[f64] = &[1.0, 1.0];
const DASH: &[f64] = &[3.0, 2.0];
const DASH_LONG: &[f64] = &[7.0, 4.0];
const DOT_DASH: &[f64] = &[3.0, 2.0, 1.0, 2.0];
const DOT_DOT_DASH: &[f64] = &[3.0, 2.0, 1.0, 2.0, 1.0, 2.0];

/// The lines an underline of `kind` draws under text of `size_px`.
///
/// `thickness_px` replaces the face's own thickness where the run gives
/// its underline a stroke of its own (`<a:uLn w>`). PowerPoint sets every
/// thickness in whole points, never less than one: the face's thickness
/// `t` rounded to the point, half of it for each line of a double
/// underline, one and a half of it for a heavy one. A single line lies
/// where the face says. A heavy one runs from a thickness above the
/// single line's top: Calibri at 96 pt (t 6.28, drawn 6) draws the
/// single line from 10.92 to 16.92 pt below the baseline and the heavy
/// one from 4.92 to 13.92. A double one is two half-thickness lines. In
/// a Latin face they lie a thickness either side of the single line's
/// top, the half rounded up (Calibri at 96 pt: 4.92 to 7.92 and 13.92
/// to 16.92; at 48 pt, t 3: 2.04 to 4.04 and 6.04 to 8.04; at 12 pt,
/// t 1: 0.12 to 1.12 and 1.12 to 2.12, one solid band); in an East Asian
/// face they hang from the single line's top, the second a thickness
/// lower, the half rounded down (Meiryo at 96 pt, t 5, single 10.04 to
/// 15.04: 10.04 to 12.04 and 15.04 to 17.04; the same in Yu Gothic,
/// SimSun, Microsoft YaHei, Microsoft JhengHei, Batang, Malgun Gothic
/// and Gulim, on Latin and East Asian text alike).
///
/// The patterned kinds, measured on `HHH...` in Calibri and Meiryo at
/// 24, 48, 96, 150, 200 and 300 pt: every length is a whole number of
/// points in units of the single thickness `t`, whether the line is heavy
/// or not. Dotted draws dots of `t` with gaps of `t`, dash `3t` and `2t`,
/// long dash `7t` and `4t`, dot-dash `3t 2t t 2t`, dot-dot-dash
/// `3t 2t t 2t t 2t` (Calibri at 48 pt, t 3: dashes 9 long every 15).
/// Their heavy forms take the heavy line's place with its thickness
/// rounded down, `floor(1.5 t)`, where a solid heavy line rounds it up
/// (Calibri at 48 pt: 4 against 5; at 200 pt, t 13: 19 against 20). A
/// wave is a 45-degree zigzag in a band `2t` tall starting `ceil(t / 2)`
/// above the single line's top, drawn a point thick (a heavy wave
/// `ceil(t / 2)`, never less than two), its half period the band less that
/// thickness (Calibri at 96 pt, t 6: band 7.96 to 19.96 below the
/// baseline, half period 11, heavy 9). An odd thickness rounds the lift
/// up: Calibri at 18 pt (t 1) lifts the band a whole point above the
/// single line's top, at 40 pt (t 3) two points.
/// A double wave is two one-point waves, each in a half `max(t, 2)` tall
/// with half period one less, the first ending on the single line's top
/// and the second starting there (Calibri at 96 pt: 4.96 to 10.96 and
/// 10.96 to 16.96, half period 5; at 10 pt, t 1, -1.04 to 0.96 and 0.96
/// to 2.96, half period 1; at 24 pt, t 2, 1 to 3 and 3 to 5).
#[must_use]
pub fn underline_lines(
    kind: UnderlineType,
    metrics: &DecorationMetrics,
    size_px: f64,
    thickness_px: Option<f64>,
) -> Vec<DecorationLine> {
    let t_pt =
        whole_points(thickness_px.unwrap_or(metrics.underline_thickness * size_px) / PX_PER_PT);
    let t = t_pt * PX_PER_PT;
    let top = match metrics.underline_edge {
        UnderlineEdge::Top(top) => top * size_px,
        UnderlineEdge::Bottom(bottom) => bottom * size_px - t,
    };
    let dashed = |pattern: &'static [f64]| LineStroke::Dashed { unit: t, pattern };
    let patterned_heavy = |pattern: &'static [f64]| {
        vec![DecorationLine {
            top: top - t,
            height: (1.5 * t_pt).floor().max(1.0) * PX_PER_PT,
            stroke: dashed(pattern),
        }]
    };
    // A wave's band starts this far above the single line's top: half the
    // thickness, rounded up to the whole point.
    let wave_lift = (t_pt / 2.0).ceil() * PX_PER_PT;
    let wave = |band_top: f64, band_pt: f64, stroke_pt: f64| {
        let amplitude_pt = (band_pt - stroke_pt).max(1.0);
        DecorationLine {
            top: band_top,
            height: (amplitude_pt + stroke_pt) * PX_PER_PT,
            stroke: LineStroke::Wave {
                stroke: stroke_pt * PX_PER_PT,
                amplitude: amplitude_pt * PX_PER_PT,
            },
        }
    };
    match kind {
        UnderlineType::None => Vec::new(),
        UnderlineType::Double => {
            let (first, second, half) = if metrics.east_asian {
                let half = (t_pt / 2.0).floor().max(1.0) * PX_PER_PT;
                (top, top + t, half)
            } else {
                let half = (t_pt / 2.0).ceil().max(1.0) * PX_PER_PT;
                (top - t, top + t - half, half)
            };
            vec![
                DecorationLine::solid(first, half),
                DecorationLine::solid(second, half),
            ]
        }
        UnderlineType::WavyDouble => {
            let half_pt = t_pt.max(2.0);
            vec![
                wave(top - half_pt * PX_PER_PT, half_pt, 1.0),
                wave(top, half_pt, 1.0),
            ]
        }
        UnderlineType::Heavy => vec![DecorationLine::solid(
            top - t,
            (1.5 * t_pt).ceil() * PX_PER_PT,
        )],
        UnderlineType::DottedHeavy => patterned_heavy(DOTTED),
        UnderlineType::DashHeavy => patterned_heavy(DASH),
        UnderlineType::DashLongHeavy => patterned_heavy(DASH_LONG),
        UnderlineType::DotDashHeavy => patterned_heavy(DOT_DASH),
        UnderlineType::DotDotDashHeavy => patterned_heavy(DOT_DOT_DASH),
        UnderlineType::Wavy => vec![wave(top - wave_lift, 2.0 * t_pt, 1.0)],
        UnderlineType::WavyHeavy => vec![wave(
            top - wave_lift,
            2.0 * t_pt,
            (t_pt / 2.0).ceil().max(2.0),
        )],
        UnderlineType::Dotted => vec![DecorationLine {
            top,
            height: t,
            stroke: dashed(DOTTED),
        }],
        UnderlineType::Dash => vec![DecorationLine {
            top,
            height: t,
            stroke: dashed(DASH),
        }],
        UnderlineType::DashLong => vec![DecorationLine {
            top,
            height: t,
            stroke: dashed(DASH_LONG),
        }],
        UnderlineType::DotDash => vec![DecorationLine {
            top,
            height: t,
            stroke: dashed(DOT_DASH),
        }],
        UnderlineType::DotDotDash => vec![DecorationLine {
            top,
            height: t,
            stroke: dashed(DOT_DOT_DASH),
        }],
        UnderlineType::Words | UnderlineType::Single => vec![DecorationLine::solid(top, t)],
    }
}

/// The lines a strikethrough of `kind` draws through text of `size_px`.
///
/// A single line lies where the face says, its thickness rounded to the
/// whole point and never less than one: Calibri at 96 pt from 24.08 to
/// 18.08 pt above the baseline, Times New Roman 24.96 to 19.96. A double
/// one is two lines of that thickness, one directly above the single
/// line and one directly below it, so the gap between them is the
/// single line (Calibri at 96 pt: 30.08 to 24.08 and 18.08 to 12.08
/// above the baseline).
#[must_use]
pub fn strike_lines(
    kind: StrikeType,
    metrics: &DecorationMetrics,
    size_px: f64,
) -> Vec<DecorationLine> {
    let top = -metrics.strike_top * size_px;
    let t = whole_points(metrics.strike_thickness * size_px / PX_PER_PT) * PX_PER_PT;
    match kind {
        StrikeType::None => Vec::new(),
        StrikeType::Single => vec![DecorationLine::solid(top, t)],
        StrikeType::Double => vec![
            DecorationLine::solid(top - t, t),
            DecorationLine::solid(top + t, t),
        ],
    }
}

/// px per pt at 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// A thickness in pt as PowerPoint sets it: rounded to the whole point,
/// never less than one.
fn whole_points(pt: f64) -> f64 {
    pt.round().max(1.0)
}
