//! A run's glow and shadows (`a:rPr/a:effectLst`): the glow and the outer
//! shadow layers under the run's drawing, the inner shadow a layer over it
//! (SlideGlance 1's `text/glow.rs` and `text/shadow.rs`).
//!
//! Each layer is the run's drawing again inside a group whose filter keeps
//! only the layer. A shadow's blur is the shape shadows' own share of its
//! radius ([`crate::effects`]), and its blur and offset are drawn smaller in
//! lines of smaller letters, those of an outer shadow otherwise than those of
//! an inner one ([`text_outer_shadow_px`], [`text_inner_shadow_scale`]). An
//! outer shadow is scaled and skewed about the box of its line before it is
//! blurred and moved.

use typecore_color::ResolvedColor;
use typecore_draw::{
    CompositeOp, DrawError, Filter, FilterSpace, Group, Input, Item, MorphologyOp, Primitive, Rect,
    Transfer,
};
use typecore_model::schema::a;
use typecore_text::applied::{Glow, OuterShadow, RunEffects};
use typecore_text::drawn::{DrawnLine, DrawnPiece};

use super::SINGLE_LINE_PITCH_EM;
use super::runs::PX_PER_PT;
use crate::effects::spec::alignment;
use crate::effects::{
    GlowSpread, INNER_SHADOW_BLUR_SHARE, OUTER_SHADOW_BLUR_SHARE, glow_spread, laid_about,
};
use crate::units::{degrees, emu_px, fraction};

/// What the effects of a run go by besides what it draws.
#[derive(Debug, Clone, Copy)]
pub(super) struct LitRun {
    /// The size of its letters, in points.
    pub size_pt: f64,
    /// What it draws in, in px: its advance, and an em and more over and under its baseline or the
    /// height of its line.
    pub cell: Rect,
    /// The box of its line, in px: across from the first of its words to the last, the spaces after
    /// them left out, and down from its top by the pitch of a single line of the largest letters on
    /// it, whatever the paragraph's own spacing is.
    pub line: Rect,
    /// How far the baseline lies under the top of that box, in points ([`rise_pt`]).
    pub rise_pt: f64,
}

impl LitRun {
    pub(super) fn of(line: &DrawnLine, piece: &DrawnPiece) -> Self {
        let em = piece.size_pt * PX_PER_PT;
        let rise_pt = rise_pt(line.size_pt, line.ascender_ratio);
        let top = line.baseline - rise_pt * PX_PER_PT;
        let pitch = SINGLE_LINE_PITCH_EM * line.size_pt * PX_PER_PT;
        let (left, right) = line.words;
        let over = top.min(line.baseline - 1.5 * em);
        let under = (top + pitch).max(line.baseline + 0.5 * em);
        Self {
            size_pt: piece.size_pt,
            cell: Rect::new(piece.x, over, piece.width.max(0.0), under - over),
            line: Rect::new(left, top, (right - left).max(0.0), pitch),
            rise_pt,
        }
    }

    /// All its glyphs may touch: its cell and an em beside it, for the letters that lean or reach out
    /// of their advance.
    fn ink(&self) -> Rect {
        grown(self.cell, self.size_pt * PX_PER_PT)
    }
}

/// How far the baseline of a line whose largest letters have `size_pt` and `ascender_ratio` of it over
/// the baseline lies under the top of a single line of them, in points: what is under it is a whole
/// number of points.
pub(super) fn rise_pt(size_pt: f64, ascender_ratio: f64) -> f64 {
    let under = size_pt * (SINGLE_LINE_PITCH_EM - ascender_ratio);
    SINGLE_LINE_PITCH_EM * size_pt - under.round()
}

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

/// The rise of the line, in points, whose outer shadows lie as far and are as soft as they state, the
/// power of the rise both grow with, and the part of either, in points, that no rise changes: a shadow
/// that states no more of it has none.
const OUTER_SHADOW_AS_STATED_PT: f64 = 72.0;
const OUTER_SHADOW_GROWTH: f64 = 0.7;
const OUTER_SHADOW_KEPT_PT: f64 = 0.4;

/// The offset or the blur, in px, that a run's outer shadow is drawn with in a line of `rise_pt`
/// ([`LitRun::rise_pt`]) where it states `stated_px`: nothing up to 0.4 pt, and past them 0.4 pt and the
/// rest times (`rise_pt` / 72 pt) ^ 0.7. The run's own size does not count.
///
/// Measured in PowerPoint 16.114's PDFs (`testing/powerpoint-probes/effects-and-words` of the builder,
/// `leaning-shadows`): shadows of 100 pt under letters of 23 sizes from 8 to 160 pt, alone and beside
/// larger ones of five other faces, and of 0.25 to 50 pt under 18 and 40 pt stood within 0.01 pt of it.
/// Shadows of `@blurRad` 8 pt on 20, 40, 80 and 160 pt had deviations of 1.1, 1.8, 2.9 and 4.4 pt, a
/// third of what it gives within the steps of the masks.
pub(super) fn text_outer_shadow_px(stated_px: f64, rise_pt: f64) -> f64 {
    let kept = OUTER_SHADOW_KEPT_PT * PX_PER_PT;
    let grown = stated_px - kept;
    if grown < 1e-9 {
        return 0.0;
    }
    kept + grown
        * libm::pow(
            rise_pt.max(0.0) / OUTER_SHADOW_AS_STATED_PT,
            OUTER_SHADOW_GROWTH,
        )
}

/// The rise of the line, in points, whose inner shadows lie as far and are as soft as they state.
const INNER_SHADOW_AS_STATED_PT: f64 = 108.0;

/// How much of its stated offset and blur a run's inner shadow is drawn with in a line of `rise_pt`
/// ([`LitRun::rise_pt`]): as much as it has of 108 pt.
///
/// PowerPoint 16.114's PDFs hold it as a picture of 300 pixels to the inch. Hard ones of 1.5 to 40 pt on
/// letters of 10 to 160 pt, alone and beside larger ones of three faces, reached that far in from the
/// edge to the pixel, in every direction, and `@blurRad` 8 pt had deviations of 0.24, 0.45, 0.95, 1.8 and
/// 3.7 pt on 10, 20, 40, 80 and 160 pt, a third of it. The inner shadow of a shape lay as far as it
/// states.
pub(super) fn text_inner_shadow_scale(rise_pt: f64) -> f64 {
    rise_pt.max(0.0) / INNER_SHADOW_AS_STATED_PT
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

/// `rect` and what it covers `(dx, dy)` further on.
fn swept(rect: Rect, (dx, dy): (f64, f64)) -> Rect {
    rect.union(Rect::new(rect.x + dx, rect.y + dy, rect.width, rect.height))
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

/// The outer shadow `stated` casts of `drawing` and of the run's `glow`, with how far past the cell that
/// reaches; `None` where its scale leaves nothing of them.
///
/// It is scaled and skewed first, about the point of the line's box `@algn` names, as a shape's is about
/// the shape's box; then it is blurred, by a radius the scale does not touch, and moved. PowerPoint
/// 16.114 kept that point in place for letters small and large, in the first line and in others, set at
/// the left, in the middle and at the right (`testing/powerpoint-probes/effects-and-words` of the
/// builder, `leaning-shadows`), turned all of it with the body whatever `@rotWithShape` states, and drew
/// nothing at `@sx` and `@sy` 0.
fn cast(
    drawing: &[Item],
    glow: Option<&(Item, f64)>,
    stated: &OuterShadow<'_>,
    at: &LitRun,
) -> Result<Option<Item>, DrawError> {
    let e: &a::OuterShadowEffect = stated.effect;
    let drawn = |length| text_outer_shadow_px(emu_px(length), at.rise_pt);
    let (dx, dy) = offset(drawn(e.dist), degrees(e.dir));
    let blur = drawn(e.blur_rad) * OUTER_SHADOW_BLUR_SHARE;
    let mut items: Vec<Item> = glow
        .map(|(glow, _)| glow)
        .into_iter()
        .chain(drawing)
        .cloned()
        .collect();
    let mut ink = grown(at.ink(), glow.map_or(0.0, |(_, reach)| *reach));
    let scale = (fraction(e.sx, 1.0), fraction(e.sy, 1.0));
    let skew = (degrees(e.kx), degrees(e.ky));
    if scale != (1.0, 1.0) || skew != (0.0, 0.0) {
        let algn = alignment(e.algn.as_ref());
        let map = laid_about((at.line, &algn), scale, skew, (0.0, 0.0));
        if map.inverse().is_none() {
            return Ok(None);
        }
        ink = map.covering(ink);
        let mut leaning = Group::new(items);
        leaning.transform = map;
        items = vec![Item::Group(leaning)];
    }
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
    coloured(&mut p, Input::Result(1), stated.color);
    let region = swept(grown(ink, 3.0 * blur), (dx, dy));
    Ok(Some(layer(items, region, p)?))
}

/// `drawing` (a run's highlight, its glyphs or its lines) with the glow and
/// shadows `effects` state round it, by where `at` says the run stands: the
/// outer shadow and the glow under it, the inner shadow over it.
///
/// The outer shadow is cast from the drawing over its glow, as a shape's is
/// from its face with the glow (PowerPoint 16.114, letters of 40 pt with a
/// glow of 5 pt). The region of a shadow holds what it is cast from, all its
/// blur reaches and the way it is moved.
pub(super) fn around(
    drawing: Vec<Item>,
    effects: &RunEffects<'_>,
    at: &LitRun,
) -> Result<Vec<Item>, DrawError> {
    if drawing.is_empty() {
        return Ok(drawing);
    }
    let glow = match &effects.glow {
        Some(stated) => Some(glowing(drawing.clone(), stated, at.size_pt, at.cell)?),
        None => None,
    };
    let mut out = Vec::new();
    if let Some(shadow) = &effects.outer_shadow {
        out.extend(cast(&drawing, glow.as_ref(), shadow, at)?);
    }
    out.extend(glow.map(|(glow, _)| glow));
    let inner = effects.inner_shadow.as_ref();
    let over = match inner {
        Some(shadow) => {
            let e = shadow.effect;
            let scale = text_inner_shadow_scale(at.rise_pt);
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
            let region = swept(grown(at.ink(), 3.0 * blur), (dx, dy));
            Some(layer(drawing.clone(), region, p)?)
        }
        None => None,
    };
    out.extend(drawing);
    out.extend(over);
    Ok(out)
}
