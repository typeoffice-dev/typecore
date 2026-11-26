//! The measurer that answers for a run standing in for an equation.
//!
//! `slideglance-font` decides where a line breaks and how tall it is, and it sits below
//! `slideglance-math`, so it cannot typeset an equation. It asks its measurer instead,
//! through [`TextMeasurer::atomic_run_box`], and [`MathMeasurer`] is what answers: every
//! ordinary measurement passes straight through to the measurer it wraps, and a run whose
//! [`RunProperties::math`] holds markup answers with the box the equation is typeset into
//! at the run's size.
//!
//! The face the equation is set with comes from [`EquationFace`], which asks for it on the
//! first equation measured and keeps it: a caller that resolves `Cambria Math` through its
//! resolver chain records that lookup in its font report, and a deck holding no equation
//! asks nothing.

use std::cell::{OnceCell, RefCell};

use slideglance_font::decoration::DecorationMetrics;
use slideglance_font::fallback::RunGlyphs;
use slideglance_font::font_resolver::FontResolver;
use slideglance_font::line_metrics::PX_PER_PT;
use slideglance_font::text_measurer::{
    AtomicRunBox, FaceExtents, FontStyle, StackedCell, TextMeasurer,
};
use slideglance_font::text_model::{Paragraph, RunProperties};
use slideglance_math::MathError;
use slideglance_math::typeset::{MathFace, MathFontSource, TypesetOptions, typeset_omml_with};
use slideglance_units::Pt;
use slideglance_units::lru::BytesLru;

use crate::paragraph_room::run_draws_something;

/// The family PowerPoint sets every equation in, whatever its runs name.
pub const EQUATION_FAMILY: &str = "Cambria Math";

/// The face equations are set in: what `resolver` answers for [`EQUATION_FAMILY`] (a deck's
/// embedded faces, its folder's, then the app font set, where the font mapping sends it to
/// STIX Two Math) when that face carries a `MATH` table, and otherwise the STIX Two Math
/// `slideglance-math` carries, which is also what a measurement with no faces sets them in.
/// The family is PowerPoint's choice, not the deck's, so it is asked as one the chain added
/// and a face installed on the machine never answers it.
#[must_use]
pub fn equation_source(resolver: Option<&dyn FontResolver>) -> MathFontSource {
    if let Some(resolver) = resolver
        && let Some(face) = resolver.resolve_added(EQUATION_FAMILY)
        && let Some(source) = MathFontSource::probe(face.shared_data(), face.face_index())
    {
        return source;
    }
    MathFontSource::bundled()
}

/// The bytes of equation boxes one [`MathMeasurer`] keeps, letting go of the least
/// recently read first. A box costs its markup and a few numbers, and a slide holds a
/// handful of equations, each asked at the few sizes a shrink tries.
pub const EQUATION_BOX_CACHE_BYTES: usize = 1 << 20;

/// The face every equation of one deck is set with, found on first use.
pub struct EquationFace<'a> {
    find: Box<dyn Fn() -> MathFontSource + 'a>,
    source: OnceCell<MathFontSource>,
}

impl<'a> EquationFace<'a> {
    /// A face `find` answers the first time an equation is measured, and never again.
    pub fn new(find: impl Fn() -> MathFontSource + 'a) -> Self {
        Self {
            find: Box::new(find),
            source: OnceCell::new(),
        }
    }

    /// A face already in hand.
    #[must_use]
    pub fn of(source: MathFontSource) -> Self {
        Self {
            find: Box::new(MathFontSource::bundled),
            source: OnceCell::from(source),
        }
    }

    /// The face's bytes, found now when nothing asked before.
    pub fn source(&self) -> &MathFontSource {
        self.source.get_or_init(|| (self.find)())
    }
}

/// A measurer that answers a run standing in for an equation with the equation's typeset
/// box, and every other question with the measurer it wraps.
pub struct MathMeasurer<'a, M: TextMeasurer + ?Sized + 'a = dyn TextMeasurer + 'a> {
    inner: Box<M>,
    face: &'a EquationFace<'a>,
    /// The face parsed from [`Self::face`]'s bytes, once; `None` when they do not parse.
    parsed: OnceCell<Option<MathFace<'a>>>,
    boxes: RefCell<BytesLru<String, Option<AtomicRunBox>>>,
}

impl<'a, M: TextMeasurer + ?Sized + 'a> MathMeasurer<'a, M> {
    /// `inner`, with the equations set in `face`.
    #[must_use]
    pub fn new(inner: Box<M>, face: &'a EquationFace<'a>) -> Self {
        Self {
            inner,
            face,
            parsed: OnceCell::new(),
            boxes: RefCell::new(BytesLru::new(EQUATION_BOX_CACHE_BYTES)),
        }
    }

    /// How many equation boxes the measurer holds.
    #[must_use]
    pub fn remembered_boxes(&self) -> usize {
        self.boxes.borrow().len()
    }

    fn parsed_face(&self) -> Option<&MathFace<'a>> {
        self.parsed
            .get_or_init(|| self.face.source().face().ok())
            .as_ref()
    }

    /// The box of `markup` at `font_size_pt`, broken at `wrap_pt` where one is given.
    fn typeset_box(
        &self,
        markup: &str,
        font_size_pt: f64,
        wrap_pt: Option<f64>,
    ) -> Option<AtomicRunBox> {
        let key = format!(
            "{}\u{1}{:?}\u{1}{markup}",
            font_size_pt.to_bits(),
            wrap_pt.map(f64::to_bits)
        );
        if let Some(known) = self.boxes.borrow_mut().get(&key) {
            return *known;
        }
        let answer = equation_box(markup, font_size_pt, wrap_pt, self.parsed_face()?);
        let bytes = key.capacity() + size_of::<(String, Option<AtomicRunBox>)>() + 64;
        self.boxes.borrow_mut().insert(key, answer, bytes);
        answer
    }
}

/// The OMML a run stands in for, when it holds any: blank markup has nothing to typeset.
#[must_use]
pub fn math_markup(props: &RunProperties) -> Option<&str> {
    props
        .math
        .as_deref()
        .filter(|markup| !markup.trim().is_empty())
}

/// `paragraphs` with each displayed equation given the width of the column its line is
/// set in, `width_px`: an equation that stands alone in its paragraph (no run beside it
/// draws text) is typeset broken at its operators to that width, as PowerPoint 16.113 for
/// Mac sets it (SlideGlance 1's `SlideGlance/slideglance:testing/corpus/probes/math_wrap.py`). Drawing and layout
/// measurement both set the width here, so a box is sized by the lines it draws.
pub fn limit_displayed_equations(paragraphs: &mut [Paragraph], width_px: f64) {
    if !(width_px.is_finite() && width_px > 0.0) {
        return;
    }
    let width_pt = width_px / PX_PER_PT;
    for para in paragraphs {
        let shares_with_text = para
            .runs
            .iter()
            .any(|run| run_draws_something(run) && math_markup(&run.properties).is_none());
        if shares_with_text {
            continue;
        }
        for run in &mut para.runs {
            if math_markup(&run.properties).is_some() {
                run.properties.math_wrap_width = Some(Pt::new(width_pt));
            }
        }
    }
}

/// Whether any run of `paragraphs` stands in for an equation.
#[must_use]
pub fn holds_equations(paragraphs: &[Paragraph]) -> bool {
    paragraphs
        .iter()
        .any(|p| p.runs.iter().any(|r| math_markup(&r.properties).is_some()))
}

/// The box `markup` is typeset into with `face`, in pixels.
///
/// Markup whose structure is broken (an element missing an argument the schema requires,
/// or standing outside the parent it belongs to) draws nothing in PowerPoint 16.113 for
/// Mac, not even the fallback, and takes no room on its line; markup that cannot be
/// converted at all answers `None`.
fn equation_box(
    markup: &str,
    font_size_pt: f64,
    wrap_pt: Option<f64>,
    face: &MathFace<'_>,
) -> Option<AtomicRunBox> {
    let options = TypesetOptions {
        font_size_pt,
        max_width_pt: wrap_pt,
    };
    match typeset_omml_with(markup, options, face) {
        Ok(set) => Some(AtomicRunBox {
            advance: set.width * PX_PER_PT,
            ascent: set.ascent * PX_PER_PT,
            descent: set.descent * PX_PER_PT,
        }),
        Err(MathError::MathMl(_)) => Some(AtomicRunBox {
            advance: 0.0,
            ascent: 0.0,
            descent: 0.0,
        }),
        Err(_) => None,
    }
}

impl<'a, M: TextMeasurer + ?Sized + 'a> TextMeasurer for MathMeasurer<'a, M> {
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

    fn measure_text_width_with_chain(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        font_family_chain: Option<&str>,
    ) -> f64 {
        self.inner.measure_text_width_with_chain(
            text,
            font_size_pt,
            style,
            font_family,
            font_family_ea,
            font_family_chain,
        )
    }

    // Forwarded whole rather than left to the trait's default, which would hand the inner
    // measurer the run's two family names and lose its complex-script and symbol families.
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

    fn stacked_cell(&self, text: &str, props: &RunProperties) -> StackedCell {
        self.inner.stacked_cell(text, props)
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
    ) -> DecorationMetrics {
        self.inner.decoration_metrics(font_family, font_family_ea)
    }

    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<DecorationMetrics> {
        self.inner.drawn_decoration_metrics(text, props)
    }

    fn drawn_ascender_shares(&self, text: &str, props: &RunProperties) -> Vec<f64> {
        self.inner.drawn_ascender_shares(text, props)
    }

    fn atomic_run_box(&self, props: &RunProperties, font_size_pt: f64) -> Option<AtomicRunBox> {
        match math_markup(props) {
            Some(markup) => {
                self.typeset_box(markup, font_size_pt, props.math_wrap_width.map(Pt::raw))
            }
            None => self.inner.atomic_run_box(props, font_size_pt),
        }
    }

    fn measures_by_ratio(&self) -> bool {
        self.inner.measures_by_ratio()
    }
}

#[cfg(test)]
mod tests;
