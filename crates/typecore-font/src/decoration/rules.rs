//! Underline rules, the metrics they are drawn from and the highlight band.

use super::stand_ins::stood_in_for;
use super::*;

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

    /// The share of the face's single line above the baseline,
    /// `SINGLE_LINE_PITCH_EM × ascent / (ascent + descent)`: the
    /// [`SINGLE_LINE_PITCH_EM`] line less [`Self::highlight_below`], which
    /// is the part of it below the baseline.
    #[must_use]
    pub fn ascender_share(&self) -> f64 {
        SINGLE_LINE_PITCH_EM - self.highlight_below
    }

    /// The figures `face` states, each taken from [`Self::FALLBACK`]
    /// where the face states none or states a thickness of zero, with
    /// the single underline placed by the face's [`UnderlineRule`]. A face
    /// standing in for one a deck names takes the lines of that face
    /// ([`stood_in_for`]).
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
        if let Some(lines) = stood_in_for(face, face.weight() >= BOLD_WEIGHT_CUTOFF) {
            (post_top, post_thickness) = lines.underline;
            (metrics.strike_top, metrics.strike_thickness) = lines.strike;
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
pub(crate) fn east_asian_code_page(range: u32) -> bool {
    const CJK_BITS: u32 = 0b1_1111 << 17;
    range & CJK_BITS != 0
}

/// An `OS/2` table's `ulCodePageRange1`, which exists from version 1 of
/// the table.
pub(crate) fn code_page_range(os2: &[u8]) -> Option<u32> {
    let version = os2.get(0..2).map(|b| u16::from_be_bytes([b[0], b[1]]))?;
    if version < 1 {
        return None;
    }
    os2.get(78..82)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}
