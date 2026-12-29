//! A run's glow and shadows (`a:rPr/a:effectLst`): the glow and the outer
//! shadow layers under the run's drawing, the inner shadow a layer over it
//! (SlideGlance 1's `text/glow.rs` and `text/shadow.rs`).
//!
//! Each layer is the run's drawing again inside a group whose filter keeps
//! only the layer. A shadow's blur is the shape shadows' own share of its
//! radius ([`crate::effects`]), and its blur and offset are drawn smaller on
//! smaller letters, those of an outer shadow otherwise than those of an inner
//! one ([`text_outer_shadow_px`], [`text_inner_shadow_scale`]).

use std::iter::once;

use typecore_color::ResolvedColor;
use typecore_draw::{
    CompositeOp, DrawError, Filter, FilterSpace, Group, Input, Item, MorphologyOp, Primitive, Rect,
    Transfer,
};
use typecore_text::applied::{Glow, RunEffects};

use super::runs::PX_PER_PT;
use crate::effects::{GlowSpread, INNER_SHADOW_BLUR_SHARE, OUTER_SHADOW_BLUR_SHARE, glow_spread};
use crate::units::{degrees, emu_px};

/// A run's glow, fitted to PowerPoint's: dilated by 0.64 of its radius and
/// blurred by 0.21 of it.
pub(crate) const TEXT_GLOW: GlowSpread = GlowSpread {
    grow: 0.64,
    soften: 0.21,
};

/// The radius, in px, a run's glow of `radius_px` is drawn with on glyphs
/// of `size_pt`. PowerPoint's text glow grows with the glyphs: a 10 pt glow
/// reached 6 px beyond a 24 pt stem and 18 px beyond a 160 pt one, and the
/// seven measured pairs fit one radius scaled by `(size / 96 pt) ^ 0.65`.
pub(crate) fn text_glow_radius_px(radius_px: f64, size_pt: f64) -> f64 {
    radius_px * libm::pow(size_pt.max(1.0) / 96.0, 0.65)
}

/// The size, in points, of the letters whose outer shadow lies as far and is as soft as it states, the
/// power of the size both grow with, and the first part of either, in points, which every size draws.
const OUTER_SHADOW_AS_STATED_PT: f64 = 77.0;
const OUTER_SHADOW_GROWTH: f64 = 0.7;
const OUTER_SHADOW_KEPT_PT: f64 = 0.4;

/// The offset or the blur, in px, that a run's outer shadow is drawn with on letters of `size_pt` where
/// it states `stated_px`: the first 0.4 pt of it and the rest times (`size_pt` / 77 pt) ^ 0.7.
///
/// Measured in PowerPoint 16.114's PDFs (`testing/powerpoint-probes/effects-and-words` of the builder):
/// hard shadows of 3, 4, 9 and 27 pt on letters of 10 to 160 pt, along the line and at 45 degrees, stood
/// within 0.06 pt of it, those of 27 pt within 0.13. Shadows of `@blurRad` 8 pt on 20, 40, 80 and 160 pt
/// had deviations of 1.1, 1.8, 2.9 and 4.4 pt, a third of what it gives within the steps of the masks.
pub(crate) fn text_outer_shadow_px(stated_px: f64, size_pt: f64) -> f64 {
    let kept = stated_px.min(OUTER_SHADOW_KEPT_PT * PX_PER_PT);
    let growth = libm::pow(
        size_pt.max(1.0) / OUTER_SHADOW_AS_STATED_PT,
        OUTER_SHADOW_GROWTH,
    );
    kept + (stated_px - kept) * growth
}

/// The size, in points, of the letters whose inner shadow lies as far and is as soft as it states.
const INNER_SHADOW_AS_STATED_PT: f64 = 115.4;

/// How much of its stated offset and blur a run's inner shadow is drawn with on letters of `size_pt`: as
/// much as they have of 115.4 pt.
///
/// PowerPoint 16.114's PDFs hold it as a picture of 300 pixels to the inch. Hard ones of 1.5 to 27 pt on
/// letters of 10 to 160 pt reached that far in from the edge to the pixel, in every direction and in two
/// faces, and `@blurRad` 8 pt had deviations of 0.24, 0.45, 0.95, 1.8 and 3.7 pt on 10, 20, 40, 80 and
/// 160 pt, a third of it. The inner shadow of a shape lay as far as it states.
pub(crate) fn text_inner_shadow_scale(size_pt: f64) -> f64 {
    size_pt.max(1.0) / INNER_SHADOW_AS_STATED_PT
}

/// The offset `distance` px along `direction` degrees (0 right, 90 down).
fn offset(distance: f64, direction: f64) -> (f64, f64) {
    let rad = direction.to_radians();
    (distance * libm::cos(rad), distance * libm::sin(rad))
}

/// `items` in a group under `filter` over `region`, drawn in sRGB.
fn layer(items: Vec<Item>, region: Rect, primitives: Vec<Primitive>) -> Result<Item, DrawError> {
    let mut group = Group::new(items);
    group.filter = Some(Box::new(
        Filter::new(region, primitives)?.with_space(FilterSpace::Srgb),
    ));
    Ok(Item::Group(group))
}

/// `rect` grown by `by` on every side.
fn grown(rect: Rect, by: f64) -> Rect {
    Rect::new(
        rect.x - by,
        rect.y - by,
        rect.width + 2.0 * by,
        rect.height + 2.0 * by,
    )
}

/// The flood of `color` kept where `shape` is.
fn coloured(primitives: &mut Vec<Primitive>, shape: Input, color: ResolvedColor) {
    primitives.push(Primitive::Flood { color });
    let flood = Input::Result(primitives.len() - 1);
    primitives.push(Primitive::Composite {
        input: flood,
        input2: shape,
        op: CompositeOp::In,
    });
}

/// The glow `stated` round `drawing`, whose glyphs of `size_pt` lie inside `cell`, and how far past the
/// cell it reaches, in px.
///
/// Its region reaches its dilation and three deviations of its blur past the
/// cell, so a glow round a thin stem is never cut short: a region sized from
/// the ink ended PowerPoint's 20 pt glow round a 48 pt `I` a few pixels out,
/// where PowerPoint still drew 0.73 alpha 8 px from the stem.
fn glowing(
    drawing: Vec<Item>,
    stated: &Glow<'_>,
    size_pt: f64,
    cell: Rect,
) -> Result<(Item, f64), DrawError> {
    let radius = text_glow_radius_px(emu_px(stated.effect.rad), size_pt);
    let (grow, soften) = glow_spread(radius, TEXT_GLOW);
    let reach = grow + 3.0 * soften;
    let mut p = vec![
        Primitive::Morphology {
            input: Input::SourceAlpha,
            op: MorphologyOp::Dilate,
            radius_x: grow,
            radius_y: grow,
        },
        Primitive::GaussianBlur {
            input: Input::Result(0),
            std_dev_x: soften,
            std_dev_y: soften,
        },
    ];
    coloured(&mut p, Input::Result(1), stated.color);
    Ok((layer(drawing, grown(cell, reach), p)?, reach))
}

/// `drawing` (a run's highlight, its glyphs or its lines, set at `size_pt`,
/// its glyphs inside `cell`) with the glow and shadows `effects` state round it:
/// the outer shadow and the glow under it, the inner shadow over it.
///
/// The outer shadow is cast from the drawing over its glow, as a shape's is
/// from its face with the glow (PowerPoint 16.114, letters of 40 pt with a
/// glow of 5 pt). A shadow's region reaches the cell's own size past it on
/// every side, as SlideGlance 1's three times the drawing's box did, and as
/// much further as the glow it is cast from.
pub(crate) fn around(
    drawing: Vec<Item>,
    effects: &RunEffects<'_>,
    size_pt: f64,
    cell: Rect,
) -> Result<Vec<Item>, DrawError> {
    if drawing.is_empty() {
        return Ok(drawing);
    }
    let shadow_region = Rect::new(
        cell.x - cell.width,
        cell.y - cell.height,
        3.0 * cell.width,
        3.0 * cell.height,
    );
    let glow = match &effects.glow {
        Some(stated) => Some(glowing(drawing.clone(), stated, size_pt, cell)?),
        None => None,
    };
    let mut out = Vec::new();
    if let Some(shadow) = &effects.outer_shadow {
        let e = shadow.effect;
        let drawn = |stated| text_outer_shadow_px(emu_px(stated), size_pt);
        let (dx, dy) = offset(drawn(e.dist), degrees(e.dir));
        let blur = drawn(e.blur_rad) * OUTER_SHADOW_BLUR_SHARE;
        let mut p = vec![
            Primitive::GaussianBlur {
                input: Input::SourceAlpha,
                std_dev_x: blur,
                std_dev_y: blur,
            },
            Primitive::Offset {
                input: Input::Result(0),
                dx,
                dy,
            },
        ];
        coloured(&mut p, Input::Result(1), shadow.color);
        let (cast, region) = match &glow {
            Some((glow, reach)) => {
                let cast = once(glow).chain(&drawing).cloned().collect();
                (cast, grown(shadow_region, *reach))
            }
            None => (drawing.clone(), shadow_region),
        };
        out.push(layer(cast, region, p)?);
    }
    out.extend(glow.map(|(glow, _)| glow));
    let inner = effects.inner_shadow.as_ref();
    let over = match inner {
        Some(shadow) => {
            let e = shadow.effect;
            let scale = text_inner_shadow_scale(size_pt);
            let (dx, dy) = offset(emu_px(e.dist) * scale, degrees(e.dir));
            let blur = emu_px(e.blur_rad) * scale * INNER_SHADOW_BLUR_SHARE;
            // The outside of the silhouette blurred and moved against `@dir`,
            // kept only where the glyphs are: the shadow lies along the edge
            // `@dir` points to.
            let mut p = vec![
                Primitive::ComponentTransfer {
                    input: Input::SourceAlpha,
                    r: Transfer::Identity,
                    g: Transfer::Identity,
                    b: Transfer::Identity,
                    a: Transfer::Table(vec![1.0, 0.0]),
                },
                Primitive::GaussianBlur {
                    input: Input::Result(0),
                    std_dev_x: blur,
                    std_dev_y: blur,
                },
                Primitive::Offset {
                    input: Input::Result(1),
                    dx: -dx,
                    dy: -dy,
                },
            ];
            coloured(&mut p, Input::Result(2), shadow.color);
            let kept = Input::Result(p.len() - 1);
            p.push(Primitive::Composite {
                input: kept,
                input2: Input::SourceAlpha,
                op: CompositeOp::In,
            });
            Some(layer(drawing.clone(), shadow_region, p)?)
        }
        None => None,
    };
    out.extend(drawing);
    out.extend(over);
    Ok(out)
}
