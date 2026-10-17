//! Run measurement on the OpenType measurer: faces per run and the `TextMeasurer` implementation.

use super::*;

/// Whether the OpenType measurer shapes `ch` of a run whose `lang` is East
/// Asian or not (`east_asian_language`) in the East Asian slot: a wide East
/// Asian character, a shared mark or symbol PowerPoint draws in that slot
/// whatever the language ([`text_measure::EAST_ASIAN_SYMBOLS`]), or a
/// quotation mark it draws there under an East Asian language
/// ([`text_measure::EAST_ASIAN_QUOTES`]).
fn in_east_asian_slot(ch: char, east_asian_language: bool) -> bool {
    let code_point = u32::from(ch);
    text_measure::is_cjk_codepoint(code_point)
        || text_measure::classify_script_in(code_point, east_asian_language)
            == text_measure::Script::SharedCjk
}

/// The faces a run is measured in by [`OpentypeTextMeasurer`]: its own
/// Latin and East Asian faces where they resolve, and the face each of
/// the two slots falls back to where one does not.
pub(super) struct RunFaces {
    latin: Arc<FontFace>,
    pub(super) ea: Arc<FontFace>,
    /// The run's own resolved faces, the first slots a character either
    /// of the two lacks is looked for in.
    pub(super) own: Vec<Arc<FontFace>>,
}

impl RunFaces {
    /// The face a character is shaped in first: the East Asian slot's for
    /// an East Asian character (`is_ea`), the Latin slot's otherwise.
    fn slot(&self, is_ea: bool) -> &Arc<FontFace> {
        if is_ea { &self.ea } else { &self.latin }
    }

    /// Whether `face` is one of the run's own faces, by file and face
    /// index whatever axes it was pinned to.
    pub(super) fn is_own(&self, face: &FontFace) -> bool {
        let data = face.shared_data();
        self.own.iter().any(|own| {
            own.face_index() == face.face_index() && Arc::ptr_eq(&own.shared_data(), &data)
        })
    }

    /// Whether every character of `text`, in a run whose `lang` is `lang`,
    /// is shaped in one of the run's own faces: its slot face is the run's
    /// own and maps it to a glyph. A control character is drawn by no face
    /// and is skipped.
    pub(super) fn carry(&self, text: &str, lang: Option<&str>) -> bool {
        let east_asian_language = text_measure::is_east_asian_language(lang);
        text.chars().filter(|ch| !ch.is_control()).all(|ch| {
            let face = self.slot(in_east_asian_slot(ch, east_asian_language));
            self.is_own(face) && face.glyph_index(ch).is_some_and(|glyph| glyph.0 != 0)
        })
    }
}

impl OpentypeTextMeasurer {
    /// The faces a run naming `font_family` and `font_family_ea` is
    /// measured in, styled; `None` when nothing resolves and the chain
    /// ends in nothing, which is the heuristic's case.
    pub(super) fn run_faces(
        &self,
        text: &str,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> Option<RunFaces> {
        // When a bold variant face is registered, use it directly for
        // the run; `resolve_variant` answers `None` when no variant is
        // registered and the regular face measures.
        let styled = |family: Option<&str>| {
            if style.bold {
                family
                    .and_then(|n| self.resolver.resolve_variant(n, style))
                    .or_else(|| self.resolve_font(family))
            } else {
                self.resolve_font(family)
            }
        };
        // Variable-font axis selection (KDD-13): a variable face is
        // pinned to the run's weight and slant so its advances are the
        // instance's. A static face comes back unchanged.
        let latin_face = apply_style_variations(styled(font_family), style);
        let ea_face = apply_style_variations(styled(font_family_ea), style);
        let fallback = self
            .fallback_face(latin_face.as_ref(), ea_face.as_ref(), Some(text))
            .map(|face| Arc::new(face.clone()))?;
        let latin = latin_face.clone().unwrap_or_else(|| Arc::clone(&fallback));
        let ea = ea_face.clone().unwrap_or(fallback);
        Some(RunFaces {
            latin,
            ea,
            own: latin_face
                .into_iter()
                .chain(self.family_siblings(font_family, style).iter().cloned())
                .chain(ea_face)
                .chain(self.family_siblings(font_family_ea, style).iter().cloned())
                .collect(),
        })
    }

    /// `text` of a run whose `lang` is `lang` as the segments it is
    /// measured in: a segment per script part and, inside a part, per
    /// stretch of characters of the East Asian slot or the Latin one, the
    /// slot `lang` gives each ([`in_east_asian_slot`]), each shaped in its
    /// slot's face with a character that face lacks in the face that
    /// carries it ([`crate::fallback::faced_segment`]). `None` when no
    /// face resolves.
    ///
    /// Shaped rather than read off `hmtx`, because the drawer shapes: a
    /// kerned pair or a ligature is measured at the width it is drawn at.
    #[must_use]
    pub fn faced_segments(
        &self,
        text: &str,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        lang: Option<&str>,
        options: ShapeOptions,
    ) -> Option<Vec<crate::fallback::FacedSegment>> {
        let faces = self.run_faces(text, style, font_family, font_family_ea)?;
        Some(self.segments_in(&faces, text, style, lang, options))
    }

    /// [`Self::faced_segments`] in faces already resolved for the run.
    pub(super) fn segments_in(
        &self,
        faces: &RunFaces,
        text: &str,
        style: FontStyle,
        lang: Option<&str>,
        options: ShapeOptions,
    ) -> Vec<crate::fallback::FacedSegment> {
        let fallbacks = || {
            crate::fallback::FallbackFaces::from_faces(
                faces.own.clone(),
                // The run's East Asian face draws the clusters the linked
                // faces are asked for, so its letterform picks the lists.
                crate::fallback::LinkedFaces::new(
                    &*self.resolver,
                    crate::fallback::link_style_of(Some(&faces.ea)),
                    text,
                    lang,
                ),
                self.resolver.declared_faces(),
                self.default_fonts.clone(),
                style,
                lang,
            )
        };
        let east_asian_language = text_measure::is_east_asian_language(lang);
        let mut out = Vec::new();
        for part in text_measure::split_by_script(text) {
            let mut stretch = String::new();
            let mut stretch_is_ea: Option<bool> = None;
            let mut flush = |stretch: &mut String, is_ea: bool| {
                if stretch.is_empty() {
                    return;
                }
                let face = faces.slot(is_ea);
                out.push(crate::fallback::faced_segment(
                    face, stretch, options, fallbacks,
                ));
                stretch.clear();
            };
            for ch in part.text.chars() {
                let is_ea = in_east_asian_slot(ch, east_asian_language);
                if stretch_is_ea.is_some_and(|held| held != is_ea) {
                    flush(&mut stretch, !is_ea);
                }
                stretch_is_ea = Some(is_ea);
                stretch.push(ch);
            }
            if let Some(is_ea) = stretch_is_ea {
                flush(&mut stretch, is_ea);
            }
        }
        out
    }

    /// The characters of `text`, in a run whose `lang` is `lang`, no face
    /// this measurer reaches carries: neither the run's own faces, nor a
    /// face the set declares, nor the chain's end. Each draws the run's
    /// face's `.notdef`. Empty when every character is carried or no face
    /// resolves at all.
    #[must_use]
    pub fn uncovered_clusters(
        &self,
        text: &str,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        lang: Option<&str>,
    ) -> Vec<String> {
        let options = ShapeOptions {
            missing_glyph: self.missing_glyph,
            ..ShapeOptions::default()
        };
        self.faced_segments(text, style, font_family, font_family_ea, lang, options)
            .unwrap_or_default()
            .iter()
            .flat_map(|segment| segment.uncovered().map(str::to_owned).collect::<Vec<_>>())
            .collect()
    }

    /// The width of `text`, in a run whose `lang` is `lang`, shaped with
    /// `options`, or the heuristic's when no face resolves.
    #[allow(clippy::too_many_arguments)]
    fn shaped_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        lang: Option<&str>,
        options: ShapeOptions,
    ) -> f64 {
        match self.faced_segments(text, style, font_family, font_family_ea, lang, options) {
            Some(segments) => segments
                .iter()
                .map(|segment| segment.advance_px(font_size_pt))
                .sum(),
            // Nothing resolves: the heuristic answers, so a caller still
            // gets a usable number.
            None => HeuristicTextMeasurer.measure_text_width(
                text,
                font_size_pt,
                style,
                font_family,
                font_family_ea,
            ),
        }
    }

    /// The shaping options a run with `props` is measured with: the
    /// deck's kerning, as the drawer kerns it, and this measurer's
    /// missing-glyph advance.
    fn options_for(&self, props: &RunProperties, font_size_pt: f64) -> ShapeOptions {
        ShapeOptions::for_run_with(props, font_size_pt, KernThreshold::Deck, self.missing_glyph)
    }
}

impl TextMeasurer for OpentypeTextMeasurer {
    /// A run named by its two families alone, which carries no kerning
    /// request and no language, so it is shaped unkerned and its
    /// quotation marks in the Latin slot.
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        let options = ShapeOptions {
            missing_glyph: self.missing_glyph,
            ..ShapeOptions::default()
        };
        self.shaped_width(
            text,
            font_size_pt,
            style,
            font_family,
            font_family_ea,
            None,
            options,
        )
    }

    /// Kerned where the run asks for it, as the drawer kerns it.
    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> f64 {
        self.shaped_width(
            text,
            font_size_pt,
            style,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            props.lang.as_deref(),
            self.options_for(props, font_size_pt),
        )
    }

    fn measure_run_advances(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> Vec<f64> {
        match self.faced_segments(
            text,
            style,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            props.lang.as_deref(),
            self.options_for(props, font_size_pt),
        ) {
            Some(segments) => crate::fallback::character_advances(&segments, font_size_pt),
            None => per_character_advances(self, text, font_size_pt, style, props, chain),
        }
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        match self.faced_segments(
            text,
            style,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            props.lang.as_deref(),
            self.options_for(props, font_size_pt),
        ) {
            Some(segments) => RunGlyphs {
                advances: crate::fallback::character_advances(&segments, font_size_pt),
                glyphs: crate::fallback::character_glyphs(&segments, font_size_pt),
            },
            None => RunGlyphs {
                advances: per_character_advances(self, text, font_size_pt, style, props, chain),
                glyphs: vec![None; text.chars().count()],
            },
        }
    }

    fn get_line_height_ratio(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        if self.line_height_source == LineHeightSource::Table {
            return text_measure::get_line_height_ratio(font_family, font_family_ea);
        }
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        // Nothing resolves: the fallback metrics table answers, as it
        // answers the widths of the same family, so one family is
        // measured by one set of metrics.
        let Some(face) = self.fallback_face(latin.as_ref(), ea.as_ref(), None) else {
            return text_measure::get_line_height_ratio(font_family, font_family_ea);
        };
        face_line_height_ratio(face, self.line_height_source).unwrap_or(DEFAULT_LINE_HEIGHT_RATIO)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        let Some(face) = self.fallback_face(latin.as_ref(), ea.as_ref(), None) else {
            return DEFAULT_ASCENDER_RATIO;
        };
        face_ascender_ratio(face, self.line_height_source).unwrap_or(DEFAULT_ASCENDER_RATIO)
    }

    fn face_extents(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> Option<FaceExtents> {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        face_extents(self.fallback_face(latin.as_ref(), ea.as_ref(), None)?)
    }

    fn stacked_cell(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> StackedCell {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .and_then(stacked_cell_of)
            .unwrap_or_else(|| {
                StackedCell::of_extent(
                    text_measure::get_line_height_ratio(font_family, font_family_ea),
                    0.0,
                )
            })
    }

    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .and_then(kumimoji_row_of)
            .unwrap_or_else(|| {
                crate::line_metrics::SINGLE_LINE_PITCH_EM
                    * text_measure::get_ascender_ratio(font_family, font_family_ea)
            })
    }

    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .and_then(upright_centre_of)
            .unwrap_or_else(|| {
                let line = crate::line_metrics::SINGLE_LINE_PITCH_EM;
                let ascent = text_measure::get_ascender_ratio(font_family, font_family_ea);
                (ascent - (line - ascent)) / 2.0
            })
    }

    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .and_then(upright_glyph_centre_of)
            .unwrap_or_else(|| self.upright_centre(font_family, font_family_ea))
    }

    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> crate::decoration::DecorationMetrics {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .map_or(crate::decoration::DecorationMetrics::FALLBACK, |face| {
                crate::decoration::DecorationMetrics::of_face(face)
            })
    }
}
