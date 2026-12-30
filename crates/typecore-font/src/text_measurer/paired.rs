//! The measurer that pairs a primary face with a drawn one.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use super::*;
use crate::candidates::RunFaceChoice;
use crate::drawn_fonts::DrawingFonts;
use crate::fallback::{FallbackFaces, FallbackTextKey};
use crate::symbol_faces::{is_symbol_face, symbol_equivalents};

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
    /// The steps the glyphs' advances are laid on; the shapes' unless
    /// [`Self::with_advance_grid`] said otherwise.
    advance_grid: AdvanceGrid,
    /// The chain's answer for each set of slots this measurer was asked,
    /// kept for its life ([`ChoiceKey`]).
    choices: Mutex<HashMap<ChoiceKey, Chosen>>,
    /// The faces each kind of segment falls back to, kept for the
    /// measurer's life ([`FallbackKey`]), with what finding them recorded in the drawing
    /// under way, which a list read again records again.
    fallbacks: Mutex<HashMap<FallbackKey, FoundList>>,
}

/// A fallback list, with what finding it recorded in the drawing under way.
type FoundList = (FallbackFaces, Option<Arc<DrawingFonts>>);

/// What [`FallbackFaces::for_run`] reads: the run's families, style and
/// languages, the segment's script and what it reads of the segment's
/// text ([`FallbackTextKey`]), and the theme entry.
#[derive(Clone, PartialEq, Eq, Hash)]
struct FallbackKey {
    families: [Option<String>; 4],
    bold: bool,
    italic: bool,
    lang: Option<String>,
    alt_lang: Option<String>,
    script: text_measure::Script,
    text: FallbackTextKey,
    theme_fallback: Option<String>,
}

/// What the chain's answer for a segment reads besides its text: the
/// families its script's slots name, the run's Latin and East Asian
/// families, the theme entry and the style. The resolver, the chain and
/// the theme's script faces are the measurer's own and stay as they are
/// for its life, so a measurer made for a slide asks the chain once per
/// style the slide's text uses rather than once per word; the faces a
/// segment's characters fall back to are still found per segment.
#[derive(Clone, PartialEq, Eq, Hash)]
struct ChoiceKey {
    slots: Vec<Option<String>>,
    font_family: Option<String>,
    font_family_ea: Option<String>,
    theme_fallback: Option<String>,
    bold: bool,
    italic: bool,
}

/// One answer of the chain: the family its candidates name first and
/// what it chose before reading the text, with what choosing recorded in the drawing under
/// way ([`DrawingFonts`]), which an answer read again records again: a measurement that reads
/// it records what it would have recorded asking the chain itself.
#[derive(Clone)]
struct Chosen {
    first: Option<String>,
    choice: RunFaceChoice,
    fonts: Option<Arc<DrawingFonts>>,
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
    /// face's advance for a character it maps, placed on `grid` as a
    /// drawn advance is, else the drawn one.
    fn advances(&self, font_size_pt: f64, grid: AdvanceGrid) -> Vec<f64> {
        let drawn = match &self.segment {
            Some(segment) => crate::fallback::character_advances(
                std::slice::from_ref(segment),
                font_size_pt,
                grid,
            ),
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
                named
                    .advance(c)
                    .map_or(px, |a| grid.snap_px(f64::from(a) * scale))
            })
            .collect()
    }

    fn width(&self, font_size_pt: f64, grid: AdvanceGrid) -> f64 {
        match (&self.segment, self.named) {
            (Some(segment), None) => segment.advance_on(grid, font_size_pt),
            _ => self.advances(font_size_pt, grid).iter().sum(),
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
            advance_grid: AdvanceGrid::default(),
            choices: Mutex::new(HashMap::new()),
            fallbacks: Mutex::new(HashMap::new()),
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

    /// The same measurer laying the glyphs of a line out at advances on
    /// `grid`, in every width, advance and glyph it answers.
    #[must_use]
    pub fn with_advance_grid(mut self, grid: AdvanceGrid) -> Self {
        self.advance_grid = grid;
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
        let chosen = self.chosen(segment, script, props, theme_fallback);
        let name = chosen.first.as_deref()?;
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
        // Another order builds other candidates.
        self.choices
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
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
        self.chosen(segment, script, props, theme_fallback)
            .choice
            .face_for(self.resolver, segment)
            .0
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
        let chosen = self.chosen(segment, script, props, theme_fallback);
        let face = chosen.choice.face_for(self.resolver, segment).0?;
        let forms = VerticalForms::for_family(
            chosen.first.as_deref(),
            &face,
            props.italic.unwrap_or(false),
        );
        Some((face, forms))
    }

    /// The chain's answer for `segment` before it reads the text, asked
    /// once per [`ChoiceKey`]: the candidate list
    /// ([`crate::candidates::build_font_family_candidates_with`]) and the
    /// walk through it ([`crate::candidates::choose_run_face`]) that
    /// [`crate::candidates::resolve_run_face`] makes.
    fn chosen(
        &self,
        segment: &str,
        script: text_measure::Script,
        props: &RunProperties,
        theme_fallback: Option<&str>,
    ) -> Chosen {
        let slots = crate::candidates::script_font_slots(script, segment, props, theme_fallback);
        let key = ChoiceKey {
            slots: slots.iter().map(|s| s.map(str::to_owned)).collect(),
            font_family: props.font_family.clone(),
            font_family_ea: props.font_family_ea.clone(),
            theme_fallback: theme_fallback.map(str::to_owned),
            bold: props.bold.unwrap_or(false),
            italic: props.italic.unwrap_or(false),
        };
        // An answer kept by a holder that panicked was a finished answer.
        let choices = || self.choices.lock().unwrap_or_else(PoisonError::into_inner);
        let known = choices().get(&key).cloned();
        if let Some(known) = known {
            if let Some(fonts) = &known.fonts {
                fonts.record_again();
            }
            return known;
        }
        let ((first, choice), fonts) = DrawingFonts::recording(|| {
            let candidates = crate::candidates::build_font_family_candidates_with(
                &slots,
                self.chain,
                self.script_fonts,
            );
            (
                candidates.first().map(|c| c.name.clone()),
                crate::candidates::choose_run_face(
                    self.resolver,
                    props,
                    props.font_family.as_deref(),
                    props.font_family_ea.as_deref(),
                    theme_fallback,
                    &candidates,
                ),
            )
        });
        let chosen = Chosen {
            first,
            choice,
            fonts: (!fonts.is_empty()).then(|| Arc::new(fonts)),
        };
        choices().insert(key, chosen.clone());
        chosen
    }

    /// `text` of `script` drawn in `face` as the drawer draws it
    /// ([`crate::fallback::faced_run_segment`]), the faces a character
    /// `face` lacks falls back to asked once per [`FallbackKey`].
    #[allow(clippy::too_many_arguments)] // The drawer's own arguments.
    fn segment(
        &self,
        face: &Arc<FontFace>,
        props: &RunProperties,
        script: text_measure::Script,
        text: &str,
        theme_fallback: Option<&str>,
        options: ShapeOptions,
    ) -> crate::fallback::FacedSegment {
        let segment = crate::fallback::faced_segment(face, text, options, self.resolver, || {
            let key = FallbackKey {
                families: [
                    props.font_family.clone(),
                    props.font_family_ea.clone(),
                    props.font_family_cs.clone(),
                    props.font_family_sym.clone(),
                ],
                bold: props.bold.unwrap_or(false),
                italic: props.italic.unwrap_or(false),
                lang: props.lang.clone(),
                alt_lang: props.alt_lang.clone(),
                script,
                text: FallbackFaces::text_key(props, text),
                theme_fallback: theme_fallback.map(str::to_owned),
            };
            // Faces kept by a holder that panicked were a finished list.
            let fallbacks = || {
                self.fallbacks
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
            };
            let known = fallbacks().get(&key).cloned();
            if let Some((known, fonts)) = known {
                if let Some(fonts) = fonts {
                    fonts.record_again();
                }
                return known;
            }
            let (found, fonts) = DrawingFonts::recording(|| {
                FallbackFaces::for_run(
                    self.resolver,
                    props,
                    script,
                    text,
                    self.script_fonts,
                    theme_fallback,
                )
            });
            let fonts = (!fonts.is_empty()).then(|| Arc::new(fonts));
            fallbacks().insert(key, (found.clone(), fonts));
            found
        });
        // A character no face of the chain carries waits for the chain-end face of its script
        // not arrived, as the drawer's segments do.
        crate::fallback::wait_for_uncovered(self.resolver, &segment);
        segment
    }

    /// `text` and `props` as drawn where a symbol face the run names draws none of its characters
    /// itself (no face answers for it, and the chain falls back to another face that would draw
    /// the letters): each character of that face becomes the first of the Unicode characters it
    /// stands for that the run's other faces hold ([`symbol_equivalents`]), or keeps its letter
    /// when they hold none, and the face leaves the run's slot. The Latin slot names the face of a run's letters, the symbol slot the face
    /// of its private use characters (U+F020 to U+F0FF). Every other run comes back as it is; a
    /// character maps to one character, so a run keeps its character count.
    fn symbol_stand_ins<'t>(
        &self,
        text: &'t str,
        props: &'t RunProperties,
    ) -> (Cow<'t, str>, Cow<'t, RunProperties>) {
        let unanswered = |family: Option<&'t str>, script| -> Option<&'t str> {
            family.filter(|f| is_symbol_face(f)).filter(|family| {
                self.face_for(text, script, props, None)
                    .and_then(|face| face.family_name())
                    .is_none_or(|drawn| !drawn.eq_ignore_ascii_case(family))
            })
        };
        let latin = unanswered(props.font_family.as_deref(), text_measure::Script::Latin);
        let sym = unanswered(
            props.font_family_sym.as_deref(),
            text_measure::Script::Symbol,
        );
        if latin.is_none() && sym.is_none() {
            return (Cow::Borrowed(text), Cow::Borrowed(props));
        }
        let stand_in = RunProperties {
            font_family: if latin.is_some() {
                None
            } else {
                props.font_family.clone()
            },
            font_family_sym: if sym.is_some() {
                None
            } else {
                props.font_family_sym.clone()
            },
            ..props.clone()
        };
        // A character is held when the run's faces draw it, a face their chain falls back to
        // included; the run without its symbol face names none, so this asks nothing again.
        let held = |c: char| {
            let size_pt = stand_in.font_size.map_or(18.0, Pt::raw);
            let drawn = self.measure_run_glyphs(
                &c.to_string(),
                size_pt,
                FontStyle::default(),
                &stand_in,
                None,
            );
            !drawn.glyphs.is_empty() && drawn.glyphs.iter().all(Option::is_some)
        };
        let mapped = text
            .chars()
            .map(|c| {
                let private = (0xF020..=0xF0FF).contains(&u32::from(c));
                let family = if private { sym.or(latin) } else { latin };
                let Some(equivalents) = family.and_then(|f| symbol_equivalents(f, c)) else {
                    return c;
                };
                // A character none of whose equivalents is held keeps its letter: a missing
                // glyph's box stands for nothing.
                equivalents.iter().copied().find(|e| held(*e)).unwrap_or(c)
            })
            .collect();
        (Cow::Owned(mapped), Cow::Owned(stand_in))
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
        let (text, props) = self.symbol_stand_ins(text, props);
        let (text, props) = (text.as_ref(), props.as_ref());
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
                        self.segment(
                            &face,
                            &styled,
                            part.script,
                            &part.text,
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
            .map(|part| part.width(font_size_pt, self.advance_grid))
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
            .flat_map(|part| part.advances(font_size_pt, self.advance_grid))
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
            out.advances
                .extend(part.advances(font_size_pt, self.advance_grid));
            match &part.segment {
                Some(segment) => out.glyphs.extend(crate::fallback::character_glyphs(
                    std::slice::from_ref(segment),
                    font_size_pt,
                    self.advance_grid,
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
        let (text, props) = self.symbol_stand_ins(text, props);
        let (text, props) = (text.as_ref(), props.as_ref());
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
                total += self
                    .segment(
                        &face,
                        &styled,
                        part.script,
                        ch.encode_utf8(&mut buf),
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
        let (text, props) = self.symbol_stand_ins(text, props);
        let (text, props) = (text.as_ref(), props.as_ref());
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
                let segment = self.segment(
                    face,
                    &styled,
                    part.script,
                    ch.encode_utf8(&mut buf),
                    theme_fallback,
                    ShapeOptions::upright_with(*forms),
                );
                out.advances.push(segment.upright_advance_px(font_size_pt));
                out.glyphs.push(
                    crate::fallback::character_glyphs(
                        std::slice::from_ref(&segment),
                        font_size_pt,
                        self.advance_grid,
                    )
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
        let (text, props) = self.symbol_stand_ins(text, props);
        let (text, props) = (text.as_ref(), props.as_ref());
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

    fn stacked_cell(&self, text: &str, props: &RunProperties) -> StackedCell {
        // The face the drawer draws the character in, glyph fallback included: a run's
        // chosen face may lack it, and the character then stands in the face carrying it.
        let size_pt = props.font_size.map_or(18.0, Pt::raw);
        let drawn = self
            .faced_parts(text, size_pt, FontStyle::default(), props)
            .iter()
            .filter_map(|part| part.segment.as_ref())
            .find_map(|segment| {
                segment
                    .pieces_in_text_order()
                    .next()
                    .map(|piece| Arc::clone(piece.face))
            });
        drawn
            .or_else(|| self.first_face(props, text))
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
