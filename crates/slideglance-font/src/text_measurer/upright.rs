//! The upright measurer: every glyph set upright in a column.

use super::*;

impl<'a> UprightMeasurer<'a> {
    /// Stand the East Asian parts of what `inner` measures upright.
    #[must_use]
    pub fn new(inner: &'a dyn TextMeasurer) -> Self {
        Self { inner }
    }

    /// The glyphs of a `kumimoji` run's digits, two to a row: each row's
    /// length down the column on its first digit and nothing on its second,
    /// and each digit's glyphs as the row sets them across, unturned
    /// (`kumimoji` off).
    fn kumimoji_glyphs(
        &self,
        digits: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
    ) -> RunGlyphs {
        let flat = RunProperties {
            kumimoji: None,
            ..props.clone()
        };
        let row = kumimoji_row_px(self.inner, font_size_pt, props);
        let chars: Vec<char> = digits.chars().collect();
        let mut out = RunGlyphs::default();
        for pair in chars.chunks(2) {
            let text: String = pair.iter().collect();
            let across = self
                .inner
                .measure_run_glyphs(&text, font_size_pt, style, &flat, None);
            for (index, glyphs) in across.glyphs.into_iter().enumerate() {
                out.advances.push(if index == 0 { row } else { 0.0 });
                out.glyphs.push(glyphs);
            }
        }
        out
    }

    /// The glyphs of a part turned with the line: those `inner` draws it
    /// with lying down, each character a cluster of one glyph by itself
    /// drawn as a variable face's vertical form of it ([`turned_glyph`]),
    /// at that form's own advance. Every other character keeps its glyphs
    /// and advance lying down.
    ///
    /// PowerPoint 16.114 for Mac steps a turned substitute by its own
    /// advance: Noto Sans KR, JP, SC and TC, Noto Serif KR and SC and
    /// Source Han Sans VF draw `ˇ` and `˫` turned as the combining caron
    /// and acute their lookups give them, of no advance, and the ideograph
    /// after each follows one em after the one before
    /// (`testing/powerpoint-probes/vertical-text`, `forms`, the turned
    /// boxes).
    fn turned_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        let mut out = self
            .inner
            .measure_run_glyphs(text, font_size_pt, style, props, chain);
        // A character inside a cluster names no glyph; one that names a
        // single glyph and is followed by such a character starts a ligature.
        let alone: Vec<bool> = (0..out.glyphs.len())
            .map(|at| {
                out.glyphs
                    .get(at + 1)
                    .is_none_or(|next| next.as_ref().is_none_or(|next| !next.glyphs.is_empty()))
            })
            .collect();
        let px_per_em = font_size_pt * (96.0 / 72.0);
        for ((character, alone), advance) in out
            .glyphs
            .iter_mut()
            .zip(alone)
            .zip(out.advances.iter_mut())
        {
            if let Some(character) = character
                && let [glyph] = character.glyphs.as_mut_slice()
                && alone
            {
                let turned = turned_glyph(&character.face, GlyphId(glyph.id));
                if turned.0 == glyph.id {
                    continue;
                }
                glyph.id = turned.0;
                let upem = f64::from(character.face.units_per_em());
                if let Some(units) = character.face.glyph_hor_advance(turned)
                    && upem > 0.0
                {
                    let own = crate::shaping::snap_advance_px(f64::from(units) / upem * px_per_em);
                    *advance += own - glyph.advance;
                    glyph.advance = own;
                }
            }
        }
        out
    }

    /// How far a part turned with the line advances: its glyphs' advances
    /// as [`Self::turned_glyphs`] draws them.
    fn turned_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.turned_glyphs(text, font_size_pt, style, props, chain)
            .advances
            .iter()
            .sum()
    }
}

impl TextMeasurer for UprightMeasurer<'_> {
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
        let props = RunProperties {
            font_family: font_family.map(str::to_owned),
            font_family_ea: font_family_ea.map(str::to_owned),
            ..RunProperties::default()
        };
        self.measure_run_width(text, font_size_pt, style, &props, None)
    }

    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        text_measure::split_by_orientation(text, props.lang.as_deref())
            .iter()
            .map(|oriented| {
                let part = &oriented.part;
                if oriented.upright {
                    self.inner.measure_upright_advance(
                        &part.text,
                        font_size_pt,
                        style,
                        props,
                        chain,
                    )
                } else if props.kumimoji == Some(true) {
                    kumimoji_pieces(&part.text)
                        .iter()
                        .map(|piece| match piece {
                            KumimojiPiece::Digits(digits) => {
                                kumimoji_rows(digits)
                                    * kumimoji_row_px(self.inner, font_size_pt, props)
                            }
                            KumimojiPiece::Turned(text) => {
                                self.turned_width(text, font_size_pt, style, props, chain)
                            }
                        })
                        .sum()
                } else {
                    self.turned_width(&part.text, font_size_pt, style, props, chain)
                }
            })
            .sum()
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        // Part by part, as `measure_run_width` measures them: an upright
        // part stands upright, a `kumimoji` run's digits two to a row, every
        // other part turned with the line.
        let mut out = RunGlyphs::default();
        let mut extend = |glyphs: RunGlyphs| {
            out.advances.extend(glyphs.advances);
            out.glyphs.extend(glyphs.glyphs);
        };
        for oriented in text_measure::split_by_orientation(text, props.lang.as_deref()) {
            let part = oriented.part;
            if oriented.upright {
                extend(self.inner.measure_upright_glyphs(
                    &part.text,
                    font_size_pt,
                    style,
                    props,
                    chain,
                ));
            } else if props.kumimoji == Some(true) {
                for piece in kumimoji_pieces(&part.text) {
                    match piece {
                        KumimojiPiece::Digits(digits) => {
                            extend(self.kumimoji_glyphs(digits, font_size_pt, style, props));
                        }
                        KumimojiPiece::Turned(turned) => {
                            extend(self.turned_glyphs(turned, font_size_pt, style, props, chain))
                        }
                    }
                }
            } else {
                extend(self.turned_glyphs(&part.text, font_size_pt, style, props, chain));
            }
        }
        out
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
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        self.inner
            .get_line_height_ratio(font_family, font_family_ea)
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

    fn drawn_ascender_shares(&self, text: &str, props: &RunProperties) -> Vec<f64> {
        self.inner.drawn_ascender_shares(text, props)
    }

    fn atomic_run_box(&self, props: &RunProperties, font_size_pt: f64) -> Option<AtomicRunBox> {
        self.inner.atomic_run_box(props, font_size_pt)
    }
}
