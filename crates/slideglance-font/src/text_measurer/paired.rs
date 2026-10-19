//! The measurer that pairs a primary face with a drawn one.

use super::*;

/// A measurer that sizes a run in the face the renderer will draw it in.
///
/// It holds the renderer's own resolver, the end of the chain that path
/// mode draws through, and for every segment of a run it builds the
/// same candidate list ([`crate::candidates::build_font_family_candidates`])
/// and walks it with the same function
/// ([`crate::candidates::resolve_run_face`]). The width is then the sum
/// of that face's advances, a missing glyph stepping by that face's own
/// `.notdef` advance, exactly as [`crate::text_path`] steps when it
/// draws. Nothing is measured in a face nobody draws, because no other
/// face is ever asked.
///
/// [`TextMeasurer::measure_text_width`], which names two families and
/// no run, cannot know the symbol family, the language or the theme
/// entry a run reaches, so it measures the text as one segment through
/// the same walk with a run carrying only those two names.
///
/// [`Self::with_named_metrics`] measures the families it names by rows
/// of the extracted table instead ([`crate::extracted_metrics`]), so a
/// caller can lay text out as the named face would where another face
/// draws it.
pub struct PairedTextMeasurer<'a> {
    resolver: &'a dyn FontResolver,
    script_fonts: &'a ScriptFontContext,
    /// What the chain is built with; the default order unless
    /// [`Self::with_chain_order`] said otherwise.
    chain: FontChain<'a>,
    /// Where a line height is read from; [`LineHeightSource::PowerPoint`]
    /// unless [`Self::with_line_height_source`] said otherwise.
    line_height_source: LineHeightSource,
    /// The families whose widths come from extracted rows, each with the
    /// family whose row it reads ([`Self::with_named_metrics`]); none
    /// unless asked.
    named_metrics: Option<&'a BTreeMap<String, String>>,
}

/// One script part of a run as it is measured: its text, the segment
/// that draws it (`None` where nothing does), and the extracted face its
/// widths come from where the run names a family measured by its row.
struct MeasuredPart {
    text: String,
    segment: Option<crate::fallback::FacedSegment>,
    named: Option<&'static ExtractedFace>,
}

impl MeasuredPart {
    /// Each character's advance in px at `font_size_pt`: the extracted
    /// face's advance for a character it maps, placed on PowerPoint's
    /// advance grid as a drawn advance is, else the drawn one.
    fn advances(&self, font_size_pt: f64) -> Vec<f64> {
        let drawn = match &self.segment {
            Some(segment) => {
                crate::fallback::character_advances(std::slice::from_ref(segment), font_size_pt)
            }
            // A part nothing draws advances nothing.
            None => vec![0.0; self.text.chars().count()],
        };
        let Some(named) = self.named else {
            return drawn;
        };
        let scale = font_size_pt * (96.0 / 72.0) / f64::from(named.units_per_em.max(1));
        self.text
            .chars()
            .zip(drawn)
            .map(|(c, px)| {
                named.advance(c).map_or(px, |a| {
                    crate::shaping::snap_advance_px(f64::from(a) * scale)
                })
            })
            .collect()
    }

    fn width(&self, font_size_pt: f64) -> f64 {
        match (&self.segment, self.named) {
            (Some(segment), None) => segment.advance_px(font_size_pt),
            _ => self.advances(font_size_pt).iter().sum(),
        }
    }
}

impl<'a> PairedTextMeasurer<'a> {
    /// Pairs the measurer to `resolver`, which is the resolver the
    /// renderer draws through, and to the deck's theme script fonts.
    #[must_use]
    pub fn new(
        resolver: &'a dyn FontResolver,
        script_fonts: &'a ScriptFontContext,
        mapping: &'a FontMapping,
        cjk_platform: CjkPlatform,
    ) -> Self {
        Self {
            resolver,
            script_fonts,
            chain: FontChain::new(mapping, cjk_platform),
            line_height_source: LineHeightSource::default(),
            named_metrics: None,
        }
    }

    /// The same measurer taking the widths of text set in each family
    /// `rows` names from the row of the family it maps to in the extracted
    /// table, at the run's weight and slant: a character the row maps
    /// advances by the row, any other by the face that draws it. Line
    /// heights, glyphs and every family not named stay the drawing face's.
    /// A row holds no kerning, so a kerned run measures unkerned.
    #[must_use]
    pub fn with_named_metrics(mut self, rows: &'a BTreeMap<String, String>) -> Self {
        self.named_metrics = Some(rows);
        self
    }

    /// The extracted face a part's widths come from: the row
    /// [`Self::with_named_metrics`] maps the family the run's candidates
    /// name first to, when it names that family and the table holds the
    /// row.
    fn named_face(
        &self,
        segment: &str,
        script: text_measure::Script,
        props: &RunProperties,
        theme_fallback: Option<&str>,
    ) -> Option<&'static ExtractedFace> {
        let rows = self.named_metrics?;
        let slots = crate::candidates::script_font_slots(script, segment, props, theme_fallback);
        let candidates = crate::candidates::build_font_family_candidates_with(
            &slots,
            self.chain,
            self.script_fonts,
        );
        let name = candidates.first()?.name.as_str();
        let (_, row) = rows.iter().find(|(f, _)| f.eq_ignore_ascii_case(name))?;
        let weight = if props.bold.unwrap_or(false) {
            700
        } else {
            400
        };
        crate::extracted_metrics::extracted_face(row, weight, props.italic.unwrap_or(false))
    }

    /// The same measurer walking its chain in `order`, which is the
    /// order the renderer it is paired to walks.
    #[must_use]
    pub fn with_chain_order(mut self, order: &'a ChainOrder) -> Self {
        self.chain = self.chain.with_order(order);
        self
    }

    /// The same measurer with the chain's missing-glyph advance and
    /// kerning threshold, which are the drawer's.
    #[must_use]
    pub fn with_shaping(
        mut self,
        missing_glyph: MissingGlyphAdvance,
        kern_threshold: KernThreshold,
    ) -> Self {
        self.chain = self
            .chain
            .with_missing_glyph(missing_glyph)
            .with_kern_threshold(kern_threshold);
        self
    }

    /// The same measurer reading its line heights from `source`.
    #[must_use]
    pub fn with_line_height_source(mut self, source: LineHeightSource) -> Self {
        self.line_height_source = source;
        self
    }

    /// The face the renderer draws `segment` of a run with `props` in.
    fn face_for(
        &self,
        segment: &str,
        script: text_measure::Script,
        props: &RunProperties,
        theme_fallback: Option<&str>,
    ) -> Option<Arc<FontFace>> {
        self.upright_face_for(segment, script, props, theme_fallback)
            .map(|(face, _)| face)
    }

    /// [`Self::face_for`] with the vertical forms an upright character of
    /// the segment takes: the forms of the family the run's candidates name
    /// first, the face PowerPoint draws it in, read from the face drawing it
    /// when that face is the family and from the family's extracted forms
    /// when another face draws in its stead ([`VerticalForms::for_family`]).
    fn upright_face_for(
        &self,
        segment: &str,
        script: text_measure::Script,
        props: &RunProperties,
        theme_fallback: Option<&str>,
    ) -> Option<(Arc<FontFace>, VerticalForms)> {
        let slots = crate::candidates::script_font_slots(script, segment, props, theme_fallback);
        let candidates = crate::candidates::build_font_family_candidates_with(
            &slots,
            self.chain,
            self.script_fonts,
        );
        let face = crate::candidates::resolve_run_face(
            self.resolver,
            props,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            theme_fallback,
            &candidates,
            segment,
        )
        .0?;
        let forms = VerticalForms::for_family(
            candidates.first().map(|c| c.name.as_str()),
            &face,
            props.italic.unwrap_or(false),
        );
        Some((face, forms))
    }

    /// Every script part of `text` as the segment it is drawn as: the face
    /// the renderer draws the part in, with a cluster that face lacks in
    /// the face that carries it, through the call the drawer makes. `None`
    /// for a part the resolver finds no face for, which draws nothing.
    fn faced_parts(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
    ) -> Vec<MeasuredPart> {
        // The renderer decides the theme entry once per run, from the
        // whole run's text, and the faces once per script segment.
        let theme_fallback = self.script_fonts.fallback_for_run(
            text,
            props.lang.as_deref(),
            props.alt_lang.as_deref(),
        );
        let styled = RunProperties {
            bold: Some(style.bold || props.bold.unwrap_or(false)),
            italic: Some(style.italic || props.italic.unwrap_or(false)),
            ..props.clone()
        };
        let options = ShapeOptions::for_run_with(
            props,
            font_size_pt,
            self.chain.kern_threshold,
            self.chain.missing_glyph,
        );
        text_measure::split_run_by_script(text, props.lang.as_deref())
            .into_iter()
            .map(|part| {
                // The face comes back styled already: a bold or italic
                // face where one is supplied, a variable face with its
                // axes pinned, the same answer the drawer takes.
                let segment = self
                    .face_for(&part.text, part.script, &styled, theme_fallback)
                    .map(|face| {
                        crate::fallback::faced_run_segment(
                            self.resolver,
                            &face,
                            &styled,
                            part.script,
                            &part.text,
                            self.script_fonts,
                            theme_fallback,
                            options,
                        )
                    });
                let named = self.named_face(&part.text, part.script, &styled, theme_fallback);
                MeasuredPart {
                    text: part.text,
                    segment,
                    named,
                }
            })
            .collect()
    }

    /// A run naming only `font_family` and `font_family_ea`, for the
    /// trait methods that carry no run.
    fn run_of(font_family: Option<&str>, font_family_ea: Option<&str>) -> RunProperties {
        RunProperties {
            font_family: font_family.map(str::to_owned),
            font_family_ea: font_family_ea.map(str::to_owned),
            ..RunProperties::default()
        }
    }

    /// The face a run's first segment draws in, for the line metrics.
    fn first_face(&self, props: &RunProperties, text: &str) -> Option<Arc<FontFace>> {
        let theme_fallback = self.script_fonts.fallback_for_run(
            text,
            props.lang.as_deref(),
            props.alt_lang.as_deref(),
        );
        let part = text_measure::split_run_by_script(text, props.lang.as_deref())
            .into_iter()
            .next();
        let script = part
            .as_ref()
            .map_or(text_measure::Script::Latin, |p| p.script);
        self.face_for(text, script, props, theme_fallback)
    }
}

impl TextMeasurer for PairedTextMeasurer<'_> {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        let props = RunProperties {
            bold: Some(style.bold),
            italic: Some(style.italic),
            ..Self::run_of(font_family, font_family_ea)
        };
        self.measure_run_width(text, font_size_pt, style, &props, None)
    }

    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> f64 {
        self.faced_parts(text, font_size_pt, style, props)
            .iter()
            .map(|part| part.width(font_size_pt))
            .sum()
    }

    fn measure_run_advances(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> Vec<f64> {
        self.faced_parts(text, font_size_pt, style, props)
            .iter()
            .flat_map(|part| part.advances(font_size_pt))
            .collect()
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> RunGlyphs {
        let mut out = RunGlyphs::default();
        for part in self.faced_parts(text, font_size_pt, style, props) {
            out.advances.extend(part.advances(font_size_pt));
            match &part.segment {
                Some(segment) => out.glyphs.extend(crate::fallback::character_glyphs(
                    std::slice::from_ref(segment),
                    font_size_pt,
                )),
                // A part nothing draws has no glyph.
                None => out
                    .glyphs
                    .extend(std::iter::repeat_n(None, part.text.chars().count())),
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
        _chain: Option<&str>,
    ) -> f64 {
        let theme_fallback = self.script_fonts.fallback_for_run(
            text,
            props.lang.as_deref(),
            props.alt_lang.as_deref(),
        );
        let styled = RunProperties {
            bold: Some(style.bold || props.bold.unwrap_or(false)),
            italic: Some(style.italic || props.italic.unwrap_or(false)),
            ..props.clone()
        };
        let mut total = 0.0;
        for part in text_measure::split_run_by_script(text, props.lang.as_deref()) {
            let Some((face, forms)) =
                self.upright_face_for(&part.text, part.script, &styled, theme_fallback)
            else {
                continue;
            };
            // Character by character, as the drawer stands them: each
            // is its own cell, and no form spans two. A character the
            // face lacks stands in the face that carries it.
            for ch in part.text.chars() {
                let mut buf = [0_u8; 4];
                total += crate::fallback::faced_run_segment(
                    self.resolver,
                    &face,
                    &styled,
                    part.script,
                    ch.encode_utf8(&mut buf),
                    self.script_fonts,
                    theme_fallback,
                    ShapeOptions::upright_with(forms),
                )
                .upright_advance_px(font_size_pt);
            }
        }
        total
    }

    fn measure_upright_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> RunGlyphs {
        let theme_fallback = self.script_fonts.fallback_for_run(
            text,
            props.lang.as_deref(),
            props.alt_lang.as_deref(),
        );
        let styled = RunProperties {
            bold: Some(style.bold || props.bold.unwrap_or(false)),
            italic: Some(style.italic || props.italic.unwrap_or(false)),
            ..props.clone()
        };
        let mut out = RunGlyphs::default();
        for part in text_measure::split_run_by_script(text, props.lang.as_deref()) {
            let face = self.upright_face_for(&part.text, part.script, &styled, theme_fallback);
            for ch in part.text.chars() {
                let Some((face, forms)) = face.as_ref() else {
                    out.advances.push(0.0);
                    out.glyphs.push(None);
                    continue;
                };
                // Each character its own cell, shaped upright in the face
                // that carries it, as the upright advance is measured.
                let mut buf = [0_u8; 4];
                let segment = crate::fallback::faced_run_segment(
                    self.resolver,
                    face,
                    &styled,
                    part.script,
                    ch.encode_utf8(&mut buf),
                    self.script_fonts,
                    theme_fallback,
                    ShapeOptions::upright_with(*forms),
                );
                out.advances.push(segment.upright_advance_px(font_size_pt));
                out.glyphs.push(
                    crate::fallback::character_glyphs(std::slice::from_ref(&segment), font_size_pt)
                        .into_iter()
                        .next()
                        .flatten(),
                );
            }
        }
        out
    }

    fn get_line_height_ratio(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        if self.line_height_source == LineHeightSource::Table {
            return text_measure::get_line_height_ratio(font_family, font_family_ea);
        }
        let props = Self::run_of(font_family, font_family_ea);
        let Some(face) = self.first_face(&props, "") else {
            return DEFAULT_LINE_HEIGHT_RATIO;
        };
        face_line_height_ratio(&face, self.line_height_source).unwrap_or(DEFAULT_LINE_HEIGHT_RATIO)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let props = Self::run_of(font_family, font_family_ea);
        let Some(face) = self.first_face(&props, "") else {
            return DEFAULT_ASCENDER_RATIO;
        };
        face_ascender_ratio(&face, self.line_height_source).unwrap_or(DEFAULT_ASCENDER_RATIO)
    }

    fn face_extents(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> Option<FaceExtents> {
        let props = Self::run_of(font_family, font_family_ea);
        face_extents(self.first_face(&props, "")?.as_ref())
    }

    fn text_face_extents(&self, text: &str, props: &RunProperties) -> Vec<FaceExtents> {
        if text.is_empty() {
            return self
                .first_face(props, "")
                .and_then(|face| face_extents(&face))
                .into_iter()
                .collect();
        }
        let theme_fallback = self.script_fonts.fallback_for_run(
            text,
            props.lang.as_deref(),
            props.alt_lang.as_deref(),
        );
        text_measure::split_run_by_script(text, props.lang.as_deref())
            .iter()
            .filter(|part| !part.text.trim().is_empty())
            .filter_map(|part| self.face_for(&part.text, part.script, props, theme_fallback))
            .filter_map(|face| face_extents(&face))
            .collect()
    }

    fn stacked_cell(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> StackedCell {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .and_then(|face| stacked_cell_of(&face))
            .unwrap_or_else(|| StackedCell::of_extent(DEFAULT_LINE_HEIGHT_RATIO, 0.0))
    }

    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .and_then(|face| kumimoji_row_of(&face))
            .unwrap_or(crate::line_metrics::SINGLE_LINE_PITCH_EM * DEFAULT_ASCENDER_RATIO)
    }

    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .and_then(|face| upright_centre_of(&face))
            .unwrap_or_else(|| {
                let line = crate::line_metrics::SINGLE_LINE_PITCH_EM;
                (DEFAULT_ASCENDER_RATIO - (line - DEFAULT_ASCENDER_RATIO)) / 2.0
            })
    }

    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .and_then(|face| upright_glyph_centre_of(&face))
            .unwrap_or_else(|| self.upright_centre(font_family, font_family_ea))
    }

    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> crate::decoration::DecorationMetrics {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .map_or(crate::decoration::DecorationMetrics::FALLBACK, |face| {
                crate::decoration::DecorationMetrics::of_face(&face)
            })
    }

    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<crate::decoration::DecorationMetrics> {
        // The face choice does not depend on the size; any size shapes.
        let size_pt = props.font_size.map_or(18.0, Pt::raw);
        let style = FontStyle::default();
        let parts = self.faced_parts(text, size_pt, style, props);
        drawn_faces_metrics(parts.iter().filter_map(|part| part.segment.as_ref())).unwrap_or_else(
            || {
                vec![self.decoration_metrics(
                    props.font_family.as_deref(),
                    props.font_family_ea.as_deref(),
                )]
            },
        )
    }

    fn drawn_ascender_shares(&self, text: &str, props: &RunProperties) -> Vec<f64> {
        // Another line height source is a sweep's knob and reads the
        // families' ratio as it always has; an equation is set by its box.
        if self.line_height_source != LineHeightSource::PowerPoint || props.math.is_some() {
            return vec![self.get_ascender_ratio(
                props.font_family.as_deref(),
                props.font_family_ea.as_deref(),
            )];
        }
        self.drawn_decoration_metrics(text, props)
            .iter()
            .map(crate::decoration::DecorationMetrics::ascender_share)
            .collect()
    }
}
