//! Where a run's underline and strikethrough lines lie.
//!
//! Every drawer asks here, so text mode, path mode and the PDF put the
//! lines of a run in one place. The geometry is PowerPoint's, measured in
//! PowerPoint 16.113 for Mac on `HH` at 12, 24, 48 and 96 pt in Calibri,
//! Arial, Times New Roman, Meiryo, Malgun Gothic and Gautami, and on
//! Latin and East Asian text at 48 and 96 pt in Yu Gothic, MS Gothic,
//! Meiryo, SimSun, Microsoft YaHei, Microsoft JhengHei, Batang, Malgun
//! Gothic and Gulim, each saved as PDF, where PowerPoint snaps every line
//! edge to a whole point.

use crate::text_model::{StrikeType, UnderlineType};
use ttf_parser::Tag;

use crate::line_metrics::SINGLE_LINE_PITCH_EM;
use crate::line_metrics::baseline_on_whole_point_pt;
use crate::opentype::FontFace;
use crate::text_measurer::{LineHeightSource, face_ascender_ratio, single_line_extent};

/// Which edge of the single underline a face fixes, as a share of the em
/// measured down from the baseline. The other edge follows from the
/// thickness once it is rounded to the whole point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnderlineEdge {
    /// The line's top edge.
    Top(f64),
    /// The line's bottom edge.
    Bottom(f64),
}

/// A face's own figures for its underline and strikethrough, as shares
/// of the em.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecorationMetrics {
    /// Where the single underline lies ([`UnderlineRule`] says which
    /// figure PowerPoint takes for the face).
    pub underline_edge: UnderlineEdge,
    /// The single underline's thickness.
    pub underline_thickness: f64,
    /// How far above the baseline the top of the strikethrough lies:
    /// `OS/2.yStrikeoutPosition`.
    pub strike_top: f64,
    /// `OS/2.yStrikeoutSize`.
    pub strike_thickness: f64,
    /// Whether the face is set for a Chinese, Japanese or Korean code
    /// page, which decides where the two lines of a double underline go
    /// ([`underline_lines`]).
    pub east_asian: bool,
    /// How far a highlight reaches above the baseline
    /// ([`highlight_band_pt`]): the face's single-line extent less
    /// [`Self::highlight_below`].
    pub highlight_above: f64,
    /// How far a highlight reaches below the baseline: the part of the
    /// [`SINGLE_LINE_PITCH_EM`] line below it, 1.2 less the face's
    /// ascender share.
    pub highlight_below: f64,
}

/// Which figures PowerPoint places a face's single underline by, decided
/// by the code pages `OS/2.ulCodePageRange1` names.
///
/// CJK equality: Japanese, Korean, Simplified Chinese and Traditional
/// Chinese faces are each read by the rule PowerPoint applies to their
/// code page; none of the four is special-cased against the others, and
/// each rule was measured on faces of its own script. Measured in
/// PowerPoint 16.113 for Mac on `HH` with `u="sng"` at 24 to 400 pt, saved
/// as PDF (every edge snapped to the whole point):
///
/// - Japanese (bit 17) and Korean (bits 19 and 21): a tenth of the em
///   down, a twentieth of it thick, whatever the face states. MS Gothic
///   (`post` 0.066/0.074), MS PGothic, MS Mincho, Yu Gothic, Yu Mincho,
///   Meiryo UI, HGGothicE, Hiragino Sans, Batang, Gungsuh, Gulim, Dotum,
///   Malgun Gothic (`post` 0.195/0.058), Freesentation, KoPubBatang,
///   NanumBarunGothic and Apple SD Gothic Neo all drew 30 to 45 pt below
///   the baseline at 300 pt and 10 to 15 at 96 pt.
/// - Traditional Chinese (bit 20): the line's bottom edge on the bottom
///   of the single-spaced line box, [`SINGLE_LINE_PITCH_EM`] less the
///   face's ascender share of that line, its thickness from `post`.
///   Microsoft JhengHei (ascender share 0.970) drew 52 to 69 pt below the
///   baseline at 300 pt, MingLiU (0.960) 57 to 72, BiauKai (0.909) 72 to
///   87, LiHei Pro and LiSong Pro (1.033) 35 to 50, Wawati TC, Yuppy TC
///   and LingWai TC (0.957) 58 to 73: every bottom within 0.003 of the em
///   of 1.2 less the share.
/// - Simplified Chinese (bit 18), and a face with none of those code
///   pages: `post.underlinePosition` for the top and
///   `post.underlineThickness`, as a Latin face. SimSun, NSimSun, SimHei,
///   KaiTi, FangSong, DengXian, Microsoft YaHei, SimSun-ExtB and
///   STZhongsong (`post` 0.133/0.020, drawn 40 to 46 pt at 300 pt).
///
/// A face naming several of them takes Japanese or Korean first, then
/// Traditional Chinese, then Simplified Chinese: Hiragino Sans GB
/// (Japanese and Simplified) and Weibei TC (Japanese and Traditional)
/// drew the Japanese figures, Yuppy TC and LingWai TC (Simplified and
/// Traditional) the Traditional one, and Malgun Gothic Semilight, Heiti
/// TC and Arial Unicode MS (all five bits) the Japanese one. Bit 21 was
/// seen only beside bit 19.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnderlineRule {
    /// A tenth of the em down, a twentieth thick.
    JapaneseKorean,
    /// The bottom edge on the bottom of the single line box.
    TraditionalChinese,
    /// The face's own `post` figures.
    FaceMetrics,
}

impl UnderlineRule {
    /// The rule for a face whose `OS/2.ulCodePageRange1` is `range`.
    #[must_use]
    pub fn of_code_pages(range: u32) -> Self {
        const JIS: u32 = 1 << 17;
        const KOREAN_WANSUNG: u32 = 1 << 19;
        const TRADITIONAL_CHINESE: u32 = 1 << 20;
        const KOREAN_JOHAB: u32 = 1 << 21;
        if range & (JIS | KOREAN_WANSUNG | KOREAN_JOHAB) != 0 {
            Self::JapaneseKorean
        } else if range & TRADITIONAL_CHINESE != 0 {
            Self::TraditionalChinese
        } else {
            Self::FaceMetrics
        }
    }

    /// The single underline's edge and thickness under this rule, from
    /// the face's `post` figures (`post_top`, `post_thickness`) and its
    /// ascender share of the single line (`ascender_ratio`), all shares
    /// of the em. A Traditional Chinese face whose share is unknown keeps
    /// its `post` figures.
    #[must_use]
    pub fn underline(
        self,
        post_top: f64,
        post_thickness: f64,
        ascender_ratio: Option<f64>,
    ) -> (UnderlineEdge, f64) {
        match (self, ascender_ratio) {
            (Self::JapaneseKorean, _) => (UnderlineEdge::Top(0.1), 0.05),
            (Self::TraditionalChinese, Some(ratio)) => (
                UnderlineEdge::Bottom(SINGLE_LINE_PITCH_EM - ratio),
                post_thickness,
            ),
            (Self::TraditionalChinese | Self::FaceMetrics, _) => {
                (UnderlineEdge::Top(post_top), post_thickness)
            }
        }
    }
}

impl DecorationMetrics {
    /// The figures of a run whose face is not at hand: Calibri's, the
    /// face a deck without a theme draws in.
    pub const FALLBACK: Self = Self {
        underline_edge: UnderlineEdge::Top(232.0 / 2048.0),
        underline_thickness: 134.0 / 2048.0,
        strike_top: 512.0 / 2048.0,
        strike_thickness: 134.0 / 2048.0,
        east_asian: false,
        // Calibri's single line, win 1950 and 550 of 2048
        // (`highlight_shares`).
        highlight_above: 2500.0 / 2048.0 - SINGLE_LINE_PITCH_EM * 550.0 / 2500.0,
        highlight_below: SINGLE_LINE_PITCH_EM * 550.0 / 2500.0,
    };

    /// The figures `face` states, each taken from [`Self::FALLBACK`]
    /// where the face states none or states a thickness of zero, with
    /// the single underline placed by the face's [`UnderlineRule`].
    #[must_use]
    pub fn of_face(face: &FontFace) -> Self {
        let inner = face.face();
        let upem = f64::from(face.units_per_em());
        if upem <= 0.0 {
            return Self::FALLBACK;
        }
        let mut metrics = Self::FALLBACK;
        let (mut post_top, mut post_thickness) = (232.0 / 2048.0, 134.0 / 2048.0);
        if let Some(line) = inner.underline_metrics().filter(|line| line.thickness > 0) {
            post_top = -f64::from(line.position) / upem;
            post_thickness = f64::from(line.thickness) / upem;
        }
        if let Some(line) = inner.strikeout_metrics().filter(|line| line.thickness > 0) {
            metrics.strike_top = f64::from(line.position) / upem;
            metrics.strike_thickness = f64::from(line.thickness) / upem;
        }
        let range = inner
            .raw_face()
            .table(Tag::from_bytes(b"OS/2"))
            .and_then(code_page_range);
        metrics.east_asian = range.is_some_and(east_asian_code_page);
        let rule = range.map_or(UnderlineRule::FaceMetrics, UnderlineRule::of_code_pages);
        let ratio = face_ascender_ratio(face, LineHeightSource::PowerPoint);
        (metrics.underline_edge, metrics.underline_thickness) =
            rule.underline(post_top, post_thickness, ratio);
        if let Some((ascent, descent)) = single_line_extent(face) {
            (metrics.highlight_above, metrics.highlight_below) = highlight_shares(ascent, descent);
        }
        metrics
    }
}

/// How far a face's highlight reaches above and below the baseline, as
/// shares of the em, from the ascent and descent its single line is
/// divided by ([`DecorationMetrics::highlight_above`] and
/// [`DecorationMetrics::highlight_below`]). An extent that is not
/// positive takes [`DecorationMetrics::FALLBACK`]'s.
#[must_use]
pub fn highlight_shares(ascent: f64, descent: f64) -> (f64, f64) {
    let extent = ascent + descent;
    if extent <= 0.0 {
        return (
            DecorationMetrics::FALLBACK.highlight_above,
            DecorationMetrics::FALLBACK.highlight_below,
        );
    }
    let below = SINGLE_LINE_PITCH_EM * descent / extent;
    (extent - below, below)
}

/// How far a line's highlight reaches above and below its drawn baseline,
/// in pt, from each run on the line: its size in pt and its face's
/// figures. `None` for a line with no runs.
///
/// Each face reaches [`DecorationMetrics::highlight_above`] and
/// [`DecorationMetrics::highlight_below`] of its size; the line takes the
/// farthest reach on each side, whichever run gives it, and each side is
/// rounded to the whole point as a baseline is
/// ([`baseline_on_whole_point_pt`]). The band is the face's single-line
/// extent (`usWinAscent` plus `usWinDescent`) set so that its bottom is
/// the bottom of the [`SINGLE_LINE_PITCH_EM`] line: it does not follow
/// the line's spacing.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs: `Hx`, and `Hx`
/// `<a:br/>` `Hy`, highlighted at 12, 20, 32 and 54 pt in Calibri, Arial,
/// Malgun Gothic (`Hang`), Yu Gothic (`Jpan`), Microsoft YaHei (`Hans`)
/// and Microsoft JhengHei (`Hant`), a Hangul or Han letter leading each
/// East Asian line, at 80 %, 100 % and 150 % spacing: all 216 lines'
/// bands within 0.12 pt of this rule. Calibri reaches 0.957 of the size
/// above and 0.264 below, Arial 0.890 and 0.228, Malgun Gothic 1.112
/// and 0.218. A line whose break is in the theme's Calibri reaches as far
/// as Calibri does, and a Hangul letter the face lacks reaches as far as
/// the face it falls back to. CJK equality: the four scripts are measured
/// and held to the one rule.
#[must_use]
pub fn highlight_band_pt<I>(runs: I) -> Option<(f64, f64)>
where
    I: IntoIterator<Item = (f64, DecorationMetrics)>,
{
    runs.into_iter()
        .map(|(size_pt, m)| (m.highlight_above * size_pt, m.highlight_below * size_pt))
        .reduce(|(a, b), (c, d)| (a.max(c), b.max(d)))
        .map(|(above, below)| {
            (
                baseline_on_whole_point_pt(above),
                baseline_on_whole_point_pt(below),
            )
        })
}

/// Whether a `ulCodePageRange1` names a Chinese, Japanese or Korean code
/// page: bits 17 to 21 (JIS/Japan, Chinese Simplified, Korean Wansung,
/// Chinese Traditional, Korean Johab), every one of the four scripts
/// alike.
fn east_asian_code_page(range: u32) -> bool {
    const CJK_BITS: u32 = 0b1_1111 << 17;
    range & CJK_BITS != 0
}

/// An `OS/2` table's `ulCodePageRange1`, which exists from version 1 of
/// the table.
fn code_page_range(os2: &[u8]) -> Option<u32> {
    let version = os2.get(0..2).map(|b| u16::from_be_bytes([b[0], b[1]]))?;
    if version < 1 {
        return None;
    }
    os2.get(78..82)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// A face's highlight figures from its `usWinAscent` and
    /// `usWinDescent` over an em of 2048, as PowerPoint 16.113 for Mac's
    /// copies of the faces state them.
    fn win(ascent: f64, descent: f64) -> DecorationMetrics {
        let (highlight_above, highlight_below) =
            highlight_shares(ascent / 2048.0, descent / 2048.0);
        DecorationMetrics {
            highlight_above,
            highlight_below,
            ..DecorationMetrics::FALLBACK
        }
    }

    /// The highlight PowerPoint drew around each line of one face (pt
    /// above and below the drawn baseline) at 12, 20, 32 and 54 pt, one
    /// face per script: every one the rule gives. A band cut to 1.1 of the
    /// size, or split by the face's own ascent, misses most of them.
    #[test]
    fn a_highlight_reaches_the_single_line_extent_from_the_line_bottom() {
        let faces = [
            (
                "Calibri",
                win(1950.0, 550.0),
                [(11, 3), (19, 5), (31, 8), (52, 14)],
            ),
            (
                "Arial",
                win(1854.0, 434.0),
                [(11, 3), (18, 5), (28, 7), (48, 12)],
            ),
            (
                "Malgun Gothic",
                win(2229.0, 495.0),
                [(13, 3), (22, 4), (36, 7), (60, 12)],
            ),
            (
                "Yu Gothic",
                win(2017.0, 619.0),
                [(12, 3), (20, 6), (32, 9), (54, 15)],
            ),
            (
                "Microsoft YaHei",
                win(2167.0, 536.0),
                [(13, 3), (22, 5), (35, 8), (58, 13)],
            ),
            (
                "Microsoft JhengHei",
                win(2203.0, 521.0),
                [(13, 3), (22, 5), (35, 7), (59, 12)],
            ),
        ];
        for (name, metrics, drawn) in faces {
            for (size, (above, below)) in [12.0, 20.0, 32.0, 54.0].into_iter().zip(drawn) {
                let band = highlight_band_pt([(size, metrics)]);
                assert_eq!(
                    band,
                    Some((f64::from(above), f64::from(below))),
                    "{name} at {size} pt"
                );
            }
        }
    }

    /// A line holding two faces reaches as far as the farther of them on
    /// each side: Arial text ended by a break in Calibri at 32 pt drew 31
    /// above and 8 below (Arial alone 28 and 7), and Yu Gothic text whose
    /// Hangul fell back to Malgun Gothic at 20 pt drew 22 above (Malgun
    /// Gothic's) and 6 below (Yu Gothic's). Three runs, so the farthest is
    /// neither the first nor the last.
    #[test]
    fn a_line_of_several_faces_takes_the_farthest_reach_on_each_side() {
        let (calibri, arial) = (win(1950.0, 550.0), win(1854.0, 434.0));
        assert_eq!(
            highlight_band_pt([(32.0, arial), (32.0, calibri), (32.0, arial)]),
            Some((31.0, 8.0))
        );
        let (malgun, yu) = (win(2229.0, 495.0), win(2017.0, 619.0));
        assert_eq!(
            highlight_band_pt([(20.0, calibri), (20.0, malgun), (20.0, yu)]),
            Some((22.0, 6.0))
        );
        assert_eq!(highlight_band_pt(std::iter::empty()), None);
    }

    /// Calibri at 96 pt, the figures PowerPoint drew (pt below the
    /// baseline, snapped to the point): single underline 10.92 to 16.92,
    /// double 4.92 to 7.92 and 13.92 to 16.92, heavy 4.92 to 13.92.
    const CALIBRI: DecorationMetrics = DecorationMetrics::FALLBACK;
    const PT: f64 = 96.0 / 72.0;
    /// PowerPoint's PDF puts every edge on a whole point; the thickness
    /// is whole already, so an edge sits within half a point of ours.
    const SNAP: f64 = 0.55;

    fn edges(lines: &[DecorationLine]) -> Vec<(f64, f64)> {
        lines
            .iter()
            .map(|l| (l.top / PT, (l.top + l.height) / PT))
            .collect()
    }

    fn assert_edges(ours: &[(f64, f64)], drawn: &[(f64, f64)], what: &str) {
        assert_eq!(
            ours.len(),
            drawn.len(),
            "{what}: {ours:?} against {drawn:?}"
        );
        for (o, d) in ours.iter().zip(drawn) {
            assert!(
                (o.0 - d.0).abs() <= SNAP && (o.1 - d.1).abs() <= SNAP,
                "{what}: {ours:?} against {drawn:?}"
            );
        }
    }

    #[test]
    fn a_latin_double_underline_lies_a_thickness_either_side_of_the_single_top() {
        let size = 96.0 * PT;
        assert_edges(
            &edges(&underline_lines(
                UnderlineType::Single,
                &CALIBRI,
                size,
                None,
            )),
            &[(10.92, 16.92)],
            "single",
        );
        assert_edges(
            &edges(&underline_lines(
                UnderlineType::Double,
                &CALIBRI,
                size,
                None,
            )),
            &[(4.92, 7.92), (13.92, 16.92)],
            "double",
        );
        assert_edges(
            &edges(&underline_lines(UnderlineType::Heavy, &CALIBRI, size, None)),
            &[(4.92, 13.92)],
            "heavy",
        );
    }

    /// Calibri at 12 pt: the thickness (0.785 pt) is drawn as a whole
    /// point, and each line of a double underline too, so the two lines
    /// meet in one two-point band (PowerPoint: 0.12 to 1.12 and 1.12 to
    /// 2.12 below the baseline, the single line 1.12 to 2.12).
    #[test]
    fn a_small_double_underline_is_two_whole_points() {
        let size = 12.0 * PT;
        assert_edges(
            &edges(&underline_lines(
                UnderlineType::Double,
                &CALIBRI,
                size,
                None,
            )),
            &[(0.12, 1.12), (1.12, 2.12)],
            "double",
        );
        assert_edges(
            &edges(&underline_lines(
                UnderlineType::Single,
                &CALIBRI,
                size,
                None,
            )),
            &[(1.12, 2.12)],
            "single",
        );
    }

    /// Meiryo at 96 pt: `post` puts the underline 0.1001 of the em down,
    /// 0.0498 thick; PowerPoint drew the single line 10.04 to 15.04 and
    /// the double one 10.04 to 12.04 and 15.04 to 17.04.
    #[test]
    fn an_east_asian_double_underline_hangs_from_the_single_top() {
        let meiryo = DecorationMetrics {
            underline_edge: UnderlineEdge::Top(205.0 / 2048.0),
            underline_thickness: 102.0 / 2048.0,
            strike_top: 760.0 / 2048.0,
            strike_thickness: 108.0 / 2048.0,
            east_asian: true,
            ..DecorationMetrics::FALLBACK
        };
        let size = 96.0 * PT;
        assert_edges(
            &edges(&underline_lines(UnderlineType::Double, &meiryo, size, None)),
            &[(10.04, 12.04), (15.04, 17.04)],
            "double",
        );
    }

    /// The dash runs PowerPoint drew under `HHH...` in Calibri (pt from the
    /// run's start): at 48 pt (t 3) and 24 pt (t 2), heavy forms alike.
    #[test]
    fn a_dashed_underline_runs_in_units_of_the_single_thickness() {
        let runs = |kind, size: f64, width_pt: f64| -> Vec<(f64, f64)> {
            let lines = underline_lines(kind, &CALIBRI, size * PT, None);
            assert_eq!(lines.len(), 1, "{kind:?}");
            line_pieces(&lines[0], width_pt * PT)
                .into_iter()
                .take(6)
                .map(|piece| match piece {
                    DecorationPiece::Rect { x, w, .. } => (
                        (x / PT * 100.0).round() / 100.0,
                        ((x + w) / PT * 100.0).round() / 100.0,
                    ),
                    DecorationPiece::Polygon(_) => panic!("{kind:?} drew a polygon"),
                })
                .collect()
        };
        for (kind, drawn) in [
            (
                UnderlineType::Dotted,
                vec![(0.0, 3.0), (6.0, 9.0), (12.0, 15.0)],
            ),
            (
                UnderlineType::DottedHeavy,
                vec![(0.0, 3.0), (6.0, 9.0), (12.0, 15.0)],
            ),
            (
                UnderlineType::Dash,
                vec![(0.0, 9.0), (15.0, 24.0), (30.0, 39.0)],
            ),
            (
                UnderlineType::DashLongHeavy,
                vec![(0.0, 21.0), (33.0, 54.0), (66.0, 87.0)],
            ),
            (
                UnderlineType::DotDash,
                vec![(0.0, 9.0), (15.0, 18.0), (24.0, 33.0), (39.0, 42.0)],
            ),
            (
                UnderlineType::DotDotDashHeavy,
                vec![
                    (0.0, 9.0),
                    (15.0, 18.0),
                    (24.0, 27.0),
                    (33.0, 42.0),
                    (48.0, 51.0),
                ],
            ),
        ] {
            let ours = runs(kind, 48.0, 537.78);
            assert_eq!(&ours[..drawn.len()], &drawn[..], "{kind:?}");
        }
        // The last dash is cut at the run's end: Calibri at 24 pt (t 2),
        // long dashes 14 every 22 over a run 270 long end 264 to 270.
        let lines = underline_lines(UnderlineType::DashLong, &CALIBRI, 24.0 * PT, None);
        let last = line_pieces(&lines[0], 270.0 * PT).pop();
        assert!(
            matches!(last, Some(DecorationPiece::Rect { x, w, .. }) if (x / PT - 264.0).abs() < 1e-6 && ((x + w) / PT - 270.0).abs() < 1e-6),
            "{last:?}"
        );
    }

    /// A solid or dashed line ends on the whole point nearest to its run's
    /// end, a half going on, and the dash that end falls in is cut there
    /// or drawn past the run's own end: PowerPoint's readings for Calibri
    /// `HHHH` and `HHHHHHH` (t 1 below 24 pt, 2 to 32 pt, 3 at 40 pt).
    /// A piece that would start exactly at the end is not drawn at all.
    #[test]
    fn a_line_ends_on_the_whole_point_nearest_its_runs_end() {
        let last = |kind, size: f64, run_pt: f64| -> (f64, f64, usize) {
            let lines = underline_lines(kind, &CALIBRI, size * PT, None);
            let pieces = line_pieces(&lines[0], run_pt * PT);
            let count = pieces.len();
            match pieces.last() {
                Some(DecorationPiece::Rect { x, w, .. }) => (
                    (x / PT * 1000.0).round() / 1000.0,
                    ((x + w) / PT * 1000.0).round() / 1000.0,
                    count,
                ),
                other => panic!("{kind:?} drew {other:?}"),
            }
        };
        for (kind, size, run_pt, drawn) in [
            // 52.5 goes on to 53: the dash from 50 is drawn whole.
            (UnderlineType::Dash, 12.0, 52.5, (50.0, 53.0, 11)),
            // 61.25 rounds to 61: the dash from 60 is cut a point long.
            (UnderlineType::Dash, 14.0, 61.25, (60.0, 61.0, 13)),
            (UnderlineType::DashLong, 10.0, 25.0, (22.0, 25.0, 3)),
            (UnderlineType::DashLong, 40.0, 99.5, (99.0, 100.0, 4)),
            (UnderlineType::DashLong, 40.0, 174.125, (165.0, 174.0, 6)),
            (UnderlineType::DotDotDash, 54.0, 134.5, (132.0, 135.0, 10)),
            // The dot at 44 would start where 43.75 rounds to: none is drawn.
            (UnderlineType::Dotted, 10.0, 43.75, (42.0, 43.0, 22)),
            (UnderlineType::Dash, 18.0, 45.0, (40.0, 43.0, 9)),
            (UnderlineType::DotDash, 24.0, 60.0, (58.0, 60.0, 8)),
            (UnderlineType::Single, 11.0, 27.5, (0.0, 28.0, 1)),
            (UnderlineType::Single, 40.0, 99.5, (0.0, 100.0, 1)),
        ] {
            assert_eq!(
                last(kind, size, run_pt),
                drawn,
                "{kind:?} at {size} pt under a run {run_pt} pt long"
            );
        }
    }

    /// A heavy dashed line rounds its thickness down and a heavy solid one
    /// rounds it up: Calibri at 48 pt (t 3) drew 2.08 to 6.08 and 1.04 to
    /// 6.04 below the baseline, at 200 pt (t 13) 19 and 20 thick.
    #[test]
    fn a_heavy_dashed_line_rounds_its_thickness_down() {
        for (size, dotted, solid) in [(48.0, 4.0, 5.0), (200.0, 19.0, 20.0), (24.0, 3.0, 3.0)] {
            let h = |kind| underline_lines(kind, &CALIBRI, size * PT, None)[0].height / PT;
            assert!(
                (h(UnderlineType::DottedHeavy) - dotted).abs() < 1e-9,
                "{size}"
            );
            assert!((h(UnderlineType::Heavy) - solid).abs() < 1e-9, "{size}");
        }
    }

    fn wave_of(line: &DecorationLine) -> (f64, f64, f64, f64) {
        match line.stroke {
            LineStroke::Wave { stroke, amplitude } => (
                line.top / PT,
                (line.top + line.height) / PT,
                stroke / PT,
                amplitude / PT,
            ),
            other => panic!("not a wave: {other:?}"),
        }
    }

    /// Waves as PowerPoint drew them in Calibri (band top and bottom below
    /// the baseline, stroke, half period, all pt): wavy at 96 pt (t 6)
    /// 7.96 to 19.96, stroke 1, half period 11; at 300 pt (t 20) 23.92 to
    /// 63.92, half period 39; heavy at 96 pt stroke 3 half period 9, at
    /// 200 pt (t 13) stroke 7 half period 19; double at 96 pt two bands
    /// 4.96 to 10.96 and 10.96 to 16.96, half period 5, and at 24 pt (t 2)
    /// two flat one-point lines from 1.12 and 3.12.
    #[test]
    fn a_wave_fills_a_band_twice_the_thickness() {
        let close = |ours: (f64, f64, f64, f64), drawn: (f64, f64, f64, f64), what: &str| {
            assert!(
                (ours.0 - drawn.0).abs() <= SNAP
                    && (ours.1 - drawn.1).abs() <= SNAP
                    && (ours.2 - drawn.2).abs() < 1e-9
                    && (ours.3 - drawn.3).abs() < 1e-9,
                "{what}: {ours:?} against {drawn:?}"
            );
        };
        let one = |kind, size: f64| underline_lines(kind, &CALIBRI, size * PT, None);
        close(
            wave_of(&one(UnderlineType::Wavy, 96.0)[0]),
            (7.96, 19.96, 1.0, 11.0),
            "wavy 96",
        );
        close(
            wave_of(&one(UnderlineType::Wavy, 300.0)[0]),
            (23.92, 63.92, 1.0, 39.0),
            "wavy 300",
        );
        close(
            wave_of(&one(UnderlineType::WavyHeavy, 96.0)[0]),
            (7.96, 19.96, 3.0, 9.0),
            "heavy 96",
        );
        close(
            wave_of(&one(UnderlineType::WavyHeavy, 200.0)[0]),
            (16.0, 42.0, 7.0, 19.0),
            "heavy 200",
        );
        let double = one(UnderlineType::WavyDouble, 96.0);
        close(
            wave_of(&double[0]),
            (4.96, 10.96, 1.0, 5.0),
            "double 96 first",
        );
        close(
            wave_of(&double[1]),
            (10.96, 16.96, 1.0, 5.0),
            "double 96 second",
        );
        // Two, one and three points thick: a half at least two points tall
        // holds a wave of half period one below three, and follows `t`
        // from three up.
        for (size, first, second) in [
            (24.0, (1.0, 3.0, 1.0, 1.0), (3.0, 5.0, 1.0, 1.0)),
            (10.0, (-1.04, 0.96, 1.0, 1.0), (0.96, 2.96, 1.0, 1.0)),
            (40.0, (1.96, 4.96, 1.0, 2.0), (4.96, 7.96, 1.0, 2.0)),
        ] {
            let double = one(UnderlineType::WavyDouble, size);
            assert_eq!(double.len(), 2, "double {size}");
            close(wave_of(&double[0]), first, &format!("double {size} first"));
            close(
                wave_of(&double[1]),
                second,
                &format!("double {size} second"),
            );
        }
    }

    /// Where a wave ends, as PowerPoint 16.113 for Mac drew Calibri runs
    /// (run length, period, drawn end, all pt). The rows passing a whole
    /// period by under 0.45 pt stop on it and the rows passing it by more
    /// draw one period further; 6.23 against 12.48 at 10 pt brackets the
    /// slack from both sides, and the 14.952 pt run at a 6 pt period tells
    /// a whole period from a whole point.
    #[test]
    fn a_wave_ends_on_the_period_past_its_run_less_the_slack() {
        let crest_to_crest = |line: &DecorationLine| match line.stroke {
            LineStroke::Wave { amplitude, .. } => 2.0 * amplitude / PT,
            other => panic!("not a wave: {other:?}"),
        };
        for (kind, size, run, period, end) in [
            (UnderlineType::Wavy, 10.0, 6.23, 2.0, 6.0),
            (UnderlineType::Wavy, 10.0, 12.48, 2.0, 14.0),
            (UnderlineType::Wavy, 14.0, 26.222, 2.0, 26.0),
            (UnderlineType::Wavy, 18.0, 56.214, 2.0, 56.0),
            (UnderlineType::Wavy, 20.0, 48.46, 2.0, 50.0),
            (UnderlineType::Wavy, 24.0, 14.952, 6.0, 18.0),
            (UnderlineType::Wavy, 32.0, 99.936, 6.0, 102.0),
            (UnderlineType::Wavy, 54.0, 100.894, 14.0, 112.0),
            (UnderlineType::WavyHeavy, 28.0, 40.435, 4.0, 40.0),
            (UnderlineType::WavyHeavy, 40.0, 24.92, 8.0, 32.0),
            (UnderlineType::WavyDouble, 40.0, 124.424, 4.0, 124.0),
            (UnderlineType::WavyDouble, 54.0, 100.894, 6.0, 102.0),
            (UnderlineType::WavyDouble, 24.0, 44.952, 2.0, 46.0),
            (UnderlineType::WavyDouble, 10.0, 12.48, 2.0, 14.0),
        ] {
            let lines = underline_lines(kind, &CALIBRI, size * PT, None);
            for line in &lines {
                assert!(
                    (crest_to_crest(line) - period).abs() < 1e-9,
                    "{kind:?} {size}: period {} against {period}",
                    crest_to_crest(line)
                );
                let right = line_pieces(line, run * PT)
                    .iter()
                    .map(|piece| match piece {
                        DecorationPiece::Polygon(points) => {
                            points.iter().map(|p| p.0).fold(0.0, f64::max)
                        }
                        DecorationPiece::Rect { x, w, .. } => x + w,
                    })
                    .fold(0.0, f64::max)
                    / PT;
                assert!(
                    (right - end).abs() < 1e-6,
                    "{kind:?} {size} over {run}: ends at {right} against {end}"
                );
            }
        }
    }

    /// A wave's band starts half the thickness above the single line's
    /// top, rounded up to the whole point: PowerPoint 16.113 for Mac drew
    /// Calibri `HHHH` (saved as PDF) with the band a point above the
    /// single line at 18 pt (t 1) and 24 pt (t 2), two points at 40 pt
    /// (t 3) and 54 pt (t 4), each band `2t` tall, the heavy wave in the
    /// same place. The odd thicknesses are the rows that tell rounding up
    /// from an exact half.
    #[test]
    fn a_wave_band_lifts_half_the_thickness_rounded_up() {
        for (size, lift, band) in [
            (18.0, 1.0, 2.0),
            (24.0, 1.0, 4.0),
            (40.0, 2.0, 6.0),
            (54.0, 2.0, 8.0),
        ] {
            let single = underline_lines(UnderlineType::Single, &CALIBRI, size * PT, None)[0];
            for kind in [UnderlineType::Wavy, UnderlineType::WavyHeavy] {
                let wave = underline_lines(kind, &CALIBRI, size * PT, None)[0];
                assert!(
                    ((single.top - wave.top) / PT - lift).abs() < 1e-9,
                    "{kind:?} {size}: lifted {}",
                    (single.top - wave.top) / PT
                );
                if kind == UnderlineType::Wavy {
                    assert!((wave.height / PT - band).abs() < 1e-9, "{size}");
                }
            }
        }
    }

    /// A wave starts at a crest and runs whole periods past the run's end:
    /// Calibri wavy at 150 pt (half period 19) under a run 280.4 long ends
    /// at 304, sixteen half periods, where fifteen would reach 285.
    #[test]
    fn a_wave_runs_whole_periods() {
        let line = underline_lines(UnderlineType::Wavy, &CALIBRI, 150.0 * PT, None)[0];
        let pieces = line_pieces(&line, 280.4 * PT);
        let [DecorationPiece::Polygon(points)] = pieces.as_slice() else {
            panic!("{pieces:?}");
        };
        let right = points.iter().map(|p| p.0).fold(0.0, f64::max) / PT;
        assert!((right - 304.0).abs() < 1e-6, "{right}");
        assert!((points[0].1 - line.top).abs() < 1e-9, "starts at a crest");
        assert!(
            (points[1].1 - line.top - 19.0 * PT).abs() < 1e-9,
            "falls a half period"
        );
        let bottom = points.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        assert!(
            (bottom - (line.top + line.height)).abs() < 1e-9,
            "fills its band"
        );
    }

    /// Calibri at 96 and 48 pt: single strikethrough 24.08 to 18.08 and
    /// 11.96 to 8.96 pt above the baseline, double 30.08 to 24.08 with
    /// 18.08 to 12.08, and 14.96 to 11.96 with 8.96 to 5.96.
    #[test]
    fn a_double_strikethrough_lies_either_side_of_the_single_line() {
        for (size, single, double) in [
            (96.0, (-24.08, -18.08), [(-30.08, -24.08), (-18.08, -12.08)]),
            (48.0, (-11.96, -8.96), [(-14.96, -11.96), (-8.96, -5.96)]),
        ] {
            assert_edges(
                &edges(&strike_lines(StrikeType::Single, &CALIBRI, size * PT)),
                &[single],
                "single",
            );
            assert_edges(
                &edges(&strike_lines(StrikeType::Double, &CALIBRI, size * PT)),
                &double,
                "double",
            );
        }
        assert!(strike_lines(StrikeType::None, &CALIBRI, 20.0).is_empty());
        assert!(underline_lines(UnderlineType::None, &CALIBRI, 20.0, None).is_empty());
    }

    #[test]
    fn every_cjk_code_page_is_east_asian_and_a_latin_one_is_not() {
        let table = |version: u16, range: u32| {
            let mut t = vec![0u8; 86];
            t[0..2].copy_from_slice(&version.to_be_bytes());
            t[78..82].copy_from_slice(&range.to_be_bytes());
            t
        };
        // Japanese, Simplified Chinese, Korean Wansung, Traditional
        // Chinese and Korean Johab alike.
        for bit in 17..=21 {
            let range = code_page_range(&table(3, 1 << bit));
            assert!(range.is_some_and(east_asian_code_page), "bit {bit}");
        }
        assert!(!code_page_range(&table(3, 0x2000_01ff)).is_some_and(east_asian_code_page));
        assert_eq!(code_page_range(&table(0, 1 << 17)), None);
        assert_eq!(code_page_range(&[0, 1]), None);
    }

    /// CJK equality: each of the four scripts reaches the rule PowerPoint
    /// drew for it, and a face naming several takes Japanese or Korean,
    /// then Traditional Chinese, then Simplified Chinese.
    #[test]
    fn each_cjk_code_page_takes_its_own_underline_rule() {
        use UnderlineRule::{FaceMetrics, JapaneseKorean, TraditionalChinese};
        for (range, rule, face) in [
            (1 << 17, JapaneseKorean, "MS Gothic (Japanese)"),
            (1 << 19, JapaneseKorean, "Malgun Gothic (Korean Wansung)"),
            (1 << 21, JapaneseKorean, "Korean Johab"),
            (1 << 20, TraditionalChinese, "MingLiU (Traditional Chinese)"),
            (1 << 18, FaceMetrics, "SimSun (Simplified Chinese)"),
            (0x2000_01ff, FaceMetrics, "Calibri (Latin)"),
            (1 << 17 | 1 << 18, JapaneseKorean, "Hiragino Sans GB"),
            (1 << 17 | 1 << 20, JapaneseKorean, "Weibei TC"),
            (1 << 19 | 1 << 21, JapaneseKorean, "Apple SD Gothic Neo"),
            (1 << 18 | 1 << 20, TraditionalChinese, "Yuppy TC"),
            (0b1_1111 << 17, JapaneseKorean, "Arial Unicode MS"),
        ] {
            assert_eq!(UnderlineRule::of_code_pages(range), rule, "{face}");
        }
    }

    /// The repository's CJK face with its `OS/2.ulCodePageRange1` set to
    /// `range`, so one face reaches every script's rule.
    fn noto_with_code_pages(range: u32) -> FontFace {
        let mut data =
            crate::test_fonts::read("NotoSansCJKkr-Regular.otf").expect("the repository CJK face");
        let tables = usize::from(u16::from_be_bytes([data[4], data[5]]));
        let os2 = (0..tables)
            .map(|i| 12 + 16 * i)
            .find(|&record| &data[record..record + 4] == b"OS/2")
            .map(|record| {
                let b = &data[record + 8..record + 12];
                u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize
            })
            .expect("an OS/2 table");
        data[os2 + 78..os2 + 82].copy_from_slice(&range.to_be_bytes());
        FontFace::from_bytes(data, 0).expect("the patched face parses")
    }

    /// CJK equality, read from a face: the same face under the Japanese,
    /// Korean, Simplified Chinese and Traditional Chinese code pages takes
    /// each script's rule, and under a Latin one its `post` figures
    /// (Noto Sans CJK KR: `post` 0.125 down, 0.05 thick).
    #[test]
    fn a_face_takes_the_underline_rule_of_its_code_page() {
        let ratio = face_ascender_ratio(&noto_with_code_pages(0), LineHeightSource::PowerPoint)
            .expect("the face's ascender share");
        for (range, edge, thickness, east_asian, script) in [
            (1 << 17, UnderlineEdge::Top(0.1), 0.05, true, "Japanese"),
            (1 << 19, UnderlineEdge::Top(0.1), 0.05, true, "Korean"),
            (
                1 << 18,
                UnderlineEdge::Top(0.125),
                0.05,
                true,
                "Simplified Chinese",
            ),
            (
                1 << 20,
                UnderlineEdge::Bottom(SINGLE_LINE_PITCH_EM - ratio),
                0.05,
                true,
                "Traditional Chinese",
            ),
            (1, UnderlineEdge::Top(0.125), 0.05, false, "Latin"),
        ] {
            let metrics = DecorationMetrics::of_face(&noto_with_code_pages(range));
            assert_eq!(metrics.east_asian, east_asian, "{script}");
            assert!(
                (metrics.underline_thickness - thickness).abs() < 1e-3,
                "{script}: {metrics:?}"
            );
            let close = match (metrics.underline_edge, edge) {
                (UnderlineEdge::Top(a), UnderlineEdge::Top(b))
                | (UnderlineEdge::Bottom(a), UnderlineEdge::Bottom(b)) => (a - b).abs() < 1e-3,
                _ => false,
            };
            assert!(close, "{script}: {metrics:?} against {edge:?}");
        }
    }

    fn metrics_under(rule: UnderlineRule, post: (f64, f64), ratio: f64) -> DecorationMetrics {
        let (underline_edge, underline_thickness) = rule.underline(post.0, post.1, Some(ratio));
        DecorationMetrics {
            underline_edge,
            underline_thickness,
            east_asian: true,
            ..DecorationMetrics::FALLBACK
        }
    }

    /// The single underline PowerPoint drew for one face of each script
    /// (pt below the baseline, snapped to the point), against the rule its
    /// code page reaches: MS Gothic (Japanese) and Malgun Gothic (Korean)
    /// by the fixed tenth and twentieth of the em whatever their `post`
    /// says, Microsoft JhengHei and MingLiU (Traditional Chinese) from the
    /// bottom of the single line box, SimSun and Microsoft YaHei
    /// (Simplified Chinese) by `post`.
    #[test]
    fn each_script_draws_its_single_underline_where_powerpoint_did() {
        use UnderlineRule::{FaceMetrics, JapaneseKorean, TraditionalChinese};
        /// A face, its rule, its `post` figures, its ascender share and
        /// the edges PowerPoint drew at each size.
        type Case<'a> = (
            &'a str,
            UnderlineRule,
            (f64, f64),
            f64,
            &'a [(f64, (f64, f64))],
        );
        let cases: [Case; 6] = [
            (
                "MS Gothic",
                JapaneseKorean,
                (17.0 / 256.0, 19.0 / 256.0),
                1.2 * 220.0 / 256.0,
                &[
                    (96.0, (10.08, 15.08)),
                    (200.0, (20.04, 30.04)),
                    (48.0, (5.04, 7.04)),
                ],
            ),
            (
                "Malgun Gothic",
                JapaneseKorean,
                (400.0 / 2048.0, 119.0 / 2048.0),
                1.2 * 2229.0 / 2724.0,
                &[
                    (96.0, (9.96, 14.96)),
                    (300.0, (30.0, 45.0)),
                    (24.0, (2.04, 3.04)),
                ],
            ),
            (
                "Microsoft JhengHei",
                TraditionalChinese,
                (178.0 / 2048.0, 119.0 / 2048.0),
                1.2 * 2203.0 / 2724.0,
                &[
                    (96.0, (16.08, 22.08)),
                    (300.0, (52.08, 69.08)),
                    (400.0, (69.12, 92.12)),
                ],
            ),
            (
                "MingLiU",
                TraditionalChinese,
                (110.0 / 1024.0, 50.0 / 1024.0),
                1.2 * 820.0 / 1024.0,
                &[
                    (96.0, (18.04, 23.04)),
                    (300.0, (56.96, 71.96)),
                    (400.0, (75.96, 95.96)),
                ],
            ),
            (
                "SimSun",
                FaceMetrics,
                (22.0 / 256.0, 12.0 / 256.0),
                1.2 * 220.0 / 256.0,
                &[(96.0, (8.08, 13.08)), (200.0, (17.04, 26.04))],
            ),
            (
                "Microsoft YaHei",
                FaceMetrics,
                (178.0 / 2048.0, 129.0 / 2048.0),
                1.2 * 2167.0 / 2703.0,
                &[(96.0, (8.04, 14.04)), (300.0, (26.0, 45.0))],
            ),
        ];
        for (face, rule, post, ratio, drawn) in cases {
            let metrics = metrics_under(rule, post, ratio);
            for &(size, edge) in drawn {
                assert_edges(
                    &edges(&underline_lines(
                        UnderlineType::Single,
                        &metrics,
                        size * PT,
                        None,
                    )),
                    &[edge],
                    &format!("{face} at {size} pt"),
                );
            }
        }
    }
}
