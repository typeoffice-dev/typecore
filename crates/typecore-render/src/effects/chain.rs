//! An `a:effectLst` as one filter over the element's body, in OOXML's
//! compositing order (blur, soft edge, glow, outer shadow, inner shadow,
//! preset shadow, fill overlay), and the copies drawn behind the body (a
//! detached or transformed outer shadow, a preset shadow that scales or
//! shears, a reflection). SlideGlance 1's `effects.rs` `effects_of`.

use std::f64::consts::PI;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, BlendMode, CompositeOp, DisplayList, FilterSpace, Input, Paint, Path, Primitive, Rect,
    Transfer,
};

use super::copy::{Copy, CopyFilter};
use super::graph::{Graph, round_2};
use super::spec::{Blend, EffectList, FillOverlay};
use super::{
    ALPHA_SHARE_BLUR, INNER_SHADOW_BLUR_SHARE, OUTER_SHADOW_BLUR_SHARE, PRESET_SHADOW_SECOND_ALPHA,
    REFLECTION_BLUR_SHARE, SHAPE_GLOW, SOFT_EDGE_BLUR_SHARE, SOFT_EDGE_ERODE_SHARE, glow_spread,
    preset_shadow_shape,
};
use crate::error::RenderError;
use crate::fill::{Notes, Placement, paint};
use crate::spec::FillSpec;

/// Ink a body draws past its box (half an outline, an arrowhead), in px,
/// which a detached shadow's region keeps.
const SHADOW_INK_SLACK: f64 = 8.0;

/// Raster pixels of the 300 dpi bitmap PowerPoint draws an effect's result
/// into, per page pixel at 96 dpi.
const EFFECT_RASTER_PER_PX: f64 = 300.0 / 96.0;

/// What an effect list draws.
#[derive(Debug, Default)]
pub struct Chain {
    /// The filter over the body; empty for none.
    pub primitives: Vec<Primitive>,
    /// The copies drawn behind the body, bottom first.
    pub copies: Vec<Copy>,
}

/// Where the effects are drawn: the element's box, the map from its space to
/// the page, and the display list a fill overlay's picture goes into.
pub struct ChainCx<'l> {
    pub size: (f64, f64),
    pub to_page: Option<Affine>,
    /// Whether the filter leaves the element out of what it draws, for a list whose effects all lie
    /// under it ([`EffectList::lies_under`]).
    pub under: bool,
    pub list: &'l mut DisplayList,
    pub notes: &'l mut Notes,
}

/// `layers`, bottom first, under what is drawn so far; the element itself is left out where `cx` asks.
fn laid_under(g: &mut Graph, mut layers: Vec<Input>, last: Input, cx: &ChainCx<'_>) -> Input {
    if !(cx.under && last == Input::SourceGraphic) {
        layers.push(last);
    }
    g.merge(layers)
}

/// The translation that makes a pattern in a fill overlay start its tiles
/// where PowerPoint starts them.
///
/// PowerPoint 16.113.4 draws a shape with a fill overlay into a 300 dpi
/// bitmap of its own and tiles the overlay's pattern from that bitmap's top
/// left corner, not from the page's: five boxes at different offsets
/// (`SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx` slides 30 and 58) matched the
/// tiles anchored at the bitmap's corner to within the cell edges' rounding,
/// and the page's grid at 16 to 75 percent disagreement. The bitmap starts
/// one raster pixel before the box's rounded left and top edge.
fn raster_origin_shift(to_page: Affine, w: f64, h: f64) -> Affine {
    let covering = to_page.covering(Rect::new(0.0, 0.0, w, h));
    let snap = |edge: f64| ((edge * EFFECT_RASTER_PER_PX).round() - 1.0) / EFFECT_RASTER_PER_PX;
    Affine::translate(-snap(covering.x), -snap(covering.y))
}

pub fn blend_mode(mode: Blend) -> BlendMode {
    match mode {
        Blend::Over => BlendMode::Normal,
        Blend::Multiply => BlendMode::Multiply,
        Blend::Screen => BlendMode::Screen,
        Blend::Darken => BlendMode::Darken,
        Blend::Lighten => BlendMode::Lighten,
    }
}

/// The primitives of one `a:fillOverlay` over `base`; `None` with nothing
/// added for an overlay that paints nothing (a picture whose bytes the document
/// does not hold, a box with no area), which PowerPoint 16.113.4 for Mac
/// draws as nothing: a red box under a picture overlay with no blip, or one
/// naming a relationship the page does not hold, stayed red
/// (`testing/powerpoint-probes/fills-and-shadows`, `overlay-picture-no-blip`,
/// `overlay-picture-dangling`).
///
/// A solid overlay is clipped by the element's own alpha and blended by the
/// stated mode. A gradient, pattern or picture overlay is a fill of the whole
/// shape: PowerPoint 16.113 for Mac drew it at full strength over a
/// half-transparent shape and combined it with the shape as `multiply` does,
/// for `over` and `mult` alike (effects.pptx slides 28 to 30). So that fill
/// is clipped by where the shape paints at all, not by how strongly, and
/// `over` blends as `multiply`.
pub fn fill_overlay(
    g: &mut Graph,
    overlay: &FillOverlay,
    base: Input,
    cx: &mut ChainCx<'_>,
) -> Result<Option<Input>, RenderError> {
    let Some((flood, whole)) = fill_image(g, &overlay.fill, cx)? else {
        return Ok(None);
    };
    let mode = if whole && overlay.blend == Blend::Over {
        Blend::Multiply
    } else {
        overlay.blend
    };
    let clip = if whole {
        // Every pixel the shape paints at all counts as the shape.
        let mut table = vec![1.0; 20];
        table[0] = 0.0;
        g.alpha_map(base, Transfer::Discrete(table))
    } else {
        base
    };
    let clipped = g.composite(flood, clip, CompositeOp::In);
    Ok(Some(g.push(Primitive::Blend {
        input: clipped,
        input2: base,
        mode: blend_mode(mode),
    })))
}

/// `fill` as a graph node over the element's box: a flood for a solid fill, the painted
/// box for a gradient, a pattern or a picture (`true` beside it); `None` for a fill that
/// paints nothing.
pub fn fill_image(
    g: &mut Graph,
    fill: &FillSpec,
    cx: &mut ChainCx<'_>,
) -> Result<Option<(Input, bool)>, RenderError> {
    let (w, h) = cx.size;
    match fill {
        FillSpec::Solid(color) => Ok(Some((g.flood(*color), false))),
        FillSpec::Gradient(_) | FillSpec::Pattern(_) | FillSpec::Picture(_)
            if w > 0.0 && h > 0.0 =>
        {
            let to_page = cx
                .to_page
                .map(|to_page| to_page.then(raster_origin_shift(to_page, w, h)));
            let placement = Placement {
                size: Some((w, h)),
                rotation: 0.0,
                to_page,
            };
            let rect = Path::rect(Rect::new(0.0, 0.0, w, h))?;
            let Some(p) = paint(fill, &rect, placement, cx.list, cx.notes)? else {
                return Ok(None);
            };
            Ok(Some((g.box_image(w, h, p)?, true)))
        }
        _ => Ok(None),
    }
}

fn direction(distance: f64, degrees: f64) -> (f64, f64) {
    let rad = degrees * PI / 180.0;
    (
        round_2(distance * libm::cos(rad)),
        round_2(distance * libm::sin(rad)),
    )
}

fn shadow_primitives(deviation: f64, color: ResolvedColor) -> Vec<Primitive> {
    let mut g = Graph::default();
    let blur = g.blur(Input::SourceAlpha, deviation);
    let flood = g.flood(color);
    g.composite(flood, blur, CompositeOp::In);
    g.primitives
}

/// The filter and the copies of `eff` for an element's body.
pub fn effect_list(eff: &EffectList, cx: &mut ChainCx<'_>) -> Result<Chain, RenderError> {
    let mut chain = Chain::default();
    if eff.is_empty() {
        return Ok(chain);
    }
    let (w, h) = cx.size;
    let mut g = Graph::default();
    let mut last = Input::SourceGraphic;

    // `a:blur`, which `CT_EffectList` sequences first.
    if let Some((radius, grow)) = eff.blur {
        last = g.blur(Input::SourceGraphic, round_2(radius * ALPHA_SHARE_BLUR));
        // A blur that does not grow is cut at the box's sides.
        if !grow {
            let black = Paint::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0));
            let box_image = g.box_image(round_2(w), round_2(h), black)?;
            last = g.composite(last, box_image, CompositeOp::In);
        }
    }

    if let Some(radius) = eff.soft_edge {
        let core = g.disc_erosion(Input::SourceAlpha, radius * SOFT_EDGE_ERODE_SHARE);
        let mask = g.blur(core, round_2(radius * SOFT_EDGE_BLUR_SHARE));
        last = g.composite(Input::SourceGraphic, mask, CompositeOp::In);
    }

    if let Some((radius, color)) = eff.glow {
        let blur_in = if last == Input::SourceGraphic {
            Input::SourceAlpha
        } else {
            g.alpha_of(last)
        };
        let (grow, soften) = glow_spread(radius, SHAPE_GLOW);
        let grown = g.round_dilation(blur_in, grow);
        let blurred = g.blur(grown, soften);
        let flood = g.flood(color);
        let glow = g.composite(flood, blurred, CompositeOp::In);
        last = laid_under(&mut g, vec![glow], last, cx);
    }

    if let Some(sh) = &eff.outer_shadow {
        let deviation = round_2(sh.blur * OUTER_SHADOW_BLUR_SHARE);
        let (dx, dy) = direction(sh.distance, sh.direction);
        let alone = eff.soft_edge.is_none() && eff.glow.is_none() && eff.preset_shadow.is_none();
        let transformed = sh.scale != (1.0, 1.0) || sh.skew.0 != 0.0 || sh.skew.1 != 0.0;
        if transformed || alone {
            // The silhouette is scaled or skewed, which no filter primitive
            // does, so the shadow is a copy of the element drawn behind it
            // under a filter of its own; a plain shadow takes the same copy,
            // keeping the body out of a filter for the shadow's sake.
            chain.copies.push(Copy {
                offset: (dx, dy),
                scale: sh.scale,
                skew: sh.skew,
                alignment: sh.alignment.clone(),
                rotate_with_shape: sh.rotate_with_shape,
                filter: Some(CopyFilter {
                    primitives: shadow_primitives(deviation, sh.color),
                    pad: Some((3.0 * deviation + SHADOW_INK_SLACK).ceil()),
                    space: FilterSpace::Srgb,
                }),
                fade: None,
            });
        } else {
            let blur = g.blur(Input::SourceAlpha, deviation);
            let offset = g.offset(blur, dx, dy);
            let flood = g.flood(sh.color);
            let shadow = g.composite(flood, offset, CompositeOp::In);
            last = laid_under(&mut g, vec![shadow], last, cx);
        }
    }

    // PowerPoint 16.113.2 draws no inner shadow on a soft-edged shape: a
    // rectangle of `@rad` 5, 10 and 20 pt under a black inner shadow exported
    // the very picture it exported without one.
    let mut ended = false;
    if let Some(ish) = eff
        .inner_shadow
        .as_ref()
        .filter(|_| eff.soft_edge.is_none())
    {
        let deviation = round_2(ish.blur * INNER_SHADOW_BLUR_SHARE);
        // The shadow lies along the edge `@dir` points to, so the outside is
        // moved against `@dir` to fall inside that edge.
        let (dx, dy) = direction(ish.distance, ish.direction);
        let inverse = g.alpha_map(Input::SourceAlpha, Transfer::Table(vec![1.0, 0.0]));
        let blurred = g.blur(inverse, deviation);
        let offset = g.offset(blurred, -dx, -dy);
        let flood = g.flood(ish.color);
        let coloured = g.composite(flood, offset, CompositeOp::In);
        let clipped = g.composite(coloured, Input::SourceAlpha, CompositeOp::In);
        last = g.composite(clipped, last, CompositeOp::Over);
        // Nothing chains after an inner shadow but what reads the source.
        ended = true;
    }

    // `a:prstShdw`: one of the twenty presets, a copy of the silhouette offset
    // by `@dist` along `@dir`, scaled and sheared about the box's bottom for
    // the perspective presets, or a second fainter copy for the doubled ones.
    if let Some(ps) = &eff.preset_shadow {
        let (dx, dy) = direction(ps.distance, ps.direction);
        let shape = preset_shadow_shape(ps.preset);
        let merge_in = if ended { Input::SourceGraphic } else { last };
        if shape.is_affine() {
            let mut f = Graph::default();
            let flood = f.flood(ps.color);
            f.composite(flood, Input::SourceAlpha, CompositeOp::In);
            // Under the outer shadow's copy, where the element has one:
            // PowerPoint 16.113.4 for Mac drew a skewed green outer shadow over
            // a blue `shdw10`, and drew `shdw3` sheared beside a scaled outer
            // shadow as it drew it alone (`testing/powerpoint-probes/fills-and-shadows`,
            // `shadow-preset10-outer-skewed`, `shadow-preset3-outer-scaled`).
            chain.copies.insert(
                0,
                Copy {
                    offset: (dx, dy),
                    scale: (shape.scale_x, shape.scale_y),
                    skew: (shape.skew_x, 0.0),
                    alignment: shape.alignment.to_owned(),
                    rotate_with_shape: true,
                    filter: Some(CopyFilter {
                        primitives: f.primitives,
                        pad: None,
                        space: FilterSpace::Srgb,
                    }),
                    fade: None,
                },
            );
        } else {
            let offset = g.offset(Input::SourceAlpha, dx, dy);
            let flood = g.flood(ps.color);
            let first = g.composite(flood, offset, CompositeOp::In);
            let mut nodes = Vec::new();
            if let Some(factor) = shape.second_copy {
                let offset2 = g.offset(
                    Input::SourceAlpha,
                    round_2(dx * factor),
                    round_2(dy * factor),
                );
                let color2 = ResolvedColor {
                    alpha: ps.color.alpha * PRESET_SHADOW_SECOND_ALPHA,
                    ..ps.color
                };
                let flood2 = g.flood(color2);
                nodes.push(g.composite(flood2, offset2, CompositeOp::In));
            }
            nodes.push(first);
            last = laid_under(&mut g, nodes, merge_in, cx);
            ended = false;
        }
    }

    // `a:fillOverlay`: one more fill painted over the shape, combined by the
    // blend mode.
    if let Some(overlay) = &eff.fill_overlay {
        let base = if ended { Input::SourceGraphic } else { last };
        if let Some(result) = fill_overlay(&mut g, overlay, base, cx)? {
            last = result;
        }
    }
    let _ = last;

    if let Some(r) = &eff.reflection {
        let deviation = round_2(r.blur * REFLECTION_BLUR_SHARE);
        let filter = (deviation > 0.0).then(|| {
            let mut f = Graph::default();
            f.blur(Input::SourceGraphic, deviation);
            CopyFilter {
                primitives: f.primitives,
                pad: None,
                // SlideGlance 1's reflection blur stated no colour space, so
                // it blurred in SVG's default linear light.
                space: FilterSpace::LinearRgb,
            }
        });
        let dir = r.direction.to_radians();
        chain.copies.push(Copy {
            offset: (
                round_2(r.distance * libm::cos(dir)),
                round_2(r.distance * libm::sin(dir)),
            ),
            scale: r.scale,
            skew: r.skew,
            alignment: r.alignment.clone(),
            rotate_with_shape: r.rotate_with_shape,
            filter,
            fade: Some(r.clone()),
        });
    }

    chain.primitives = g.primitives;
    Ok(chain)
}
