//! The measurers for vertical columns.

use super::*;

/// A measurer for a body whose East Asian characters stand upright
/// (`vert="eaVert"`): an East Asian part of a run is as long as its
/// characters' vertical advances, and every other part keeps its width,
/// because the drawer turns those parts with the line and steps them by
/// their widths. Everything else is the inner measurer's answer.
///
/// The wrap and the alignment ask this for a line's length so the line
/// they lay out is the line the drawer draws; a measurer stepping a
/// Hangul column by the syllables' widths lays it out 8 % shorter than
/// it is drawn, and the last syllable of every full line lands past the
/// box.
pub struct UprightMeasurer<'a> {
    pub(super) inner: &'a dyn TextMeasurer,
}

/// The pitch of a vertical body's columns, as a factor of the font
/// size: a single-spaced line's, whatever the face.
///
/// A face's own vertical metrics (`vhea`, one em for a CJK face) are
/// not what PowerPoint draws: it pitches a vertical column as it pitches
/// a horizontal line. Measured in PowerPoint 16 for Mac on the corpus's
/// vertical-vert and vertical-vert270 decks, Malgun Gothic, Yu Gothic,
/// Microsoft YaHei and Microsoft JhengHei alike (CJK equality): an 18 pt
/// column follows a 24 pt one by 22 pt and the next 18 pt one by 22 pt,
/// the steps the horizontal line boxes take.
pub const VERTICAL_COLUMN_PITCH: f64 = 1.2;

/// A measurer for a body standing its text up (`vert`, `vert270`,
/// `eaVert`): the line height it answers is the column pitch
/// [`VERTICAL_COLUMN_PITCH`], and its ascender ratio and widths are the
/// inner measurer's, so the first column's baseline lies where the
/// first baseline of the same text laid out horizontally would.
///
/// Measured in PowerPoint 16 for Mac on the corpus's vertical-vert deck:
/// 24 pt titles in Malgun Gothic, Yu Gothic, Microsoft YaHei and
/// Microsoft JhengHei put their baselines 24, 22, 23 and 23 pt inside
/// the inset, what a horizontal line's Windows-metrics ascender ratio
/// gives on whole points; an em box set against the column's edge put
/// them 4 to 7 pt nearer that edge. The horizontal rule holds for all
/// four CJK scripts alike (CJK equality).
pub struct ColumnMeasurer<'a> {
    inner: &'a dyn TextMeasurer,
}

impl<'a> ColumnMeasurer<'a> {
    /// Lay `inner`'s lines out as the columns of a vertical body.
    #[must_use]
    pub fn new(inner: &'a dyn TextMeasurer) -> Self {
        Self { inner }
    }
}

impl TextMeasurer for ColumnMeasurer<'_> {
    fn measures_by_ratio(&self) -> bool {
        self.inner.measures_by_ratio()
    }

    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        self.inner
            .measure_text_width(text, font_size_pt, style, font_family, font_family_ea)
    }

    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.inner
            .measure_run_width(text, font_size_pt, style, props, chain)
    }

    fn measure_run_advances(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> Vec<f64> {
        self.inner
            .measure_run_advances(text, font_size_pt, style, props, chain)
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        self.inner
            .measure_run_glyphs(text, font_size_pt, style, props, chain)
    }

    fn measure_upright_advance(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.inner
            .measure_upright_advance(text, font_size_pt, style, props, chain)
    }

    fn measure_upright_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        self.inner
            .measure_upright_glyphs(text, font_size_pt, style, props, chain)
    }

    fn get_line_height_ratio(
        &self,
        _font_family: Option<&str>,
        _font_family_ea: Option<&str>,
    ) -> f64 {
        VERTICAL_COLUMN_PITCH
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.get_ascender_ratio(font_family, font_family_ea)
    }

    fn face_extents(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> Option<FaceExtents> {
        self.inner.face_extents(font_family, font_family_ea)
    }

    fn text_face_extents(&self, text: &str, props: &RunProperties) -> Vec<FaceExtents> {
        self.inner.text_face_extents(text, props)
    }

    fn stacked_cell(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> StackedCell {
        self.inner.stacked_cell(font_family, font_family_ea)
    }

    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.kumimoji_row(font_family, font_family_ea)
    }

    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.upright_centre(font_family, font_family_ea)
    }

    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.upright_glyph_centre(font_family, font_family_ea)
    }

    fn drawn_ascender_shares(&self, text: &str, props: &RunProperties) -> Vec<f64> {
        self.inner.drawn_ascender_shares(text, props)
    }

    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> crate::decoration::DecorationMetrics {
        self.inner.decoration_metrics(font_family, font_family_ea)
    }

    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<crate::decoration::DecorationMetrics> {
        self.inner.drawn_decoration_metrics(text, props)
    }

    fn atomic_run_box(&self, props: &RunProperties, font_size_pt: f64) -> Option<AtomicRunBox> {
        self.inner.atomic_run_box(props, font_size_pt)
    }
}
