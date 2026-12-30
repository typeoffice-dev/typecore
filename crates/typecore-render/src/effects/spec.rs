//! An element's effects read from the model, colours resolved: an
//! `a:effectLst` as its eight optional effects, an `a:effectDag` as its
//! graph.

use typecore_color::ResolvedColor;
use typecore_model::resolve::{Fill, SchemaColor};
use typecore_model::schema::a;
use typecore_ooxml::Value;
use typecore_ooxml::value::{Angle, Percent};

use crate::error::RenderError;
use crate::spec::fill::states_both_colours;
use crate::spec::{FillSpec, Paints};
use crate::units::{degrees, emu_px, fraction};

/// How an effect combines with what is under it (`ST_BlendMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    #[default]
    Over,
    Multiply,
    Screen,
    Darken,
    Lighten,
}

impl Blend {
    fn of(mode: Option<&a::BlendMode>) -> Self {
        match mode {
            Some(a::BlendMode::Mult) => Self::Multiply,
            Some(a::BlendMode::Screen) => Self::Screen,
            Some(a::BlendMode::Darken) => Self::Darken,
            Some(a::BlendMode::Lighten) => Self::Lighten,
            Some(a::BlendMode::Over | a::BlendMode::Unknown(_)) | None => Self::Over,
        }
    }
}

/// `a:outerShdw`, its lengths in px and its angles in degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct OuterShadow {
    pub blur: f64,
    pub distance: f64,
    pub direction: f64,
    pub color: ResolvedColor,
    pub scale: (f64, f64),
    pub skew: (f64, f64),
    /// `@algn`, the point of the box that stays put.
    pub alignment: String,
    pub rotate_with_shape: bool,
}

/// `a:innerShdw`.
#[derive(Clone, Debug, PartialEq)]
pub struct InnerShadow {
    pub blur: f64,
    pub distance: f64,
    pub direction: f64,
    pub color: ResolvedColor,
}

/// `a:prstShdw`: one of the twenty presets.
#[derive(Clone, Debug, PartialEq)]
pub struct PresetShadow {
    /// The preset's number, 1 to 20.
    pub preset: u8,
    pub distance: f64,
    pub direction: f64,
    pub color: ResolvedColor,
}

/// `a:reflection`.
#[derive(Clone, Debug, PartialEq)]
pub struct Reflection {
    pub blur: f64,
    pub start_alpha: f64,
    pub start_position: f64,
    pub end_alpha: f64,
    pub end_position: f64,
    pub distance: f64,
    pub direction: f64,
    pub fade_direction: f64,
    pub scale: (f64, f64),
    pub skew: (f64, f64),
    pub alignment: String,
    pub rotate_with_shape: bool,
}

/// `a:fillOverlay`.
#[derive(Clone, Debug, PartialEq)]
pub struct FillOverlay {
    pub blend: Blend,
    pub fill: FillSpec,
}

/// `a:xfrm` in an effect graph: a scale, a skew, then a move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransformEffect {
    pub scale: (f64, f64),
    pub skew: (f64, f64),
    pub translate: (f64, f64),
}

/// An `a:effectLst`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectList {
    /// `a:blur`: the radius in px and whether it grows past the box.
    pub blur: Option<(f64, bool)>,
    pub fill_overlay: Option<FillOverlay>,
    /// `a:glow`: the radius in px and the colour.
    pub glow: Option<(f64, ResolvedColor)>,
    pub inner_shadow: Option<InnerShadow>,
    pub outer_shadow: Option<OuterShadow>,
    pub preset_shadow: Option<PresetShadow>,
    pub reflection: Option<Reflection>,
    /// `a:softEdge`: the radius in px.
    pub soft_edge: Option<f64>,
}

impl EffectList {
    /// True when the list holds no effect.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether every effect of the list lies under the element, which it leaves as it is: a glow, an
    /// outer or a preset shadow, a reflection.
    pub fn lies_under(&self) -> bool {
        self.blur.is_none()
            && self.fill_overlay.is_none()
            && self.inner_shadow.is_none()
            && self.soft_edge.is_none()
    }
}

/// A container of an effect graph (`a:cont`, and `a:effectDag` itself).
#[derive(Clone, Debug, PartialEq)]
pub struct Container {
    /// `tree`: each effect takes the one before; `sib`: each takes the
    /// container's input and their results are laid over each other.
    pub tree: bool,
    pub name: Option<String>,
    pub effects: Vec<DagEffect>,
}

/// One effect of a graph.
#[derive(Clone, Debug, PartialEq)]
pub enum DagEffect {
    Container(Container),
    Reference(String),
    Blend(Blend, Container),
    RelativeOffset(f64, f64),
    AlphaOutset(f64),
    OuterShadow(OuterShadow),
    PresetShadow(PresetShadow),
    Glow(f64, ResolvedColor),
    InnerShadow(InnerShadow),
    SoftEdge(f64),
    Blur(f64),
    AlphaModulate(Container),
    AlphaModulateFixed(f64),
    AlphaCeiling,
    AlphaFloor,
    AlphaInverse,
    AlphaBiLevel(f64),
    AlphaReplace(f64),
    Transform(TransformEffect),
    /// `a:fill`: the element's own shape painted in the fill, whatever the
    /// effect is handed; `None` for a fill that paints nothing (`a:noFill`,
    /// `a:grpFill`), which yields nothing.
    Fill(Option<FillSpec>),
    /// An effect the graph passes its input through (a colour effect, a fill
    /// overlay, a reflection): what PowerPoint drew for these in a graph was
    /// not measured.
    PassThrough,
}

/// An element's effects.
#[derive(Clone, Debug, PartialEq)]
pub enum EffectsSpec {
    List(Box<EffectList>),
    Dag(Container),
}

fn angle(v: Option<Angle>) -> f64 {
    degrees(v)
}

/// The `ST_RectAlignment` token of `algn`, the schema's default where it is not stated.
pub fn alignment(algn: Option<&a::RectAlignment>) -> String {
    algn.map_or_else(|| "b".to_owned(), Value::format)
}

fn percent(v: Option<Percent>, default: f64) -> f64 {
    fraction(v, default)
}

impl Paints<'_> {
    pub fn colour<'c>(
        &self,
        color: Option<impl Into<SchemaColor<'c>>>,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<Option<ResolvedColor>, RenderError> {
        match color {
            Some(c) => Ok(Some(self.palette.resolve_with(c, placeholder)?)),
            None => Ok(None),
        }
    }

    fn outer_shadow(
        &self,
        s: &a::OuterShadowEffect,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<Option<OuterShadow>, RenderError> {
        let Some(color) = self.colour(s.choice.as_ref(), placeholder)? else {
            return Ok(None);
        };
        Ok(Some(OuterShadow {
            blur: emu_px(s.blur_rad),
            distance: emu_px(s.dist),
            direction: angle(s.dir),
            color,
            scale: (percent(s.sx, 1.0), percent(s.sy, 1.0)),
            skew: (angle(s.kx), angle(s.ky)),
            alignment: alignment(s.algn.as_ref()),
            rotate_with_shape: s.rot_with_shape.unwrap_or(true),
        }))
    }

    fn inner_shadow(
        &self,
        s: &a::InnerShadowEffect,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<Option<InnerShadow>, RenderError> {
        let Some(color) = self.colour(s.choice.as_ref(), placeholder)? else {
            return Ok(None);
        };
        Ok(Some(InnerShadow {
            blur: emu_px(s.blur_rad),
            distance: emu_px(s.dist),
            direction: angle(s.dir),
            color,
        }))
    }

    fn preset_shadow(
        &self,
        s: &a::PresetShadowEffect,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<Option<PresetShadow>, RenderError> {
        let Some(color) = self.colour(s.choice.as_ref(), placeholder)? else {
            return Ok(None);
        };
        // `shdw1` to `shdw20`; a token outside them draws the offset alone.
        let preset = s
            .prst
            .as_ref()
            .map(Value::format)
            .and_then(|t| t.strip_prefix("shdw").and_then(|n| n.parse::<u8>().ok()))
            .unwrap_or(0);
        Ok(Some(PresetShadow {
            preset,
            distance: emu_px(s.dist),
            direction: angle(s.dir),
            color,
        }))
    }

    fn glow(
        &self,
        g: &a::GlowEffect,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<Option<(f64, ResolvedColor)>, RenderError> {
        Ok(self
            .colour(g.choice.as_ref(), placeholder)?
            .map(|c| (emu_px(g.rad), c)))
    }

    pub fn fill_overlay(
        &self,
        f: &a::FillOverlayEffect,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<Option<FillOverlay>, RenderError> {
        type C = a::FillOverlayEffectChoiceChoice;
        let fill = match &f.choice {
            // PowerPoint 16.113.4 for Mac draws none of these: a red box under a
            // group fill overlay in a green group or under no fill stayed red, and
            // a red or white box under a pattern stating no colour or one alone
            // kept its colour (`testing/powerpoint-probes/fills-and-shadows`, `overlay-*`).
            Some(C::NoFill(_)) | Some(C::GrpFill(_)) | None => return Ok(None),
            Some(C::PattFill(p)) if !states_both_colours(p) => return Ok(None),
            Some(C::SolidFill(s)) => Fill::Solid(s),
            Some(C::GradFill(g)) => Fill::Gradient(g),
            Some(C::BlipFill(b)) => Fill::Picture(b),
            Some(C::PattFill(p)) => Fill::Pattern(p),
        };
        let mut fill = self.fill(fill, placeholder)?;
        if let FillSpec::Gradient(gradient) = &mut fill {
            gradient.overlays = true;
        }
        Ok(Some(FillOverlay {
            blend: Blend::of(f.blend.as_ref()),
            fill,
        }))
    }

    /// The fill an effect container's `a:fill` paints; `None` for `a:noFill`,
    /// `a:grpFill` and a fill stating none, which PowerPoint 16.114 for Mac drew
    /// as nothing (`testing/powerpoint-probes/unprobed-rows`, `effects` slides 10
    /// and 12).
    fn fill_effect(
        &self,
        f: &a::FillEffect,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<Option<FillSpec>, RenderError> {
        type C = a::FillEffectChoiceChoice;
        let fill = match &f.choice {
            Some(C::NoFill(_)) | Some(C::GrpFill(_)) | None => return Ok(None),
            Some(C::SolidFill(s)) => Fill::Solid(s),
            Some(C::GradFill(g)) => Fill::Gradient(g),
            Some(C::BlipFill(b)) => Fill::Picture(b),
            Some(C::PattFill(p)) => Fill::Pattern(p),
        };
        Ok(Some(self.fill(fill, placeholder)?))
    }

    /// The effects an `a:effectLst` states, `placeholder` standing for a
    /// theme format's `phClr`. An effect stating no colour is dropped, as
    /// SlideGlance 1's parser dropped it.
    pub fn effect_list(
        &self,
        list: &a::EffectList,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<EffectList, RenderError> {
        Ok(EffectList {
            blur: list
                .blur
                .as_deref()
                .map(|b| (emu_px(b.rad), b.grow.unwrap_or(true))),
            fill_overlay: match list.fill_overlay.as_deref() {
                Some(f) => self.fill_overlay(f, placeholder)?,
                None => None,
            },
            glow: match list.glow.as_deref() {
                Some(g) => self.glow(g, placeholder)?,
                None => None,
            },
            inner_shadow: match list.inner_shdw.as_deref() {
                Some(s) => self.inner_shadow(s, placeholder)?,
                None => None,
            },
            outer_shadow: match list.outer_shdw.as_deref() {
                Some(s) => self.outer_shadow(s, placeholder)?,
                None => None,
            },
            preset_shadow: match list.prst_shdw.as_deref() {
                Some(s) => self.preset_shadow(s, placeholder)?,
                None => None,
            },
            reflection: list.reflection.as_deref().map(reflection),
            soft_edge: list.soft_edge.as_deref().map(|s| emu_px(s.rad)),
        })
    }

    /// The graph an `a:effectDag` (or an `a:cont`) states.
    pub fn container(
        &self,
        c: &a::EffectContainer,
        placeholder: Option<SchemaColor<'_>>,
    ) -> Result<Container, RenderError> {
        type E = a::EffectContainerChoiceChoice;
        let mut effects = Vec::with_capacity(c.choice.len());
        for effect in &c.choice {
            let read = match effect {
                E::Cont(inner) => Some(DagEffect::Container(self.container(inner, placeholder)?)),
                E::Effect(r) => r.ref_.clone().map(DagEffect::Reference),
                E::AlphaBiLevel(b) => Some(DagEffect::AlphaBiLevel(percent(b.thresh, 0.0))),
                E::AlphaCeiling(_) => Some(DagEffect::AlphaCeiling),
                E::AlphaFloor(_) => Some(DagEffect::AlphaFloor),
                E::AlphaInv(_) => Some(DagEffect::AlphaInverse),
                E::AlphaMod(m) => match m.cont.as_deref() {
                    Some(inner) => Some(DagEffect::AlphaModulate(
                        self.container(inner, placeholder)?,
                    )),
                    None => None,
                },
                E::AlphaModFix(f) => Some(DagEffect::AlphaModulateFixed(percent(f.amt, 1.0))),
                E::AlphaOutset(o) => Some(DagEffect::AlphaOutset(emu_px(o.rad))),
                E::AlphaRepl(r) => Some(DagEffect::AlphaReplace(percent(r.a, 0.0))),
                E::Blend(b) => match b.cont.as_deref() {
                    Some(inner) => Some(DagEffect::Blend(
                        Blend::of(b.blend.as_ref()),
                        self.container(inner, placeholder)?,
                    )),
                    None => None,
                },
                E::Blur(b) => Some(DagEffect::Blur(emu_px(b.rad))),
                E::Glow(g) => self
                    .glow(g, placeholder)?
                    .map(|(r, c)| DagEffect::Glow(r, c)),
                E::InnerShdw(s) => self
                    .inner_shadow(s, placeholder)?
                    .map(DagEffect::InnerShadow),
                E::OuterShdw(s) => self
                    .outer_shadow(s, placeholder)?
                    .map(DagEffect::OuterShadow),
                E::PrstShdw(s) => self
                    .preset_shadow(s, placeholder)?
                    .map(DagEffect::PresetShadow),
                E::RelOff(o) => Some(DagEffect::RelativeOffset(
                    percent(o.tx, 0.0),
                    percent(o.ty, 0.0),
                )),
                E::SoftEdge(s) => Some(DagEffect::SoftEdge(emu_px(s.rad))),
                E::Fill(f) => Some(DagEffect::Fill(self.fill_effect(f, placeholder)?)),
                E::Xfrm(t) => Some(DagEffect::Transform(TransformEffect {
                    scale: (percent(t.sx, 1.0), percent(t.sy, 1.0)),
                    skew: (angle(t.kx), angle(t.ky)),
                    translate: (emu_px(t.tx), emu_px(t.ty)),
                })),
                E::BiLevel(_)
                | E::ClrChange(_)
                | E::ClrRepl(_)
                | E::Duotone(_)
                | E::FillOverlay(_)
                | E::Grayscl(_)
                | E::Hsl(_)
                | E::Lum(_)
                | E::Reflection(_)
                | E::Tint(_) => Some(DagEffect::PassThrough),
            };
            effects.extend(read);
        }
        Ok(Container {
            tree: match c.type_ {
                Some(a::EffectContainerType::Tree) => true,
                Some(a::EffectContainerType::Sib | a::EffectContainerType::Unknown(_)) | None => {
                    false
                }
            },
            name: c.name.clone(),
            effects,
        })
    }
}

/// `r` as the renderer draws it.
pub fn reflection(r: &a::ReflectionEffect) -> Reflection {
    Reflection {
        blur: emu_px(r.blur_rad),
        start_alpha: percent(r.st_a, 1.0),
        start_position: percent(r.st_pos, 0.0),
        end_alpha: percent(r.end_a, 0.0),
        end_position: percent(r.end_pos, 1.0),
        distance: emu_px(r.dist),
        direction: angle(r.dir),
        fade_direction: r.fade_dir.map_or(90.0, |a| degrees(Some(a))),
        scale: (percent(r.sx, 1.0), percent(r.sy, 1.0)),
        skew: (angle(r.kx), angle(r.ky)),
        alignment: alignment(r.algn.as_ref()),
        rotate_with_shape: r.rot_with_shape.unwrap_or(true),
    }
}
