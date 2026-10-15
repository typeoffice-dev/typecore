//! Line metrics the font crate and the text layout share: the pt to px factor, the
//! single line pitch, whole-point baselines, the ascender ratio of a line drawn in
//! several faces, and the size a run that names none is drawn at.

use slideglance_units::Pt;

use crate::decoration::DecorationMetrics;
use crate::text_model::Paragraph;

/// Default font size when a run has no explicit size and no defaults
/// resolve.
pub const DEFAULT_FONT_SIZE: f64 = 18.0;

/// 96 / 72: the pt to px factor every vertical figure is converted with.
pub const PX_PER_PT: f64 = 96.0 / 72.0;

/// A single-spaced line's pitch as a share of its font size.
///
/// PowerPoint steps one baseline to the next by 1.2 of the font size at
/// `<a:spcPct val="100000"/>`, whatever the face: measured in
/// PowerPoint 16.113 for Mac on 22 faces (Calibri, Arial, Aptos,
/// Malgun Gothic, Yu Gothic, Microsoft YaHei, Microsoft JhengHei,
/// MS Gothic, Meiryo, SimSun, Batang, Gulim among them) at 60 and
/// 100 pt, every pitch is 72.0 and 120.0 pt exactly. A percent scales
/// that pitch: 90 % steps 1.08 of the size, 150 % 1.8, 300 % 3.6.
pub const SINGLE_LINE_PITCH_EM: f64 = 1.2;

/// Where PowerPoint draws a baseline that the line boxes put `offset_pt`
/// below the top of its block, in pt: on a whole point.
///
/// The offset is first held to the hundredth of a point (half up), the
/// unit PowerPoint states sizes in, and then rounded to the nearest whole
/// point, a half going down the block. The block's top is where the anchor
/// put it and is not itself rounded, so a centred or bottom-anchored block
/// keeps its fraction and every baseline in it lies a whole number of
/// points below that top.
///
/// Measured in PowerPoint 16.113 for Mac's own PDFs (which state every
/// position to 0.24 pt): three one-line paragraphs per box in Calibri,
/// Malgun Gothic (`Hang`), Yu Gothic (`Jpan`), Microsoft YaHei (`Hans`)
/// and Microsoft JhengHei (`Hant`) at 10 to 54 pt, at 90 %, 100 % and
/// 150 % spacing and at an exact 20 pt, in boxes whose tops carry a
/// fraction of a point, top-anchored, with Calibri also centred and
/// bottom-anchored: all 924 baselines lie within 0.12 pt of a whole point
/// below the block's top, and every one is the point this rule gives from
/// the unrounded line boxes. Rounding without the hundredths first misses
/// Calibri 11 pt's second line (23.496 pt, drawn at 24); holding the
/// offset to 1/50 or 1/64 of a point instead misses others.
#[must_use]
pub fn baseline_on_whole_point_pt(offset_pt: f64) -> f64 {
    let hundredths = (offset_pt * 100.0 + 0.5).floor() / 100.0;
    (hundredths + 0.5).floor()
}

/// The share of a single-spaced line above the baseline for a line drawn
/// in more than one face: `own`, the ratio of the face the run names
/// (the face its Latin letters draw in), moved toward each other face's
/// own ratio among `faces` (`SINGLE_LINE_PITCH_EM × ascent / (ascent +
/// descent)`, each face's single-line extent) by a quarter of the way
/// when that ratio is higher and by two thirds when it is lower, the
/// slopes [`first_line_lift_pt`] measured for a break in another face;
/// `own` where fewer than two faces are drawn
/// ([`TextMeasurer::drawn_ascender_ratio`]).
///
/// Measured in PowerPoint 16 for Mac on the first-line probe deck: one
/// Calibri run holding `Hxg` and Hangul, kana or Han text its face lacks
/// (drawn from Malgun Gothic or Microsoft JhengHei), and `Hxg` in Calibri
/// beside a run in Malgun Gothic, Yu Gothic, Microsoft YaHei or Microsoft
/// JhengHei in either order, at 12, 24 and 48 pt. Calibri's 0.936 moved
/// toward Malgun Gothic's 0.982 gives 0.948, toward Microsoft YaHei's
/// 0.962 0.943 and toward Yu Gothic's 0.918 0.924; each sets every first
/// baseline on the whole point PowerPoint drew it on, where the largest
/// ascent and descent (0.962 with Malgun Gothic) set the 12 and 48 pt
/// lines a point low. The same rule holds for the `한x` boxes in Yu
/// Gothic, Microsoft YaHei and Microsoft JhengHei whose Hangul is drawn in
/// Malgun Gothic ([`TextMeasurer::drawn_ascender_ratio`]). CJK equality:
/// the probe holds a face of each of the four scripts. A line holding
/// faces both above and below `own` takes both moves; no probe has
/// measured that case.
#[must_use]
pub fn drawn_faces_ascender_ratio(own: f64, faces: &[DecorationMetrics]) -> f64 {
    if faces.len() < 2 {
        return own;
    }
    let ratios = faces.iter().filter_map(|face| {
        let extent = face.highlight_above + face.highlight_below;
        let below = face.highlight_below * extent / SINGLE_LINE_PITCH_EM;
        let above = extent - below;
        (above + below > 0.0).then(|| SINGLE_LINE_PITCH_EM * above / (above + below))
    });
    mixed_line_ascender_ratio(own, ratios)
}

/// `own` moved toward the highest of `others` above it by a quarter of
/// the way and toward the lowest below it by two thirds
/// ([`drawn_faces_ascender_ratio`]).
#[must_use]
pub fn mixed_line_ascender_ratio(own: f64, others: impl IntoIterator<Item = f64>) -> f64 {
    let (mut highest, mut lowest) = (own, own);
    for ratio in others {
        highest = highest.max(ratio);
        lowest = lowest.min(ratio);
    }
    own + (highest - own) * 0.25 + (lowest - own) * (2.0 / 3.0)
}

/// The size of the first run that names one, in pt; 18 pt when none does.
#[must_use]
pub fn default_font_size_of(paragraphs: &[Paragraph]) -> f64 {
    paragraphs
        .iter()
        .flat_map(|para| para.runs.iter())
        .find_map(|run| run.properties.font_size.map(Pt::raw))
        .unwrap_or(DEFAULT_FONT_SIZE)
}
