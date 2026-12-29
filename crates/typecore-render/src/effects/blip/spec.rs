//! A blip's colour effects read from the model, colours resolved.

use typecore_color::ResolvedColor;
use typecore_model::resolve::SchemaColor;
use typecore_model::schema::a;

use super::super::spec::{Container, FillOverlay};
use crate::error::RenderError;
use crate::pixels::ColourChange;
use crate::spec::Paints;
use crate::units::{degrees, emu_px, fraction};

/// The colour effects of an `a:blip`, in the order the chain applies them
/// (SlideGlance 1's `BlipEffects`); `a:alphaModFix` is the picture's
/// opacity and is read beside them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlipEffects {
    pub grayscale: bool,
    /// `a:biLevel @thresh`, from 0 to 1.
    pub bi_level: Option<f64>,
    /// `a:blur`: the radius in px.
    pub blur: Option<f64>,
    /// `a:lum`: the brightness and the contrast, each from -1 to 1.
    pub lum: Option<(f64, f64)>,
    pub duotone: Option<(ResolvedColor, ResolvedColor)>,
    pub clr_change: Option<ColourChange>,
    pub clr_replace: Option<ResolvedColor>,
    /// `a:hsl`: the hue turn in degrees, the saturation and the luminance
    /// offsets.
    pub hsl: Option<(f64, f64, f64)>,
    /// `a:tint`: the hue in degrees and the amount, from -1 to 1.
    pub tint: Option<(f64, f64)>,
    pub alpha_bi_level: Option<f64>,
    pub alpha_ceiling: bool,
    pub alpha_floor: bool,
    pub alpha_inverse: bool,
    pub alpha_replace: Option<f64>,
    pub alpha_modulate: Option<Container>,
    pub fill_overlay: Option<FillOverlay>,
}

impl BlipEffects {
    /// True when the blip states no colour effect.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The colour change keyed on the picture's own pixels before it is
    /// drawn: the blip's, when no colour stage runs before it in the chain,
    /// because a stage before it changes the colours the key is matched
    /// against and the pixels the file holds are no longer those.
    pub fn source_keyed_change(&self) -> Option<ColourChange> {
        let earlier = self.grayscale
            || self.bi_level.is_some()
            || self.blur.is_some()
            || self.lum.is_some()
            || self.duotone.is_some();
        if earlier { None } else { self.clr_change }
    }
}

impl Paints<'_> {
    /// The colour effects of `blip` and its `a:alphaModFix` opacity, from 0
    /// to 1, `placeholder` standing for `phClr`. An effect missing a colour it needs is
    /// dropped, as TypeSlides 1's parser dropped it.
    pub fn blip_effects(
        &self,
        blip: &a::Blip,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<(BlipEffects, f64), RenderError> {
        type C = a::BlipChoiceChoice;
        let mut out = BlipEffects::default();
        let mut alpha = 1.0;
        let colour = |c: Option<&a::Color>| -> Result<Option<ResolvedColor>, RenderError> {
            self.colour(c.and_then(SchemaColor::of), placeholder)
        };
        for effect in &blip.choice {
            match effect {
                C::AlphaModFix(f) => alpha = fraction(f.amt, 1.0).clamp(0.0, 1.0),
                C::AlphaBiLevel(b) => out.alpha_bi_level = Some(fraction(b.thresh, 0.0)),
                C::AlphaCeiling(_) => out.alpha_ceiling = true,
                C::AlphaFloor(_) => out.alpha_floor = true,
                C::AlphaInv(_) => out.alpha_inverse = true,
                C::AlphaMod(m) => {
                    if let Some(cont) = m.cont.as_deref() {
                        out.alpha_modulate = Some(self.container(cont, placeholder)?);
                    }
                }
                C::AlphaRepl(r) => out.alpha_replace = Some(fraction(r.a, 0.0)),
                C::BiLevel(b) => out.bi_level = Some(fraction(b.thresh, 0.0)),
                C::Blur(b) => out.blur = Some(emu_px(b.rad)),
                C::ClrChange(c) => {
                    if let (Some(from), Some(to)) =
                        (colour(c.clr_from.as_deref())?, colour(c.clr_to.as_deref())?)
                    {
                        out.clr_change = Some(ColourChange {
                            from,
                            to,
                            use_alpha: c.use_a.unwrap_or(true),
                        });
                    }
                }
                C::ClrRepl(r) => out.clr_replace = self.colour(r.choice.as_ref(), placeholder)?,
                C::Duotone(d) => {
                    if let [first, second, ..] = d.choice.as_slice() {
                        out.duotone = Some((
                            self.palette.resolve_with(first, placeholder)?,
                            self.palette.resolve_with(second, placeholder)?,
                        ));
                    }
                }
                C::FillOverlay(f) => out.fill_overlay = self.fill_overlay(f, placeholder)?,
                C::Grayscl(_) => out.grayscale = true,
                C::Hsl(h) => {
                    out.hsl = Some((degrees(h.hue), fraction(h.sat, 0.0), fraction(h.lum, 0.0)));
                }
                C::Lum(l) => out.lum = Some((fraction(l.bright, 0.0), fraction(l.contrast, 0.0))),
                C::Tint(t) => out.tint = Some((degrees(t.hue), fraction(t.amt, 0.0))),
            }
        }
        Ok((out, alpha))
    }
}
