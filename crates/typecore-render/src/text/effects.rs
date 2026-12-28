//! A run's glow and shadows (`a:rPr/a:effectLst`): the glow and the outer
//! shadow layers under the run's drawing, the inner shadow a layer over it
//! (SlideGlance 1's `text/glow.rs` and `text/shadow.rs`).
//!
//! Each layer is the run's drawing again inside a group whose filter keeps
//! only the layer. A shadow's blur is the shape shadows' own share of its
//! radius ([`crate::effects`]), and its blur and offset are drawn smaller on
//! smaller letters ([`text_shadow_scale`]).

use std::iter::once;

use typecore_color::ResolvedColor;
use typecore_draw::{
    CompositeOp, DrawError, Filter, FilterSpace, Group, Input, Item, MorphologyOp, Primitive, Rect,
    Transfer,
};
use typecore_text::applied::{Glow, RunEffects};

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

/// The size, in points, of the letters whose shadow lies as far and is as soft as it states.
const SHADOW_AS_STATED_PT: f64 = 90.0;

/// How much of its stated offset and blur a run's outer shadow is drawn with on letters of `size_pt`. In
/// PowerPoint 16.114's PDFs hard shadows stood at 0.37, 0.39, 0.67 and 0.73 of their distance on letters
/// of 12, 14, 40 and 48 pt, and blurred ones at 0.44 and 0.67 of it on 18 and 40 pt with their blur
/// smaller by the same: the root of the size over 90 pt.
pub(crate) fn text_shadow_scale(size_pt: f64) -> f64 {
    libm::sqrt(size_pt.max(1.0) / SHADOW_AS_STATED_PT)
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
        let scale = text_shadow_scale(size_pt);
        let (dx, dy) = offset(emu_px(e.dist) * scale, degrees(e.dir));
        let blur = emu_px(e.blur_rad) * scale * OUTER_SHADOW_BLUR_SHARE;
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
            let (dx, dy) = offset(emu_px(e.dist), degrees(e.dir));
            let blur = emu_px(e.blur_rad) * INNER_SHADOW_BLUR_SHARE;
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
