//! The `TextMeasurer` trait: the measuring surface the layout code is written against.

use super::*;
use crate::memoising::MeasureMemo;

/// Pluggable text-width / line-height / ascender measurement.
///
/// The renderer's wrap pass and baseline-offset pass use this trait to
/// stay independent of the backend.
pub trait TextMeasurer {
    /// Estimated rendered pixel width of `text` at `font_size_pt`.
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64;

    /// Like [`Self::measure_text_width`] but accepts a pre-built CSS
    /// `font-family` chain string (KDD-15). Browser-backed measurers
    /// (canvas / wasm) use the chain verbatim so their measurement
    /// matches the rendered SVG `font-family` attribute exactly,
    /// eliminating wrap drift between measurement and render.
    ///
    /// The default implementation ignores the chain and forwards to
    /// [`Self::measure_text_width`] - native OpenType / heuristic
    /// backends do not need it because they consult font bytes
    /// directly via `font_family` / `font_family_ea`.
    ///
    /// Implementations should override this method only when the
    /// measurement backend is browser-driven (e.g. `OffscreenCanvas`).
    fn measure_text_width_with_chain(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        font_family_chain: Option<&str>,
    ) -> f64 {
        let _ = font_family_chain;
        self.measure_text_width(text, font_size_pt, style, font_family, font_family_ea)
    }

    /// The width of `text` drawn as part of a run with `props`.
    ///
    /// A run carries more than its two family names: its symbol
    /// family, its language and its alternate language, which together
    /// decide the faces the renderer tries and in what order. A measurer
    /// paired to the renderer needs all of it; one that measures by
    /// family name alone needs the two names, which is what the default
    /// hands to [`Self::measure_text_width_with_chain`] together with
    /// `chain` for a browser-backed measurer.
    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.measure_text_width_with_chain(
            text,
            font_size_pt,
            style,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            chain,
        )
    }

    /// How far each character of `text` moves the pen when the run is
    /// drawn, one entry per character in text order, summing to
    /// [`Self::measure_run_width`] less its tracking.
    ///
    /// A caret or a selection is placed by these, so they have to be the
    /// advances the drawer steps by: a kerned pair moves the second
    /// character, and a ligature's width sits on its first character
    /// with the rest at zero. The default measures each character alone,
    /// which is right for a measurer that measures by the character; a
    /// measurer that shapes answers from its shaped glyphs.
    fn measure_run_advances(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> Vec<f64> {
        per_character_advances(self, text, font_size_pt, style, props, chain)
    }

    /// What each character of `text` advances by and is drawn with when the run is
    /// drawn: [`Self::measure_run_advances`]' advances beside the glyphs and the face
    /// the drawer draws each character's cluster with, from one shaping, so a renderer
    /// draws the glyphs the line was placed by and never shapes or looks a character up
    /// again. The default names no glyph for any character, which is what a measurer
    /// that does not shape can say.
    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        RunGlyphs {
            advances: self.measure_run_advances(text, font_size_pt, style, props, chain),
            glyphs: vec![None; text.chars().count()],
        }
    }

    /// How far a vertical line advances past `text` standing upright,
    /// character by character, as `vert="eaVert"` stands East Asian
    /// characters: the sum of the faces' vertical advances, in px.
    ///
    /// The default answers the horizontal width, which is what a
    /// measurer that reads no `vmtx` can say and what a text-mode render
    /// lays out against. A measurer paired to the renderer reads the
    /// advance the drawer steps by.
    fn measure_upright_advance(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.measure_run_width(text, font_size_pt, style, props, chain)
    }

    /// Every character of `text` standing upright in a vertical line, each
    /// in a cell of its own: its advance down the line, as
    /// [`TextMeasurer::measure_upright_advance`] sums them, and the glyph
    /// that draws it, the face's vertical form (`vert`, `vrt2`) where it has
    /// one. The drawer stands these glyphs in their cells and never shapes or
    /// looks a character up again. The default names no glyph and answers
    /// each character's upright advance.
    fn measure_upright_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        let mut buf = [0_u8; 4];
        RunGlyphs {
            advances: text
                .chars()
                .map(|ch| {
                    self.measure_upright_advance(
                        ch.encode_utf8(&mut buf),
                        font_size_pt,
                        style,
                        props,
                        chain,
                    )
                })
                .collect(),
            glyphs: vec![None; text.chars().count()],
        }
    }

    /// Natural line-height (× fontSize) for the run's primary or EA
    /// font. Defaults to `1.2` when no metrics resolve.
    fn get_line_height_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>)
    -> f64;

    /// Ascender ratio (× fontSize) for the run's primary or EA font.
    /// Defaults to `1.0` when no metrics resolve.
    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64;

    /// The vertical metrics of the face the run's primary or EA font
    /// resolves to, the face [`Self::get_ascender_ratio`] reads; `None`
    /// for a measurer that holds no faces. A measurer that wraps another
    /// answers for the one it wraps.
    fn face_extents(
        &self,
        _font_family: Option<&str>,
        _font_family_ea: Option<&str>,
    ) -> Option<FaceExtents> {
        None
    }

    /// The vertical metrics of every face `text`, set in a run of `props`, is drawn in: one
    /// for each part of the text in one script, in their order, each the face that part
    /// draws in, so Hangul in a run naming a Latin and an East Asian family answers for the
    /// East Asian face. Empty text answers for the face [`Self::face_extents`] reads. The
    /// default answers that face for any text; a measurer that wraps another answers for
    /// the one it wraps.
    fn text_face_extents(&self, text: &str, props: &RunProperties) -> Vec<FaceExtents> {
        let _ = text;
        self.face_extents(
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
        )
        .into_iter()
        .collect()
    }

    /// One cell of a stacked (`vert="wordArtVert"`) column holding `text`
    /// (one character, or nothing for an empty line) of a run with `props`,
    /// as shares of the font size ([`StackedCell`]): the cell of the face
    /// the character is drawn in, so Hangul in a run naming a Latin and an
    /// East Asian family takes the East Asian face's cell and a space
    /// beside it the Latin face's.
    ///
    /// The default reads the cell from this measurer's line height
    /// ratio for the run's families, which is the face's extent for a
    /// measurer holding no faces; a measurer holding faces answers
    /// [`stacked_cell_of`] for the face the text resolves to. A measurer
    /// that wraps another answers for the one it wraps.
    fn stacked_cell(&self, text: &str, props: &RunProperties) -> StackedCell {
        let _ = text;
        let font_family = props.font_family.as_deref();
        let font_family_ea = props.font_family_ea.as_deref();
        let extent = self.get_line_height_ratio(font_family, font_family_ea);
        let ascent = self.get_ascender_ratio(font_family, font_family_ea);
        StackedCell::of_extent(extent, (extent - ascent).max(0.0))
    }

    /// How far one row of `kumimoji` digits steps down an upright
    /// column, as a share of the font size ([`kumimoji_row_of`]).
    ///
    /// The default reads it from this measurer's ascender ratio, which is
    /// the face's ascent for a measurer holding no faces; a measurer
    /// holding faces answers [`kumimoji_row_of`] for the face the
    /// families resolve to. A measurer that wraps another answers for
    /// the one it wraps.
    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        crate::line_metrics::SINGLE_LINE_PITCH_EM
            * self.get_ascender_ratio(font_family, font_family_ea)
    }

    /// How far above the baseline the middle of the em box stands for a
    /// run in these families, as a share of the font size
    /// ([`upright_centre_of`]).
    ///
    /// The default reads it from this measurer's ascender ratio, taking
    /// the face's extent as the single line's pitch; a measurer holding
    /// faces answers [`upright_centre_of`] for the face the families
    /// resolve to. A measurer that wraps another answers for the one it
    /// wraps.
    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let line = crate::line_metrics::SINGLE_LINE_PITCH_EM;
        let ascent = self.get_ascender_ratio(font_family, font_family_ea);
        (ascent - (line - ascent)) / 2.0
    }

    /// How far above the baseline the middle of the em box an upright East
    /// Asian glyph is centred on stands for a run in these families, as a
    /// share of the font size ([`upright_glyph_centre_of`]).
    ///
    /// The column a glyph stands in is placed by [`Self::upright_centre`]
    /// and the glyph is drawn about this figure, which is the same
    /// for a face whose `hhea` table states no line gap and differs
    /// where it does. The default answers [`Self::upright_centre`]; a
    /// measurer holding faces answers for the face the families resolve
    /// to, and one that wraps another answers for the one it wraps.
    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.upright_centre(font_family, font_family_ea)
    }

    /// Where the underline and strikethrough of a run in these families
    /// lie ([`crate::decoration`]): the figures of the face the run is
    /// measured in, or [`crate::decoration::DecorationMetrics::FALLBACK`]
    /// for a measurer that holds no faces.
    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> crate::decoration::DecorationMetrics {
        let _ = (font_family, font_family_ea);
        crate::decoration::DecorationMetrics::FALLBACK
    }

    /// The figures of every face a run with `props` draws `text` in: the
    /// face each script part is drawn in and each face a character it
    /// lacks falls back to, in text order, each once. A highlight reaches
    /// as far as the faces a line draws, so a Hangul, kana or Han letter
    /// drawn from a fallback face widens it as that face does (CJK
    /// equality: the four scripts are resolved alike).
    ///
    /// The default answers [`Self::decoration_metrics`] of the run's two
    /// families. The measurer paired to the renderer answers the faces
    /// path mode draws; a measurer beside a text-mode render answers the
    /// default, since the viewer picks the faces a `<text>` falls back to;
    /// one that wraps another answers for the one it wraps.
    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<crate::decoration::DecorationMetrics> {
        let _ = text;
        vec![self.decoration_metrics(
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
        )]
    }

    /// The single-line share above the baseline
    /// ([`crate::decoration::DecorationMetrics::ascender_share`]) of each
    /// face a run of `props` draws `text` in, which the line it stands on
    /// takes its share from with the Latin face of the mark ending it
    /// ([`crate::line_metrics::line_ascender_ratio`]). `text` holds what
    /// the run draws: a caller leaves out the spaces and the line breaks,
    /// in which no face draws anything.
    ///
    /// The default answers [`Self::get_ascender_ratio`] of the run's two
    /// families, which is every measurer that reads no face per character.
    /// The measurer paired to the renderer answers the faces path mode
    /// draws ([`Self::drawn_decoration_metrics`]): a Hangul, kana or Han
    /// letter the run's face lacks counts the face it falls back to, and a
    /// run naming a Latin and an East Asian face counts only the one its
    /// letters are drawn in (CJK equality: the four scripts are resolved
    /// alike). An equation's run, set by its own box, answers the
    /// families' ratio. A measurer that wraps another answers for the one
    /// it wraps.
    ///
    /// Measured in PowerPoint 16.113 for Mac on the text-metrics probe:
    /// Latin letters in a run naming Calibri and Noto Sans CJK KR stand at
    /// Calibri's share, Han letters in it at Noto Sans CJK KR's with the
    /// mark's Latin face, and Hangul in a Calibri run whose East Asian face
    /// is Yu Gothic or Meiryo, drawn in Malgun Gothic, at Calibri's with
    /// Malgun Gothic's.
    fn drawn_ascender_shares(&self, text: &str, props: &RunProperties) -> Vec<f64> {
        let _ = text;
        vec![self.get_ascender_ratio(
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
        )]
    }

    /// The box `props` occupies on its own, for a run this crate cannot
    /// measure from font metrics at all.
    ///
    /// A run standing in for an equation is the case this exists for:
    /// the characters it carries are a fallback a reader draws when it
    /// cannot draw the equation, so measuring them answers the wrong
    /// width, and the drawn height comes from the typeset box rather
    /// than from the run's font size. A run that answers a box here is
    /// treated as one unbreakable unit by the wrap and is never split.
    ///
    /// The default answers `None`, which is every run a measurer that
    /// knows only about fonts sees. A caller that can draw such a run
    /// supplies the box by wrapping the measurer it passes in, which is
    /// how the renderer reaches its equation typesetter from here
    /// without this crate depending on it.
    fn atomic_run_box(&self, props: &RunProperties, font_size_pt: f64) -> Option<AtomicRunBox> {
        let _ = (props, font_size_pt);
        None
    }

    /// Whether this measurer sizes text from ratios rather than from a
    /// face's own advances.
    ///
    /// A render that draws glyph outlines from real faces and measures
    /// by ratio lays every line out at a width the drawing does not
    /// keep: a tenth to a seventh out, in either direction depending on
    /// the script, so text overruns its box or falls short of it and
    /// nothing in the output says so. A caller that can see both halves
    /// asks this and records
    /// [`crate::FontReport::note_heuristic_measurement`].
    ///
    /// The default is `false`, which is every measurer built from
    /// faces; a measurer that wraps another answers for the one it
    /// wraps.
    fn measures_by_ratio(&self) -> bool {
        false
    }

    /// The memo this measurer keeps its answers in beyond one drawing, with the context it
    /// keeps them under ([`crate::MeasureMemo::context`]): a layout measuring through it may
    /// keep what it laid out there too ([`crate::MeasureMemo::lines`]). `None` for every
    /// measurer but a [`crate::MemoisingMeasurer`] sharing a memo; a measurer that changes
    /// what another answers (a column's, an upright one's) answers `None` as well, so a
    /// layout through it is not taken for one through the measurer it wraps.
    fn memo(&self) -> Option<(&MeasureMemo, u32)> {
        None
    }
}
