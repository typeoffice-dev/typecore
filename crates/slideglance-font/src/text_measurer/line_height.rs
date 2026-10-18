//! Line height and ascender ratios, and the stacked cells of vertical and kumimoji text.

use super::*;
use crate::decoration::{code_page_range, east_asian_code_page};

/// Where a family's line height is read from.
///
/// A knob rather than a rule, so a sweep can measure the sources against
/// each other on one tree. The default is [`Self::PowerPoint`], the
/// rule measured in PowerPoint itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineHeightSource {
    /// The face the family resolves to: its `hhea` ascender plus
    /// descender over its em, with no line gap. A family no face
    /// answers for takes the metrics table ([`OpentypeTextMeasurer`])
    /// or the default ratio ([`PairedTextMeasurer`]).
    Face,
    /// The metrics table for every family, whether or not a face
    /// answers: `text_measure::get_line_height_ratio`, which is what a
    /// render with no faces at all uses.
    Table,
    /// The face's `OS/2` Windows metrics, `usWinAscent + usWinDescent`
    /// over its em, which is the extent Windows and `LibreOffice` lay a
    /// line out by; the [`Self::Face`] reading when the face carries no
    /// `OS/2` table.
    WinMetrics,
    /// PowerPoint's rule: every single-spaced line is
    /// [`crate::line_metrics::SINGLE_LINE_PITCH_EM`] of its size, whatever
    /// the face, and the baseline divides that line in the proportion
    /// of the face's ascent to its descent (`OS/2` Windows metrics, or
    /// the typographic ones where `fsSelection` bit 7 asks for them).
    /// The measurement is on the function that divides the line.
    #[default]
    PowerPoint,
}

/// A face's line height as `source` reads it, or `None` for an em of
/// zero. [`LineHeightSource::Table`] is decided before a face is asked,
/// so here it reads as [`LineHeightSource::Face`].
pub(super) fn face_line_height_ratio(face: &FontFace, source: LineHeightSource) -> Option<f64> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return None;
    }
    let from_hhea = (f64::from(face.ascender()) + f64::from(face.descender()).abs()) / upem;
    Some(match source {
        LineHeightSource::PowerPoint => crate::line_metrics::SINGLE_LINE_PITCH_EM,
        LineHeightSource::Face | LineHeightSource::Table => from_hhea,
        LineHeightSource::WinMetrics => face
            .windows_metrics()
            .map_or(from_hhea, |(ascent, descent)| {
                (f64::from(ascent) + f64::from(descent)) / upem
            }),
    })
}

/// Where a single-spaced line's baseline sits below the line's top, as
/// a share of the font size, or `None` for an em of zero.
///
/// Under [`LineHeightSource::PowerPoint`] it is the
/// [`crate::line_metrics::SINGLE_LINE_PITCH_EM`] line divided in the
/// proportion of ascent to descent: measured in PowerPoint 16.113 for
/// Mac at 100 pt, a top-anchored box with no inset puts the first
/// baseline at 94.1 pt for Calibri (win 1950/550), 97.0 pt for Arial,
/// 97.9 pt for Malgun Gothic, 103.0 pt for MS Gothic and SimSun, and
/// 91.9 pt for Aptos and Yu Gothic, each within 0.5 pt of `120 ×
/// ascent / (ascent + descent)`. Aptos sets `fsSelection` bit 7 and is
/// divided by its typographic metrics; the others by `usWinAscent` and
/// `usWinDescent`. Every other source answers the face's ascender over
/// its em.
pub(crate) fn face_ascender_ratio(face: &FontFace, source: LineHeightSource) -> Option<f64> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return None;
    }
    let ascender = f64::from(face.ascender());
    if source != LineHeightSource::PowerPoint {
        return Some(ascender / upem);
    }
    let Some((ascent, descent)) = single_line_extent(face) else {
        return Some(ascender / upem);
    };
    Some(crate::line_metrics::SINGLE_LINE_PITCH_EM * ascent / (ascent + descent))
}

/// The ascent and descent PowerPoint divides a face's single line by, as
/// shares of the em: `usWinAscent` and `usWinDescent`, or the `OS/2`
/// typographic ascender and descender for a face that sets `fsSelection`
/// bit 7 (`USE_TYPO_METRICS`, which `ttf-parser`'s ascender and descender
/// read), or the `hhea` ones for a face with no `OS/2` table
/// ([`face_ascender_ratio`]). Noto Sans, which sets the bit, stood its
/// lines at its typographic share (0.94185) and not its Windows one
/// (0.88795) on the text-metrics probe. `None` for an em of zero or an
/// extent that is not positive.
pub(crate) fn single_line_extent(face: &FontFace) -> Option<(f64, f64)> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return None;
    }
    let use_typo = face
        .face()
        .tables()
        .os2
        .is_some_and(|os2| os2.use_typographic_metrics());
    let (ascent, descent) = match face.windows_metrics() {
        Some((a, d)) if !use_typo => (f64::from(a), f64::from(d)),
        _ => (
            f64::from(face.ascender()),
            f64::from(face.descender()).abs(),
        ),
    };
    (ascent + descent > 0.0).then(|| (ascent / upem, descent / upem))
}

/// A face's vertical metrics as shares of its em, for a layout that reads the face itself
/// rather than the single-line pitch PowerPoint sets body text by: a chart's titles and tick
/// labels and a diagram's node text ([`face_extents`], [`FaceExtents::face_line`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceExtents {
    /// The single line's ascent ([`single_line_extent`]).
    pub ascent: f64,
    /// The single line's descent.
    pub descent: f64,
    /// The `hhea` ascender, descender and line gap together.
    pub hhea_line: f64,
    /// The face's `OS/2.ulCodePageRange1` names a Japanese, Chinese or Korean code page.
    pub east_asian: bool,
}

/// The share of an East Asian face's single-line extent its own line takes
/// ([`FaceExtents::face_line`]).
pub const EAST_ASIAN_LINE_PER_EXTENT: f64 = 1.3;

/// A face's own line as shares of the size: how tall a single-spaced line of it is, and how
/// far of that lies below the baseline ([`FaceExtents::face_line`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceLine {
    /// The single-spaced line's height.
    pub line: f64,
    /// The part of the line below the baseline.
    pub descent: f64,
}

impl FaceExtents {
    /// The face's own line: the larger of its single-line extent and its `hhea` line, gap
    /// included, with the single-line descent below the baseline; in an East Asian face
    /// [`EAST_ASIAN_LINE_PER_EXTENT`] times the single-line extent, what that adds to the
    /// extent split evenly above and below it.
    ///
    /// PowerPoint 16.113.4 for Mac sets chart titles by this line
    /// (`testing/powerpoint-probes/chart-plot-area`), and PowerPoint 16.114 sets the node text
    /// of a diagram's drawing by it where a text box takes 1.2 of the size
    /// (`testing/powerpoint-probes/smartart-lines`: 1652 baselines in Calibri, Arial, Aptos,
    /// Candara, Times New Roman, Verdana, Tahoma, Yu Gothic, Malgun Gothic, Meiryo, MS
    /// Gothic, Batang, Gulim and Microsoft YaHei). CJK equality: the rule reads the face's
    /// code pages, whatever the script.
    #[must_use]
    pub fn face_line(&self) -> FaceLine {
        let extent = self.ascent + self.descent;
        if self.east_asian {
            let line = EAST_ASIAN_LINE_PER_EXTENT * extent;
            FaceLine {
                line,
                descent: self.descent + (line - extent) / 2.0,
            }
        } else {
            FaceLine {
                line: extent.max(self.hhea_line),
                descent: self.descent,
            }
        }
    }
}

/// [`FaceExtents`] of `face`, or `None` for an em of zero or a single-line extent that is
/// not positive.
pub(crate) fn face_extents(face: &FontFace) -> Option<FaceExtents> {
    let (ascent, descent) = single_line_extent(face)?;
    let upem = f64::from(face.units_per_em());
    let hhea = face.face().tables().hhea;
    let hhea_line =
        (f64::from(hhea.ascender) + f64::from(hhea.descender).abs() + f64::from(hhea.line_gap))
            / upem;
    let east_asian = face
        .face()
        .raw_face()
        .table(Tag::from_bytes(b"OS/2"))
        .and_then(code_page_range)
        .is_some_and(east_asian_code_page);
    Some(FaceExtents {
        ascent,
        descent,
        hhea_line,
        east_asian,
    })
}

/// How far one cell of a stacked (`vert="wordArtVert"`) column steps
/// down the column, and how far its baseline stands above the cell's
/// bottom, both as shares of the font size.
///
/// The column is as wide as a cell is tall: a character stands centred
/// across it, and the next column follows by the cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StackedCell {
    /// The cell's height down the column (and the column's width).
    pub pitch: f64,
    /// The cell's bottom below its baseline.
    pub descent: f64,
}

/// A stacked cell's height over the face's extent ([`stacked_cell_of`]).
pub const STACKED_CELL_PER_EXTENT: f64 = 7.0 / 6.0;

/// The share of the em a stacked cell gives up of a line gap the
/// face's single-line extent does not already hold ([`stacked_cell_of`]).
pub const STACKED_GAP_ALLOWANCE_EM: f64 = 0.1;

impl StackedCell {
    /// The cell [`STACKED_CELL_PER_EXTENT`] times `extent` tall, its
    /// baseline `descent` above its bottom.
    #[must_use]
    pub fn of_extent(extent: f64, descent: f64) -> Self {
        Self {
            pitch: STACKED_CELL_PER_EXTENT * extent,
            descent,
        }
    }
}

/// A stacked (`wordArtVert`) cell in `face`: [`STACKED_CELL_PER_EXTENT`]
/// times the larger of the face's single-line extent
/// (`single_line_extent`) and its `hhea` extent with the line gap less
/// [`STACKED_GAP_ALLOWANCE_EM`], whatever the paragraph's line spacing;
/// the baseline stands the single-line descent above the cell's bottom.
///
/// Measured in PowerPoint 16.113 for Mac on the vertical probe deck
/// (`SlideGlance/slideglance:testing/corpus/decks/probes/vertical.pptx`, slides 5, 6, 11, 12 and
/// 14 to 18), every face at 18 and 28 pt. Faces whose `hhea` gap is zero
/// or held inside their Windows extent step 7/6 of that extent within
/// 0.3 %: Calibri 1.4233 em, Arial 1.3033, Cambria 1.37, Meiryo 1.75,
/// Malgun Gothic 1.552, Microsoft YaHei 1.538, Microsoft JhengHei 1.551,
/// Aptos (typographic metrics) 1.423, Cordia New 1.617, Consolas 1.367,
/// Candara 1.427. Faces whose `hhea` gap lies outside it step 7/6 of the
/// `hhea` extent less 0.1 em: Yu Gothic and Yu Mincho 1.757, Batang and
/// Gulim 1.224, SimSun and KaiTi 1.213 within 0.3 %; MingLiU (1.302),
/// Bauhaus 93 (1.623) and Gabriola (2.05) step 1.5 to 3 % more than the
/// rule gives. Line spacing of 80, 100, 150 and 200 % and of 30 pt left
/// the cell where it was in all five faces it was set in. The first
/// baseline of a column stands its cell less the descent below the
/// column's top, within the whole point and the 0.24 pt grid of the PDF
/// PowerPoint places a baseline on.
/// CJK equality: the rule reads the face's tables, whatever the script,
/// and the probe holds Japanese, Korean, Simplified and Traditional
/// Chinese faces.
#[must_use]
pub fn stacked_cell_of(face: &FontFace) -> Option<StackedCell> {
    let (extent, descent) = stacked_extent(face)?;
    Some(StackedCell::of_extent(extent, descent))
}

/// The extent a stacked cell is 7/6 of ([`stacked_cell_of`]) and the
/// face's single-line descent, as shares of the em.
fn stacked_extent(face: &FontFace) -> Option<(f64, f64)> {
    let upem = f64::from(face.units_per_em());
    let (ascent, descent) = single_line_extent(face)?;
    let tables = face.face();
    let spaced = (f64::from(tables.ascender()) - f64::from(tables.descender())
        + f64::from(tables.line_gap()))
        / upem;
    Some((
        (ascent + descent).max(spaced - STACKED_GAP_ALLOWANCE_EM),
        descent,
    ))
}

/// How far one row of `kumimoji` digits steps down an upright
/// (`eaVert`) column in `face`, as a share of the font size: the single
/// line's pitch ([`crate::line_metrics::SINGLE_LINE_PITCH_EM`]) times the
/// part of the face's stacked extent ([`stacked_cell_of`]: the larger of
/// its single-line extent and its `hhea` extent with the line gap less
/// [`STACKED_GAP_ALLOWANCE_EM`]) above its single-line descent.
///
/// Measured in PowerPoint 16.113 for Mac on the vertical probe deck
/// (`SlideGlance/slideglance:testing/corpus/decks/probes/vertical.pptx`, slides 7 and 13), rows
/// of `12345` at 16, 24 and 36 pt: Arial 1.09 em, Microsoft YaHei 1.27,
/// Malgun Gothic 1.3125, Microsoft JhengHei 1.30, Batang and Gulim 1.08,
/// SimSun 1.07 within 1 %; Yu Gothic (1.455), whose `hhea` descent is
/// shorter than its Windows one, and MingLiU (1.10) within 2 %; Calibri
/// (1.154) and Meiryo (1.31) within 3 %.
/// CJK equality: the rule reads the face's tables, whatever the script,
/// and the probe holds Japanese, Korean, Simplified and Traditional
/// Chinese faces.
#[must_use]
pub fn kumimoji_row_of(face: &FontFace) -> Option<f64> {
    let (extent, descent) = stacked_extent(face)?;
    Some(crate::line_metrics::SINGLE_LINE_PITCH_EM * (extent - descent))
}

/// How far above the baseline the middle of `face`'s em box stands, as a
/// share of the font size: half the difference of the ascent and the
/// descent a single line is divided by (`single_line_extent`).
///
/// PowerPoint 16.113 for Mac stands the first column of a vertical East
/// Asian body `round(0.6 size) + round(centre * size)` points from the
/// box's right edge, `0.6 size` being half the column's 1.2 size. Measured
/// on `SlideGlance/slideglance:testing/corpus/decks/probes/vertical.pptx` (slides 34 to 37), one
/// box a size from 12 to 34 pt: the centre is 0.424 for Malgun Gothic
/// (Hangul), 0.342 for Yu Gothic (Japanese; its `OS/2` Windows extent, as
/// its `hhea` carries a line gap), 0.400 for Microsoft YaHei (Simplified
/// Chinese) and 0.410 for Microsoft JhengHei (Traditional Chinese), each
/// within 0.005 of this figure and every one of the 48 offsets fitted
/// exactly. CJK equality: the rule reads the face's tables, whatever the
/// script.
#[must_use]
pub fn upright_centre_of(face: &FontFace) -> Option<f64> {
    let (ascent, descent) = single_line_extent(face)?;
    Some((ascent - descent) / 2.0)
}

/// How far above the baseline the middle of the em box an upright East
/// Asian glyph is centred on stands, as a share of the font size: the
/// middle of the ideographic em box where the face's `BASE` table states
/// its `ideo` baseline (that baseline and half an em), else half the sum
/// of the `hhea` ascender and descender (a negative number), or of the
/// `OS/2` typographic ones where the `hhea` table states a line gap.
///
/// Measured on `SlideGlance/slideglance:testing/corpus/decks/probes/vertical.pptx` (slides 34 to
/// 37), 12 to 48 pt: Malgun Gothic, Microsoft YaHei and Microsoft JhengHei,
/// which state no `BASE` table and whose `hhea` line gap is zero, stand
/// where their `hhea` extent puts them; Yu Gothic, whose ideographic em
/// box runs from -246 units, at 0.380 of the size. Noto Sans CJK KR (`ideo`
/// at -120 of 1000 units, 0.380; its `hhea` extent would give 0.436) stood
/// its upright glyphs on the feature deck's `text/vertical-pitch` slide 12.16 and
/// 14.88 pt from the box's right inset at 18 and 24 pt, where its column
/// baselines of 19 and 24 pt less 0.380 of the size put them. CJK equality:
/// the rule reads the face's tables, whatever the script.
#[must_use]
pub fn upright_glyph_centre_of(face: &FontFace) -> Option<f64> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return None;
    }
    let tables = face.face();
    if let Some(ideo) = tables
        .raw_face()
        .table(ttf_parser::Tag::from_bytes(b"BASE"))
        .and_then(super::ideographic::ideographic_bottom)
    {
        return Some((f64::from(ideo) + upem / 2.0) / upem);
    }
    let (ascent, descent) = match tables.tables().os2 {
        Some(os2) if tables.line_gap() != 0 => (
            f64::from(os2.typographic_ascender()),
            f64::from(os2.typographic_descender()),
        ),
        _ => (f64::from(tables.ascender()), f64::from(tables.descender())),
    };
    Some(f64::midpoint(ascent, descent) / upem)
}
