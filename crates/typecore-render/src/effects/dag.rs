//! An `a:effectDag` as filter primitives (SlideGlance 1's `DagWriter`).
//!
//! What each child yields was read from PowerPoint 16.113.4's export of
//! `SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx` slides 32 to 36: a `tree`
//! container hands each child the result of the one before and yields the
//! last; a `sib` container hands every child the container's input and
//! yields their results laid over each other in source order. A shadow or a
//! glow yields itself alone, so a graph of a glow and a shadow drew neither
//! the shape nor its fill (slide 35), and a `tree` of an `alphaOutset` and a
//! shadow drew the shadow alone (slide 36), cast by the element's own
//! silhouette rather than the grown one, so a shadow or a glow is drawn from
//! the element whatever it is handed. `alphaOutset` yields the input over its
//! silhouette grown by `@rad` (slide 32), the growth black
//! (`testing/powerpoint-probes/alpha-outset`), `relOff` the input moved
//! by a share of the box (slide 33), and `blend` the container's result
//! composited onto the input (slide 34). The transform effect is drawn on
//! the element's group ([`transforms`]) and passes its input on here.

use std::collections::BTreeMap;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, CompositeOp, Input, MorphologyOp, Primitive, Transfer};

use super::chain::{ChainCx, blend_mode, fill_image};
use super::graph::{Graph, round_2, round_4};
use super::spec::{Container, DagEffect, TransformEffect};
use super::{
    ALPHA_OUTSET_REACH, ALPHA_SHARE_BLUR, INNER_SHADOW_BLUR_SHARE, OUTER_SHADOW_BLUR_SHARE,
    SHAPE_GLOW, SOFT_EDGE_BLUR_SHARE, SOFT_EDGE_ERODE_SHARE, glow_spread,
};
use crate::error::RenderError;

/// The writer of one graph for an element `w` by `h` px.
pub struct DagWriter {
    pub graph: Graph,
    w: f64,
    h: f64,
    /// How opaque the element is painted.
    opacity: f64,
    /// The result of each named container, for `a:effect @ref`.
    named: BTreeMap<String, Input>,
    /// Each `a:fill` effect's painted fill, by the effect's address: painted
    /// before the graph is walked, since a picture or a gradient needs the
    /// display list.
    fills: BTreeMap<usize, Input>,
}

impl DagWriter {
    pub fn new((w, h): (f64, f64), opacity: f64) -> Self {
        Self {
            graph: Graph::default(),
            w,
            h,
            opacity,
            named: BTreeMap::new(),
            fills: BTreeMap::new(),
        }
    }

    /// Paints every `a:fill` effect `container` holds, nested ones included.
    fn paint_fills(
        &mut self,
        container: &Container,
        cx: &mut ChainCx<'_>,
    ) -> Result<(), RenderError> {
        for effect in &container.effects {
            match effect {
                DagEffect::Fill(Some(fill)) => {
                    if let Some((image, _)) = fill_image(&mut self.graph, fill, cx)? {
                        self.fills
                            .insert(std::ptr::from_ref(effect) as usize, image);
                    }
                }
                DagEffect::Container(nested)
                | DagEffect::Blend(_, nested)
                | DagEffect::AlphaModulate(nested) => self.paint_fills(nested, cx)?,
                _ => {}
            }
        }
        Ok(())
    }

    /// The result of `container` given `input`.
    pub fn container(&mut self, container: &Container, input: Input) -> Input {
        let out = if container.tree {
            let mut current = input;
            for effect in &container.effects {
                current = self.effect(effect, current);
            }
            current
        } else {
            let results: Vec<Input> = container
                .effects
                .iter()
                .map(|effect| self.effect(effect, input))
                .collect();
            match results.as_slice() {
                [] => input,
                [one] => *one,
                _ => self.graph.merge(results),
            }
        };
        if let Some(name) = &container.name {
            self.named.insert(name.clone(), out);
        }
        out
    }

    fn effect(&mut self, effect: &DagEffect, input: Input) -> Input {
        match effect {
            DagEffect::Container(nested) => self.container(nested, input),
            DagEffect::Reference(name) => self.named.get(name).copied().unwrap_or(input),
            DagEffect::Blend(mode, container) => {
                let top = self.container(container, input);
                self.graph.push(Primitive::Blend {
                    input: top,
                    input2: input,
                    mode: blend_mode(*mode),
                })
            }
            DagEffect::RelativeOffset(tx, ty) => {
                self.graph
                    .offset(input, round_2(tx * self.w), round_2(ty * self.h))
            }
            DagEffect::AlphaOutset(r) => {
                let r = *r;
                if r == 0.0 {
                    return input;
                }
                if r < 0.0 {
                    // A negative outset cuts the silhouette in, keeping the
                    // element's own colour: nothing is drawn under it.
                    let reach = round_2(r.abs() * ALPHA_OUTSET_REACH);
                    return self.graph.push(Primitive::Morphology {
                        input,
                        op: MorphologyOp::Erode,
                        radius_x: reach,
                        radius_y: reach,
                    });
                }
                // A disc, not a square: the corners of the grown silhouette
                // are round, as PowerPoint draws them. The growth is black:
                // PowerPoint 16.114 for Mac shows a blue rectangle and ellipse
                // and a red to green gradient grown in black on screen, and its
                // PDF stores the grown pixels black under the grown soft mask
                // (`testing/powerpoint-probes/alpha-outset`).
                let grown = self
                    .graph
                    .round_dilation(input, round_2(r * ALPHA_OUTSET_REACH));
                let black = self.graph.alpha_of(grown);
                self.graph.composite(input, black, CompositeOp::Over)
            }
            DagEffect::OuterShadow(sh) => {
                let dir = sh.direction.to_radians();
                self.graph.coloured_alpha(
                    Input::SourceGraphic,
                    sh.blur * OUTER_SHADOW_BLUR_SHARE,
                    (sh.distance * libm::cos(dir), sh.distance * libm::sin(dir)),
                    sh.color,
                )
            }
            DagEffect::PresetShadow(ps) => {
                let dir = ps.direction.to_radians();
                self.graph.coloured_alpha(
                    Input::SourceGraphic,
                    0.0,
                    (ps.distance * libm::cos(dir), ps.distance * libm::sin(dir)),
                    ps.color,
                )
            }
            DagEffect::Glow(radius, color) => {
                let (grow, soften) = glow_spread(*radius, SHAPE_GLOW);
                let a = self.graph.alpha_of(Input::SourceGraphic);
                let grown = self.graph.round_dilation(a, grow);
                self.graph.coloured_alpha(grown, soften, (0.0, 0.0), *color)
            }
            DagEffect::InnerShadow(ish) => {
                let dir = ish.direction.to_radians();
                let inverse = self.graph.alpha_map(input, Transfer::Table(vec![1.0, 0.0]));
                let shadow = self.graph.coloured_alpha(
                    inverse,
                    ish.blur * INNER_SHADOW_BLUR_SHARE,
                    (
                        -ish.distance * libm::cos(dir),
                        -ish.distance * libm::sin(dir),
                    ),
                    ish.color,
                );
                let clipped = self.graph.composite(shadow, input, CompositeOp::In);
                self.graph.composite(clipped, input, CompositeOp::Over)
            }
            DagEffect::SoftEdge(r) => {
                let reach = round_2(r * SOFT_EDGE_ERODE_SHARE);
                // What the effects before it make of the element is taken wherever it is painted.
                let silhouette = match input {
                    Input::SourceGraphic => self.graph.silhouette(input, self.opacity),
                    _ => self.graph.painted(input),
                };
                let eroded = self.graph.push(Primitive::Morphology {
                    input: silhouette,
                    op: MorphologyOp::Erode,
                    radius_x: reach,
                    radius_y: reach,
                });
                let blurred = self.graph.blur(eroded, round_2(r * SOFT_EDGE_BLUR_SHARE));
                self.graph.composite(input, blurred, CompositeOp::In)
            }
            DagEffect::Blur(r) => self.graph.blur(input, round_2(r * ALPHA_SHARE_BLUR)),
            DagEffect::AlphaModulate(container) => {
                let mask = self.container(container, input);
                self.graph.composite(input, mask, CompositeOp::In)
            }
            DagEffect::AlphaModulateFixed(amount) => self.graph.alpha_map(
                input,
                Transfer::Linear {
                    slope: round_4(amount.max(0.0)),
                    intercept: 0.0,
                },
            ),
            DagEffect::AlphaCeiling => {
                let mut table = vec![1.0; 10];
                table[0] = 0.0;
                self.graph.alpha_map(input, Transfer::Discrete(table))
            }
            DagEffect::AlphaFloor => {
                let mut table = vec![0.0; 10];
                table[9] = 1.0;
                self.graph.alpha_map(input, Transfer::Discrete(table))
            }
            DagEffect::AlphaInverse => self.graph.alpha_map(input, Transfer::Table(vec![1.0, 0.0])),
            DagEffect::AlphaBiLevel(threshold) => {
                let t = threshold.clamp(0.0, 1.0);
                // 100 steps: a step's value is whether its alpha reaches the
                // threshold.
                let table = (0..100)
                    .map(|i| if f64::from(i) / 100.0 >= t { 1.0 } else { 0.0 })
                    .collect();
                self.graph.alpha_map(input, Transfer::Discrete(table))
            }
            DagEffect::AlphaReplace(alpha) => self.graph.alpha_map(
                input,
                Transfer::Discrete(vec![0.0, round_4(alpha.clamp(0.0, 1.0))]),
            ),
            // The element's own shape in the fill, whatever the effect is
            // handed: PowerPoint 16.114 for Mac drew a blue rectangle whose
            // graph is a fill red, or a `tree` of an outer shadow and then a fill
            // red, as the same red rectangle, and one whose fill paints nothing
            // as nothing (`testing/powerpoint-probes/unprobed-rows`, `effects`
            // slides 7 to 13).
            DagEffect::Fill(_) => match self.fills.get(&(std::ptr::from_ref(effect) as usize)) {
                Some(&image) => self
                    .graph
                    .composite(image, Input::SourceAlpha, CompositeOp::In),
                None => self.graph.flood(ResolvedColor::new(Rgb::new(0, 0, 0), 0.0)),
            },
            DagEffect::Transform(_) | DagEffect::PassThrough => input,
        }
    }
}

/// The primitives an `a:effectDag` draws for an element `w` by `h` px; empty
/// when the graph draws the element unchanged (one that holds only
/// transforms, which ride on the group).
pub fn dag_primitives(
    dag: &Container,
    cx: &mut ChainCx<'_>,
) -> Result<Vec<Primitive>, RenderError> {
    let mut writer = DagWriter::new(cx.size, cx.opacity);
    writer.paint_fills(dag, cx)?;
    let out = writer.container(dag, Input::SourceGraphic);
    if writer.graph.primitives.is_empty() && out == Input::SourceGraphic {
        return Ok(Vec::new());
    }
    // A graph whose result is a result already written ends the filter on
    // it; one that passes the source on unchanged ends on an identity.
    writer.graph.merge(vec![out]);
    Ok(writer.graph.primitives)
}

/// The `a:xfrm` effects a graph states, in source order, containers walked
/// depth first.
fn collect(container: &Container, out: &mut Vec<TransformEffect>) {
    for effect in &container.effects {
        match effect {
            DagEffect::Transform(t) => out.push(*t),
            DagEffect::Container(nested) => collect(nested, out),
            _ => {}
        }
    }
}

/// The map a graph's `a:xfrm` effects move the element by, each after the one
/// before it. One effect scales each axis by its own factor and adds the other
/// axis, unscaled, by the tangent of its skew, then moves: `(x, y)` lands at
/// `(sx x + tan(kx) y + tx, tan(ky) x + sy y + ty)`. PowerPoint 16.113.4 for
/// Mac drew a 200 by 100 px box under `sx` 80 %, `sy` 60 %, `kx` 20°, `ky`
/// -10° with its corners 160 px across and 35.3 px up, and 36.4 px across and
/// 60 px down from the first (the feature document's `effects/transform`).
pub fn transforms(dag: &Container) -> Affine {
    let mut list = Vec::new();
    collect(dag, &mut list);
    let mut at = Affine::IDENTITY;
    for t in list {
        let (sx, sy) = t.scale;
        let (kx, ky) = (
            libm::tan(t.skew.0.to_radians()),
            libm::tan(t.skew.1.to_radians()),
        );
        at = at.then(Affine::new([sx, ky, kx, sy, t.translate.0, t.translate.1]));
    }
    at
}
