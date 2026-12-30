//! An element's effects (`a:effectLst`, `a:effectDag`) as a filter over it
//! and copies of it drawn behind it (SlideGlance 1's `effects.rs`).
//!
//! The blur, the glow, the soft edges, the inner shadow and the overlay of an
//! `a:effectLst` are its face's: PowerPoint 16.114 drew the words of a shape plain
//! beside each of them, whether the shape had a fill, a line alone or neither,
//! and cast the shadows and the reflection from the face as those effects left it and
//! from the words (`testing/powerpoint-probes/effects-and-words`). An `a:effectDag` is
//! drawn over the face and the words together, and the words once more over it.
//!
//! SlideGlance 1 drew a large element's detached shadow as tiles, each under
//! a filter small enough for WebKit to allocate; that was a browser's buffer
//! limit, not part of the drawing, so a display list states one filter over
//! the shadow's whole reach and leaves buffers to the backend.

pub mod blip;
mod chain;
mod copy;
mod dag;
mod extent;
mod graph;
pub mod group;
mod in_scene;
mod opacity;
mod overlay;
pub mod spec;

use typecore_draw::{
    Affine, DisplayList, Filter, FilterSpace, GlyphRun, Group, Item, NodeKey, Primitive, Rect,
};
use typecore_model::resolve::{Applied, Effects, SchemaColor, Themed};
use typecore_model::schema::a;

use crate::copies::unkeyed;
use crate::error::RenderError;
use crate::fill::{Notes, tight_bounds};
use crate::geometry::Geometry;
use crate::renderer::Part;
use crate::spec::Paints;
use crate::transform::Frame;
use chain::{ChainCx, effect_list, reflection_copy};
pub use copy::laid_about;
use copy::{Copy, half_past};
pub(crate) use extent::grown;
pub use extent::{Extent, Outline};
use extent::{Lit, LitShadow};
pub(crate) use in_scene::InScene;
pub(crate) use opacity::even as even_opacity;
use opacity::faintest;
use spec::{EffectsSpec, Reflection};

/// How a glow's alpha falls off outside what it surrounds: at a distance `d`
/// it is `Phi((grow - d) / soften)`, both shares of `@rad`. Drawn as a
/// dilation by `grow` and a Gaussian blur of `soften`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlowSpread {
    /// Where the glow is half its strength, as a share of the radius.
    pub grow: f64,
    /// The blur's standard deviation, as a share of the radius.
    pub soften: f64,
}

/// A shape's glow, fitted in PowerPoint 16.113.2 to a 10 pt and a 20 pt glow
/// round a rectangle (rms 0.002 in alpha, the same shares at both radii).
pub const SHAPE_GLOW: GlowSpread = GlowSpread {
    grow: 0.473,
    soften: 0.166,
};

/// The dilation radius and the blur deviation, in px, of a glow of `radius`
/// px.
pub fn glow_spread(radius: f64, spread: GlowSpread) -> (f64, f64) {
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    (round(radius * spread.grow), round(radius * spread.soften))
}

/// How far out `a:alphaOutset @rad` grows a silhouette, as a share of `@rad`.
/// Measured in PowerPoint 16.113.4 on 300 by 200 px rectangles
/// (`SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx` slides 32, 62 and 63): 0.85
/// to 0.95 of the radius, 0.91 on average, with round corners.
pub const ALPHA_OUTSET_REACH: f64 = 0.91;

/// How far `a:blur @rad` blurs an element: the deviation is a third of the
/// radius. Measured in PowerPoint 16.113.4 on a rectangle blurred 10 and 20
/// pt (`effects.pptx` slides 25 to 27): each edge was a Gaussian edge of
/// deviation 4.5 and 8.9 px centred on the box's side. With `@grow` 1 it ran
/// out past the side; with `@grow` 0 it was cut at the side, at half
/// strength there.
pub const ALPHA_SHARE_BLUR: f64 = 1.0 / 3.0;

/// How far an outer shadow's `@blurRad` blurs it: the deviation is a third of
/// the radius. Measured in PowerPoint 16.113.2 on black shadows of
/// `@blurRad` 1 to 24 pt, each shadow's alpha across its edge was a Gaussian
/// edge of deviation `@blurRad / 3` centred on the silhouette (largest error
/// 0.004) and clear at `@blurRad` beyond it.
pub const OUTER_SHADOW_BLUR_SHARE: f64 = 1.0 / 3.0;

/// How far inside the silhouette a soft edge's fade is centred, as a share of
/// `@rad`, and how wide the fade is, as the deviation of a Gaussian edge over
/// the same radius. Measured in PowerPoint 16.113.2, which exports a
/// soft-edged shape as a picture with the fade in its alpha: across
/// rectangles of `@rad` 2, 5, 10 and 20 pt the alpha from the edge inward was
/// a Gaussian edge centred 0.84 to 0.87 `@rad` in with deviation 0.33 `@rad`,
/// clear on the edge itself and opaque by 1.8 `@rad`.
pub const SOFT_EDGE_ERODE_SHARE: f64 = 0.86;
pub const SOFT_EDGE_BLUR_SHARE: f64 = 0.33;

/// How far an inner shadow's `@blurRad` blurs it: at `@dist` 0 and `@blurRad`
/// 2 to 24 pt the alpha inward from every edge of a white rectangle was a
/// Gaussian edge of deviation `@blurRad / 3` at half strength on the edge
/// (PowerPoint 16.113.2); at `@dist` 8 pt and `@dir` 0 a band 8 pt wide lay
/// along the right edge: the shadow lies on the side `@dir` points to.
pub const INNER_SHADOW_BLUR_SHARE: f64 = 1.0 / 3.0;

/// How far a reflection's `@blurRad` blurs it: the deviation is a third of
/// the radius, which put the blurred side edge of a 5 pt reflection in
/// PowerPoint 16.113.2 where it fell (16 % to 84 % across 3.4 pt).
pub const REFLECTION_BLUR_SHARE: f64 = 1.0 / 3.0;

/// How opaque the farther copy of `shdw13`, `shdw17` and `shdw18` is, as a
/// share of the nearer one's: under a face of alpha 0.5 the nearer copy of
/// an opaque red was 0.5 on white, the farther 0.3 and the two together 0.65
/// (slides 13, 17 and 18 of the probe document).
pub const PRESET_SHADOW_SECOND_ALPHA: f64 = 0.6;

/// The skew of a preset's shadow, whose tangent is `0.866`: the top row of
/// `shdw3` (half height, standing on the box's bottom) sat 171 px left of its
/// bottom row over a 200 px box.
const PRESET_SHADOW_SHEAR_DEG: f64 = 40.893;

/// What one `ST_PresetShadowVal` does besides the offset every preset takes
/// from `@dist` and `@dir`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresetShadowShape {
    /// The point of the box that stays put, as an `ST_RectAlignment` token.
    pub alignment: &'static str,
    pub scale_x: f64,
    pub scale_y: f64,
    /// `skewX` in degrees, by the height of the box the scale does not touch
    /// ([`copy::scaled_and_skewed`]).
    pub skew_x: f64,
    /// A second copy offset by this multiple of the first one's offset.
    pub second_copy: Option<f64>,
}

impl PresetShadowShape {
    const OFFSET: Self = Self {
        alignment: "b",
        scale_x: 1.0,
        scale_y: 1.0,
        skew_x: 0.0,
        second_copy: None,
    };

    pub fn is_affine(&self) -> bool {
        self.scale_x != 1.0 || self.scale_y != 1.0 || self.skew_x != 0.0
    }
}

/// The shape of `shdw<preset>`, measured from PowerPoint 16.113.4's PDF
/// export of `effects.pptx` slides 1 to 20: a 300 by 200 px rectangle, each
/// preset 20 px at 45 degrees. Presets 1, 2, 5, 6 and 14 drew the box offset
/// alone; 3, 11 and 4, 12 stood half height on the box's bottom, sheared left
/// and right; 7, 15 and 8, 16 the same mirrored below the bottom; 19 stood
/// half height unsheared and 20 mirrored full height below; 9 shrank to 0.75
/// about the top left and 10 grew to 1.25 about the bottom right; 13 added a
/// fainter copy at twice the offset and 17 and 18 one at the opposite
/// offset. A number outside the twenty draws the offset alone.
pub fn preset_shadow_shape(preset: u8) -> PresetShadowShape {
    let leaning = |scale_y: f64, skew_x: f64| PresetShadowShape {
        scale_y,
        skew_x,
        ..PresetShadowShape::OFFSET
    };
    match preset {
        3 | 11 => leaning(0.5, PRESET_SHADOW_SHEAR_DEG),
        4 | 12 => leaning(0.5, -PRESET_SHADOW_SHEAR_DEG),
        7 | 15 => leaning(-0.5, PRESET_SHADOW_SHEAR_DEG),
        8 | 16 => leaning(-0.5, -PRESET_SHADOW_SHEAR_DEG),
        19 => leaning(0.5, 0.0),
        20 => leaning(-1.0, 0.0),
        9 => PresetShadowShape {
            alignment: "tl",
            scale_x: 0.75,
            scale_y: 0.75,
            ..PresetShadowShape::OFFSET
        },
        10 => PresetShadowShape {
            alignment: "br",
            scale_x: 1.25,
            scale_y: 1.25,
            ..PresetShadowShape::OFFSET
        },
        13 => PresetShadowShape {
            second_copy: Some(2.0),
            ..PresetShadowShape::OFFSET
        },
        17 | 18 => PresetShadowShape {
            second_copy: Some(-1.0),
            ..PresetShadowShape::OFFSET
        },
        _ => PresetShadowShape::OFFSET,
    }
}

/// An element's effects read from the model.
pub fn read(
    paints: &Paints<'_>,
    effects: Effects<'_>,
    placeholder: Option<&a::StyleMatrixReferenceChoiceChoice>,
) -> Result<Option<EffectsSpec>, RenderError> {
    let placeholder = placeholder.map(SchemaColor::from);
    Ok(match effects {
        Effects::List(list) => {
            let list = paints.effect_list(list, placeholder)?;
            (!list.is_empty()).then(|| EffectsSpec::List(Box::new(list)))
        }
        Effects::Container(dag) => Some(EffectsSpec::Dag(paints.container(dag, placeholder)?)),
    })
}

/// An element's own effects and its nearest group's.
///
/// PowerPoint 16.114 for Mac drew both: a group's red outer shadow cast to the right
/// stood beside a shape's own blue one cast downwards, each cast from the shape's body
/// alone, the corner between them left empty (`testing/powerpoint-probes/unprobed-rows`,
/// `effects` slide 14).
#[derive(Debug, Default)]
pub struct ElementEffects {
    pub own: Option<EffectsSpec>,
    pub group: Option<EffectsSpec>,
    /// Whether parts of the element are drawn in groups of their own, which a build shows and moves
    /// apart from what the effects cast.
    pub parts: bool,
    /// The key of the group the element's face is drawn in with what the effects cast, apart from its
    /// words; `None` for no such group.
    pub background: Option<NodeKey>,
    /// Whether the effects of a group around the element are cast from it too
    /// ([`group::Gathered`]).
    pub gathered: bool,
}

/// What an element draws in its box.
#[derive(Clone, Debug, Default)]
pub struct Body {
    /// Its face, a fill and a line, and the words over it.
    pub items: Vec<Item>,
    /// How many of the items the face is.
    pub face: usize,
}

impl Body {
    /// A body with no words over it.
    pub fn faced(items: Vec<Item>) -> Self {
        Self {
            face: items.len(),
            items,
        }
    }
}

impl ElementEffects {
    /// The effects `own` of an element of `part` under the ancestors' `group`.
    pub fn read<'a>(
        paints: &Paints<'_>,
        part: &Part<'a>,
        own: Option<&Applied<'a, Themed<'a, Effects<'a>>>>,
        group: Option<Effects<'_>>,
    ) -> Result<Self, RenderError> {
        Ok(Self {
            own: match own {
                Some(Applied { value, source }) => read(
                    &paints.found_in(part.rels_of(*source)),
                    value.value,
                    value.placeholder_color,
                )?,
                None => None,
            },
            group: match group {
                Some(g) => read(paints, g, None)?,
                None => None,
            },
            parts: false,
            background: None,
            gathered: false,
        })
    }

    /// The effects whose transform moves the element: its own, else its group's.
    pub fn mover(&self) -> Option<&EffectsSpec> {
        self.own.as_ref().or(self.group.as_ref())
    }

    /// Whether one of them is drawn over the element's words with its face, as a container is.
    pub fn lie_over_words(&self) -> bool {
        [&self.own, &self.group]
            .into_iter()
            .flatten()
            .any(|spec| matches!(spec, EffectsSpec::Dag(_)))
    }

    /// Whether one of them is cast from the element: a shadow outside it or a reflection.
    pub fn casts(&self) -> bool {
        [&self.own, &self.group]
            .into_iter()
            .flatten()
            .any(|spec| match spec {
                EffectsSpec::List(list) => {
                    list.outer_shadow.is_some()
                        || list.preset_shadow.is_some()
                        || list.reflection.is_some()
                }
                EffectsSpec::Dag(_) => false,
            })
    }

    /// The element placed by `frame` as these effects take it ([`Extent::of`]).
    pub fn extent<'f>(
        &self,
        frame: &'f Frame,
        geometry: Option<&Geometry>,
        outside: f64,
    ) -> Result<Extent<'f>, RenderError> {
        if self.gathered || self.mover().is_some() {
            Extent::of(frame, geometry, outside)
        } else {
            Ok(Extent::from(frame))
        }
    }

    /// `body` with the group's effects and then the element's own over it, each from the body
    /// alone, `scene` for an element drawn in a 3D scene.
    pub(crate) fn apply(
        &self,
        body: Body,
        extent: &Extent<'_>,
        to_page: Option<Affine>,
        list: &mut DisplayList,
        notes: &mut Notes,
        scene: Option<&InScene>,
    ) -> Result<Vec<Item>, RenderError> {
        let cast = Cast {
            scene,
            parts: self.parts,
            glowless: false,
        };
        let casting = Casting::of(&body);
        let mut layers = |spec| layers(spec, casting, extent, to_page, list, notes, cast);
        match (&self.group, &self.own) {
            (None, None) => Ok(self.drawn(Layers::default(), body)),
            (Some(spec), None) | (None, Some(spec)) => {
                let layers = layers(spec)?;
                Ok(self.drawn(layers, body))
            }
            (Some(group), Some(own)) => {
                let (group, own) = (layers(group)?, layers(own)?);
                let mut out = self.drawn(group, body.clone());
                out.extend(self.drawn(own, body));
                Ok(out)
            }
        }
    }

    /// `body` over and under `layers`.
    ///
    /// A face drawn apart is one group with what lies under the element, since the two come and go as
    /// one picture: PowerPoint 16.114 for Mac faded the fill of a shape in with its shadow and showed
    /// none of the shadow through the fill halfway, and brought the shadow of the words of a shape with
    /// neither a fill nor a line in with the background (`testing/powerpoint-probes/time-dials`,
    /// `targets.py`). A filter over the whole body keeps the face and the words in it, and what lies
    /// under them is a group of its own.
    fn drawn(&self, layers: Layers, mut body: Body) -> Vec<Item> {
        let words = body.items.split_off(body.face);
        let Some(key) = &self.background else {
            return layers.with(body.items, words);
        };
        let apart = |items: Vec<Item>| {
            (!items.is_empty()).then(|| {
                let mut group = Group::new(items);
                group.key = Some(key.clone());
                Item::Group(group)
            })
        };
        let Layers { mut under, over } = layers;
        match over {
            Some(Over {
                filter,
                words: true,
            }) => {
                let inner = apart(body.items).into_iter().chain(words).collect();
                let under = apart(under).into_iter();
                under.chain([filtered(inner, filter)]).collect()
            }
            Some(Over {
                filter,
                words: false,
            }) => {
                under.push(filtered(body.items, filter));
                apart(under).into_iter().chain(words).collect()
            }
            None => {
                under.append(&mut body.items);
                apart(under).into_iter().chain(words).collect()
            }
        }
    }
}

/// The map an element's `a:xfrm` effects move it by inside its frame; the
/// identity for none.
pub fn transform_of(spec: Option<&EffectsSpec>) -> Affine {
    match spec {
        Some(EffectsSpec::Dag(dag)) => dag::transforms(dag),
        Some(EffectsSpec::List(_)) | None => Affine::IDENTITY,
    }
}

/// The box covering what `items` draw, geometry only (a stroke's width left
/// out), as SVG's bounding box of a group is; `None` for nothing drawn.
pub fn items_bbox(items: &[Item]) -> Option<Rect> {
    let mut out: Option<Rect> = None;
    for item in items {
        let rect = match item {
            Item::Path(p) => Some(tight_bounds(&p.path)),
            Item::Picture(p) => Some(p.dest()),
            Item::Group(g) => items_bbox(&g.items).map(|b| g.transform.covering(b)),
            Item::Glyphs(run) => glyphs_box(run),
            Item::Warp(w) => w.bounds(),
        };
        if let Some(rect) = rect {
            out = Some(out.map_or(rect, |o| o.union(rect)));
        }
    }
    out
}

/// The box a run's glyphs stand in: each glyph's advance across and its em
/// from its size above the baseline to a quarter of it below, a turned
/// glyph a square of its size about its origin. The outlines are a
/// backend's to read, so this is the em box rather than the ink, which it
/// covers but for a swash or an accent reaching past the em.
fn glyphs_box(run: &GlyphRun) -> Option<Rect> {
    let origin = run.origin();
    let size = run.size();
    let boxes = run.glyphs().iter().map(|g| {
        let (x, y) = (origin.x + g.x, origin.y + g.y);
        if g.rotate == 0.0 {
            Rect::new(x, y - size, g.advance.max(0.0), 1.25 * size)
        } else {
            Rect::new(x - size, y - size, 2.0 * size, 2.0 * size)
        }
    });
    boxes.reduce(Rect::union)
}

/// `body` (the face of the element `extent` places, in its own box) with `spec`'s effects: the
/// copies behind it, then the body under the filter, if any.
pub fn apply<'c>(
    spec: &EffectsSpec,
    body: Vec<Item>,
    extent: impl Into<Extent<'c>>,
    to_page: Option<Affine>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let layers = layers(
        spec,
        Casting::faced(&body),
        &extent.into(),
        to_page,
        list,
        notes,
        Cast::default(),
    )?;
    Ok(layers.with(body, Vec::new()))
}

/// What `spec` draws under `body`, for a caller that draws the body itself. Effects that change the
/// element, and a graph of effects, draw it with them, so theirs hold the body.
pub fn under<'c>(
    spec: &EffectsSpec,
    body: &[Item],
    extent: impl Into<Extent<'c>>,
    to_page: Option<Affine>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let layers = layers(
        spec,
        Casting::faced(body),
        &extent.into(),
        to_page,
        list,
        notes,
        Cast::default(),
    )?;
    Ok(match layers.over {
        Some(_) => layers.with(body.to_vec(), Vec::new()),
        None => layers.under,
    })
}

/// The shadows the list `spec` casts under `body`, each from the body as the rest of the list leaves it,
/// for a caller that draws the body and its glow itself. A graph of effects casts none by itself.
pub fn shadows<'c>(
    spec: &EffectsSpec,
    body: &[Item],
    extent: impl Into<Extent<'c>>,
    to_page: Option<Affine>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let alone = Cast {
        glowless: true,
        ..Cast::default()
    };
    let layers = layers(
        spec,
        Casting::faced(body),
        &extent.into(),
        to_page,
        list,
        notes,
        alone,
    )?;
    Ok(layers.under)
}

/// The copy `stated` lays of `body`, which stands as `extent` says, its fade across that extent
/// alone; `None` where it draws nothing.
pub fn reflect(
    stated: &Reflection,
    body: &[Item],
    extent: &Extent<'_>,
) -> Result<Option<Item>, RenderError> {
    let copy = Copy {
        gap: 0.0,
        ..reflection_copy(stated)
    };
    copy.items(extent, body, &Lit::default(), 0.0)
}

/// What the effects of an element are cast from.
#[derive(Clone, Copy, Default)]
struct Cast<'s> {
    /// The scene the element is drawn in.
    scene: Option<&'s InScene>,
    /// Whether parts of the element are drawn in groups of their own.
    parts: bool,
    /// Whether the glow, from which the shadows are cast too, is its caller's to draw.
    glowless: bool,
}

/// What an element draws, as its effects take it.
#[derive(Clone, Copy)]
struct Casting<'i> {
    /// The face, over which the effects of a list are drawn; all that a group draws.
    face: &'i [Item],
    /// The face without the words in it, which cast no scaled shadow.
    wordless: &'i [Item],
    /// The words over the face.
    words: &'i [Item],
}

impl<'i> Casting<'i> {
    fn of(body: &'i Body) -> Self {
        let (face, words) = body.items.split_at(body.face);
        Self {
            words,
            ..Self::faced(face)
        }
    }

    /// An element with no words over it.
    fn faced(face: &'i [Item]) -> Self {
        Self {
            face,
            wordless: face,
            words: &[],
        }
    }
}

/// What a list or a graph of effects adds to an element.
#[derive(Default)]
struct Layers {
    /// What lies under the element, bottom first.
    under: Vec<Item>,
    over: Option<Over>,
}

/// The filter an element is drawn under.
struct Over {
    filter: Filter,
    /// Whether the words are drawn under it with the face.
    words: bool,
}

impl Layers {
    /// `face` and `words` over what lies under them.
    fn with(self, mut face: Vec<Item>, mut words: Vec<Item>) -> Vec<Item> {
        let mut out = self.under;
        match self.over {
            Some(over) if over.words => {
                face.append(&mut words);
                out.push(filtered(face, over.filter));
            }
            Some(over) => out.push(filtered(face, over.filter)),
            None => out.append(&mut face),
        }
        out.append(&mut words);
        out
    }
}

fn filtered(items: Vec<Item>, filter: Filter) -> Item {
    let mut group = Group::new(items);
    group.filter = Some(Box::new(filter));
    Item::Group(group)
}

/// What `spec` draws over and under the element that draws `casting`, `cast` from it.
///
/// What lies under the element is cast from the whole of it and drawn apart from it, whether or not its
/// parts are groups of their own, so that a morph mixes the same groups in every drawing. PowerPoint 16.114 for Mac kept the shadow and the reflection of a text box
/// whole and in place while its paragraphs came in and moved, one of them or all of them absent
/// (`testing/powerpoint-probes/time-dials`, `targets.py`).
///
/// An element is reflected as it is drawn, with its glow, its shadows and its soft edges, and its
/// reflection lies under them: PowerPoint 16.114 laid the shadow of a box, moved or half as wide, over
/// its reflection (`testing/powerpoint-probes/reflections`, `reflected-effects`, `grouped-effects`).
fn layers(
    spec: &EffectsSpec,
    casting: Casting<'_>,
    extent: &Extent<'_>,
    to_page: Option<Affine>,
    list: &mut DisplayList,
    notes: &mut Notes,
    cast: Cast<'_>,
) -> Result<Layers, RenderError> {
    let shown = cast.scene.map(|scene| scene.effects(spec));
    let spec = shown.as_deref().unwrap_or(spec);
    let apart = matches!(spec, EffectsSpec::List(effects) if effects.lies_under());
    let mut cx = ChainCx {
        size: (extent.frame.w, extent.frame.h),
        outline: match extent.outlines.as_slice() {
            [outline] => Some(&outline.path),
            _ => None,
        },
        to_page,
        under: apart,
        opacity: faintest(casting.face),
        list,
        notes,
    };
    let bare = |items: &[Item]| match cast.parts {
        true => unkeyed(items),
        false => items.to_vec(),
    };
    let chain = match spec {
        EffectsSpec::List(effects) => effect_list(effects, &mut cx)?,
        EffectsSpec::Dag(dag) => {
            let primitives = dag::dag_primitives(dag, &mut cx)?;
            let whole = [casting.face, casting.words].concat();
            let filter = filter_over(&whole, extent, 0.0, primitives)?;
            return Ok(Layers {
                under: Vec::new(),
                over: filter.map(|filter| Over {
                    filter,
                    words: true,
                }),
            });
        }
    };
    let filter = filter_over(casting.face, extent, chain.reach, chain.primitives)?;
    // The face as the filter leaves it.
    let lit = |face: &[Item]| {
        let mut face = bare(face);
        match &filter {
            // A filter that leaves the element out draws what lies under it.
            Some(filter) if apart => {
                face.insert(0, filtered(face.clone(), filter.clone()));
                face
            }
            Some(filter) => vec![filtered(face, filter.clone())],
            None => face,
        }
    };
    let words = bare(casting.words);
    let shown = [lit(casting.face), words.clone()].concat();
    let mut under = Vec::new();
    for copy in &chain.copies {
        if let Some(scene) = cast.scene {
            let (face, _) = scene.flat.items.split_at(scene.flat.face);
            under.extend(scene.laid(copy, extent, face)?);
            continue;
        }
        let (from, past) = match (copy.plain, copy.wordless) {
            (true, _) => ([bare(casting.face), words.clone()].concat(), 0.0),
            (false, true) => (lit(casting.wordless), chain.reach),
            (false, false) => (shown.clone(), chain.reach),
        };
        under.extend(copy.items(extent, &from, &Lit::default(), past)?);
    }
    if let Some(copy) = &chain.reflection {
        let reflected = match cast.scene {
            // An element in a scene is reflected alone.
            Some(scene) => scene.laid(copy, extent, &bare(&scene.flat.items))?,
            None => {
                let laid = |copy: &Copy| LitShadow {
                    at: copy.framed_transform(extent),
                    blur: copy.blur,
                    glow: if copy.plain { 0.0 } else { chain.glow },
                    words: !copy.wordless,
                };
                let lit = Lit {
                    glow: chain.glow,
                    shadows: chain.copies.iter().map(laid).collect(),
                };
                let shown = [under.clone(), shown].concat();
                copy.items(extent, &shown, &lit, chain.reach)?
            }
        };
        under.splice(0..0, reflected);
    }
    match filter {
        Some(filter) if apart => {
            if !cast.glowless {
                under.push(filtered(bare(casting.face), filter));
            }
            Ok(Layers { under, over: None })
        }
        filter => Ok(Layers {
            under,
            over: filter.map(|filter| Over {
                filter,
                words: false,
            }),
        }),
    }
}

/// The filter of `primitives`, which draw `reach` px past what they are given, over `items`; `None`
/// for one that changes nothing or lies over nothing.
///
/// Its region is SVG's default or, for an element as thin as a level line, what the filter draws.
fn filter_over(
    items: &[Item],
    extent: &Extent<'_>,
    reach: f64,
    primitives: Vec<Primitive>,
) -> Result<Option<Filter>, RenderError> {
    let Some(drawn) = items_bbox(items).filter(|_| !primitives.is_empty()) else {
        return Ok(None);
    };
    let region = half_past(drawn).union(grown(extent.outline(Affine::IDENTITY), reach));
    if !region.has_area() {
        return Ok(None);
    }
    Ok(Some(
        Filter::new(region, primitives)?.with_space(FilterSpace::Srgb),
    ))
}

#[cfg(test)]
mod tests;
