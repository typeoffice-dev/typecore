//! Line metrics the font crate and the text layout share: the pt to px factor, the
//! single line pitch, whole-point baselines, the ascender ratio of a line set in
//! several faces, and the size a run that names none is drawn at.

use slideglance_units::Pt;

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
///
/// An offset from 0.010 pt below a half to 0.002 pt above it is drawn on
/// either point, at any size, and no rule tried settles which: Calibri
/// draws 203.496 pt at 61 pt on 203 and 206.496 pt at 36 pt on 207
/// (`testing/powerpoint-probes/text-metrics`, `Rounding near a half`). The
/// hundredths rule is kept there.
#[must_use]
pub fn baseline_on_whole_point_pt(offset_pt: f64) -> f64 {
    let hundredths = (offset_pt * 100.0 + 0.5).floor() / 100.0;
    (hundredths + 0.5).floor()
}

/// The share of a single-spaced line above the baseline for a line whose
/// set of faces have the single-line shares `shares`, each face's
/// `SINGLE_LINE_PITCH_EM × ascent / (ascent + descent)`
/// ([`crate::decoration::DecorationMetrics::ascender_share`]); `None` for
/// no face.
///
/// Each face splits its own single line at its share: the part above the
/// baseline is the share and the part below the rest of the
/// [`SINGLE_LINE_PITCH_EM`] line. The line takes the largest part above
/// and the largest part below among its faces, and its share is
/// `SINGLE_LINE_PITCH_EM` times the part above over the sum of the two. A
/// line of one face, or of faces all at one share (within [`SAME_SHARE`]),
/// keeps that share.
///
/// The faces are those the line's glyphs are drawn in and the Latin face
/// of the mark that ends it: the paragraph mark on a paragraph's last
/// line, the `<a:br>` on a line a break ends, none on a line that wraps; a
/// face a run names but draws nothing in does not count.
///
/// Measured in PowerPoint 16.113 for Mac on the text-metrics probe
/// (`testing/powerpoint-probes/text-metrics`, `Mixed faces`): stacks of
/// one-line paragraphs in Calibri, Arial, Noto Sans, Noto Sans CJK KR,
/// Malgun Gothic (`Hang`), Yu Gothic and Meiryo (`Jpan`) and Microsoft
/// JhengHei (`Hant`) alone and in runs naming a Latin and an East Asian
/// face, holding Han, Latin or both, at 10 to 72 pt and 90, 100 and
/// 150 %, with the paragraph mark in another face, `<a:br/>`, wrapping and
/// two runs on a line: this rule places all 3490 baselines of the
/// whole-point sizes on the point PowerPoint drew. Calibri with Noto Sans
/// CJK KR gives 0.94146, with Malgun Gothic 0.94573, with Yu Gothic
/// 0.92233, with Meiryo 0.87208. Moving one face's share a quarter of the
/// way toward a higher one misses 181 of them, the largest ascent and
/// descent in em 1057. A line an `<a:br>` in another face ends
/// (`Breaks in another face`: Arial text breaking in Malgun Gothic, Yu
/// Gothic, Microsoft YaHei (`Hans`) and Microsoft JhengHei and each of
/// them breaking in Arial, as a box's first line and its second, at 12 to
/// 54 pt and 80, 100 and 150 %) stands where this rule puts it in all 936
/// baselines, at 80 % too; a lift from the break's share toward the
/// text's on the line alone misses 15 of them.
#[must_use]
pub fn line_ascender_ratio(shares: impl IntoIterator<Item = f64>) -> Option<f64> {
    let mut shares = shares.into_iter();
    let first = shares.next()?;
    let (mut highest, mut lowest) = (first, first);
    for share in shares {
        highest = highest.max(share);
        lowest = lowest.min(share);
    }
    // Faces at one share, read from a face's tables by two routes that may
    // part in the last bits, keep the first as it is, so a line of one face
    // sets the same float it always has.
    if highest - lowest <= SAME_SHARE {
        return Some(first);
    }
    let below = SINGLE_LINE_PITCH_EM - lowest;
    (highest + below > 0.0).then(|| SINGLE_LINE_PITCH_EM * highest / (highest + below))
}

/// How far apart two single-line shares may lie and still be one face's.
pub const SAME_SHARE: f64 = 1e-9;

/// The size of the first run that names one, in pt; 18 pt when none does.
#[must_use]
pub fn default_font_size_of(paragraphs: &[Paragraph]) -> f64 {
    paragraphs
        .iter()
        .flat_map(|para| para.runs.iter())
        .find_map(|run| run.properties.font_size.map(Pt::raw))
        .unwrap_or(DEFAULT_FONT_SIZE)
}
