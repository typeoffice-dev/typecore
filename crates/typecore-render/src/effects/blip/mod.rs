//! A blip's colour effects (`a:grayscl`, `a:biLevel`, `a:blur`, `a:lum`,
//! `a:duotone`, `a:clrChange`, `a:clrRepl`, `a:hsl`, `a:tint`, the alpha
//! family, `a:alphaMod`, `a:fillOverlay`) as one filter over the picture
//! (SlideGlance 1's `blip_effects.rs`).
//!
//! The stages run in the order of OOXML's image colour stack as TypeSlides
//! 1 ran them, each reading the one before; an absent stage is skipped. The
//! filter works in sRGB. It is laid on a group around the picture alone,
//! apart from the element's own effects, so the two chains stay independent.
//!
//! A colour change is keyed on the picture's own pixels before it is drawn
//! ([`crate::pixels::colour_changed`]) where the picture decodes and the
//! change is the first colour stage of the chain; where it is not, the
//! filter keys it on the drawn pixels.

pub mod spec;

use typecore_color::ResolvedColor;
use typecore_draw::{
    ColorMatrix, CompositeOp, DisplayList, Filter, FilterSpace, Group, Input, Item, Opacity,
    Primitive, Rect, Transfer,
};

use super::chain::ChainCx;
use super::dag::DagWriter;
use super::graph::{Graph, round_3};
use super::items_bbox;
use super::overlay::fill_overlay;
use super::spec::{Container, DagEffect};
use crate::error::RenderError;
use crate::fill::Notes;
pub use spec::BlipEffects;

/// The share of its own width and height an `a:alphaMod` container of
/// relative offsets leaves the picture's top left uncovered by, whatever the
/// offsets state. Measured in PowerPoint 16.113.4 on a 200 px picture and a
/// 100 px one (`SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx` slides 37, 59 and
/// 64 to 70): offsets of (25, 25), (25, 0), (0, 25), (25, -25), (25, 10),
/// (-25, 0), (50, 50) and (0, 0) percent all kept the picture's lower right
/// three quarters and drew nothing of the rest.
const ALPHA_MOD_COPY_SHARE: f64 = 0.25;

/// The deviation of the soft edge an offset copy's alpha has, as a share of
/// one source pixel. PowerPoint 16.113.4 draws what an `a:alphaMod`
/// container holds from the picture's own pixel grid and resamples it to the
/// page, so the copy's edge is not a step: across a 200 px picture drawn
/// from 16, 64 and 128 px sources (`effects.pptx` slides 56, 37 and 57) the
/// alpha ran from 0 to 1 over one source pixel, centred on the copy's edge,
/// and a Gaussian of 0.31 source pixel follows that edge to within 0.05.
const RESAMPLED_EDGE_SHARE: f64 = 0.31;

/// How steeply a pixel's distance from `a:clrFrom` turns into the keyed
/// mask's alpha: a pixel a few levels off still keeps.
const CLR_CHANGE_STEEPNESS: f64 = 20.0;

/// Rec. 709 luma weights: what a pixel's luminance is measured with.
const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// True when `container` holds nothing but relative offsets and trees of
/// them.
fn only_relative_offsets(container: &Container) -> bool {
    container.tree
        && container.effects.iter().all(|effect| match effect {
            DagEffect::RelativeOffset(..) => true,
            DagEffect::Container(nested) => only_relative_offsets(nested),
            _ => false,
        })
}

/// A discrete step table for `a:biLevel`: SlideGlance 1's 16 steps, each
/// one where its level reaches the threshold.
fn threshold_table(threshold: f64) -> Vec<f64> {
    const STEPS: u32 = 16;
    (0..STEPS)
        .map(|i| {
            if f64::from(i) / f64::from(STEPS) < threshold {
                0.0
            } else {
                1.0
            }
        })
        .collect()
}

/// A colour's channels from 0 to 1, rounded to thousandths.
fn rgb_norm(color: &ResolvedColor) -> (f64, f64, f64) {
    let c = |v: u8| round_3(f64::from(v) / 255.0);
    (c(color.rgb.r), c(color.rgb.g), c(color.rgb.b))
}

/// The RGB of `hue` degrees at full saturation and half lightness.
fn hue_color(hue: f64) -> [f64; 3] {
    let h = hue.rem_euclid(360.0) / 60.0;
    let x = 1.0 - ((h % 2.0) - 1.0).abs();
    match h {
        h if h < 1.0 => [1.0, x, 0.0],
        h if h < 2.0 => [x, 1.0, 0.0],
        h if h < 3.0 => [0.0, 1.0, x],
        h if h < 4.0 => [0.0, x, 1.0],
        h if h < 5.0 => [x, 0.0, 1.0],
        _ => [1.0, 0.0, x],
    }
}

/// `a:tint`'s colour matrix: `(1 - amt) I + amt (c wT)` on the colour
/// channels, alpha untouched, `w` the luma weights and `c` the hue's colour.
/// The standard says only "towards/away from `hue` by `amt`": at the full
/// amount black stays black and white becomes the hue, at none the picture
/// is as it was, and a negative amount extrapolates away.
fn tint_matrix(hue: f64, amount: f64) -> [f64; 20] {
    let c = hue_color(hue);
    let mut m = [0.0; 20];
    for (row, c_row) in c.iter().enumerate() {
        for (column, w_column) in LUMA.iter().enumerate() {
            let identity = if row == column { 1.0 } else { 0.0 };
            m[row * 5 + column] = round_3((1.0 - amount) * identity + amount * c_row * w_column);
        }
    }
    m[18] = 1.0;
    m
}

/// The same transfer on the three colour channels, alpha untouched.
fn colour_transfer(g: &mut Graph, input: Input, f: Transfer) -> Input {
    g.push(Primitive::ComponentTransfer {
        input,
        r: f.clone(),
        g: f.clone(),
        b: f,
        a: Transfer::Identity,
    })
}

/// The `a:feFuncA` carrying whichever of the alpha transforms are set.
///
/// `alphaBiLevel` puts every alpha below its threshold at zero and every
/// alpha at or above it at full; `alphaCeiling` lifts every non-zero alpha
/// to full; `alphaFloor` drops every alpha below full to zero; `alphaInv`
/// subtracts the alpha from full; `alphaRepl` replaces it outright. A later
/// one overrides an earlier one, in the order `CT_Blip` lists them. An 8-bit
/// channel is what "greater than zero" and "less than 100%" are measured
/// on, so a slope of 255 is the exact step at that precision.
fn alpha_transfer(eff: &BlipEffects) -> Option<Transfer> {
    let linear = |slope: f64, intercept: f64| Transfer::Linear { slope, intercept };
    let mut func = None;
    if let Some(threshold) = eff.alpha_bi_level {
        func = Some(linear(255.0, round_3(-255.0 * threshold)));
    }
    if eff.alpha_ceiling {
        func = Some(linear(255.0, 0.0));
    }
    if eff.alpha_floor {
        func = Some(linear(255.0, -254.0));
    }
    if eff.alpha_inverse {
        func = Some(linear(-1.0, 1.0));
    }
    if let Some(alpha) = eff.alpha_replace {
        func = Some(linear(0.0, round_3(alpha.clamp(0.0, 1.0))));
    }
    func
}

/// Where a blip filter is drawn: the picture's box, and how large one of
/// its source pixels is drawn (`None` for a tiled picture or a size the
/// header does not give), which softens an `a:alphaMod` copy's edge.
pub struct BlipCx<'l> {
    pub chain: ChainCx<'l>,
    pub source_pixel: Option<(f64, f64)>,
}

/// The primitives of `eff`'s filter over a picture; empty when the chain
/// draws nothing.
pub fn blip_primitives(
    eff: &BlipEffects,
    cx: &mut BlipCx<'_>,
) -> Result<Vec<Primitive>, RenderError> {
    let (w, h) = cx.chain.size;
    let mut dag = DagWriter::new((w, h), cx.chain.opacity);
    let mut last = Input::SourceGraphic;
    let grey = |g: &mut Graph, input: Input| {
        g.push(Primitive::ColorMatrix {
            input,
            matrix: ColorMatrix::Saturate(0.0),
        })
    };
    let g = &mut dag.graph;
    if eff.grayscale {
        last = grey(g, last);
    }
    if let Some(threshold) = eff.bi_level {
        if !eff.grayscale {
            last = grey(g, last);
        }
        last = colour_transfer(g, last, Transfer::Discrete(threshold_table(threshold)));
    }
    if let Some(radius) = eff.blur {
        last = g.blur(last, radius / 2.0);
    }
    if let Some((brightness, contrast)) = eff.lum {
        last = colour_transfer(
            g,
            last,
            Transfer::Linear {
                slope: round_3(1.0 + contrast),
                intercept: round_3(brightness - contrast / 2.0),
            },
        );
    }
    if let Some((first, second)) = &eff.duotone {
        if !eff.grayscale && eff.bi_level.is_none() {
            last = grey(g, last);
        }
        let (r1, g1, b1) = rgb_norm(first);
        let (r2, g2, b2) = rgb_norm(second);
        last = g.push(Primitive::ComponentTransfer {
            input: last,
            r: Transfer::Table(vec![r1, r2]),
            g: Transfer::Table(vec![g1, g2]),
            b: Transfer::Table(vec![b1, b2]),
            a: Transfer::Identity,
        });
    }
    if let Some(change) = &eff.clr_change {
        last = clr_change(g, last, &change.from, &change.to);
    }
    // `a:clrRepl`: "all effect colors are changed to a fixed color; alpha
    // values are unaffected". A flood painted through the running result's
    // own alpha is exactly that.
    if let Some(color) = &eff.clr_replace {
        let flood = g.flood(*color);
        last = g.composite(flood, last, CompositeOp::In);
    }
    // `a:hsl`: a hue turn, then a saturation offset, then a luminance offset.
    // `@sat` and `@lum` are offsets, so `0` leaves the channel where it
    // stands and `1.0` doubles the saturation or lifts every channel to full.
    if let Some((hue, saturation, luminance)) = eff.hsl {
        if hue != 0.0 {
            last = g.push(Primitive::ColorMatrix {
                input: last,
                matrix: ColorMatrix::HueRotate(round_3(hue)),
            });
        }
        if saturation != 0.0 {
            last = g.push(Primitive::ColorMatrix {
                input: last,
                matrix: ColorMatrix::Saturate(round_3((1.0 + saturation).max(0.0))),
            });
        }
        if luminance != 0.0 {
            last = colour_transfer(
                g,
                last,
                Transfer::Linear {
                    slope: 1.0,
                    intercept: round_3(luminance),
                },
            );
        }
    }
    if let Some((hue, amount)) = eff.tint.filter(|(_, amount)| *amount != 0.0) {
        last = g.push(Primitive::ColorMatrix {
            input: last,
            matrix: ColorMatrix::Matrix(Box::new(tint_matrix(hue, amount))),
        });
    }
    if let Some(alpha) = alpha_transfer(eff) {
        last = g.alpha_map(last, alpha);
    }
    // `a:alphaMod` scales the alpha by the alpha of what its `a:cont` draws
    // from the picture: a `relOff` of a quarter left the picture only where
    // it overlapped its moved copy (`effects.pptx` slide 37).
    if let Some(container) = &eff.alpha_modulate {
        let moved;
        let container = if only_relative_offsets(container) {
            moved = Container {
                tree: true,
                name: None,
                effects: vec![DagEffect::RelativeOffset(
                    ALPHA_MOD_COPY_SHARE,
                    ALPHA_MOD_COPY_SHARE,
                )],
            };
            &moved
        } else {
            container
        };
        let mut mask = dag.container(container, last);
        if let Some((px, py)) = cx.source_pixel.filter(|(x, y)| *x > 0.0 && *y > 0.0) {
            mask = dag.graph.push(Primitive::GaussianBlur {
                input: mask,
                std_dev_x: round_3(px * RESAMPLED_EDGE_SHARE),
                std_dev_y: round_3(py * RESAMPLED_EDGE_SHARE),
            });
        }
        last = dag.graph.composite(last, mask, CompositeOp::In);
    }
    // `a:fillOverlay`: one more fill painted over the picture, combined by
    // the blend mode, by the rules a shape's overlay follows.
    if let Some(overlay) = &eff.fill_overlay
        && let Some(result) = fill_overlay(&mut dag.graph, overlay, last, &mut cx.chain)?
    {
        last = result;
    }
    // Every stage ends on a primitive of its own, so the last primitive is
    // the chain's result, which a filter's output is.
    let _ = last;
    Ok(dag.graph.primitives)
}

/// `a:clrChange` keyed on the drawn pixels: the mask is opaque wherever a
/// pixel differs from `from` and clear where it matches, its alpha the sum
/// of the channels' absolute differences steepened so a pixel a few levels
/// off still keeps. Each difference is taken twice, once each way, because
/// a colour matrix clamps at zero, and the two masks are laid over each
/// other. Summing the channels without the absolute value matched any
/// colour as bright as `from`: a red key cleared the blue and the yellow
/// quadrants of `effects.pptx` slide 38 too. Where the mask drops the
/// picture, `to` is painted at its own alpha: cyan at 100 % and at 50 %
/// replaced a red quadrant opaque and half-transparent in PowerPoint
/// 16.113.4 (slides 38 and 39), and at 0 % cleared it (slide 40).
fn clr_change(g: &mut Graph, last: Input, from: &ResolvedColor, to: &ResolvedColor) -> Input {
    let (rf, gf, bf) = rgb_norm(from);
    let s = CLR_CHANGE_STEEPNESS;
    let matrix = |sign: f64, offsets: [f64; 3]| {
        let mut m = [0.0; 20];
        for (i, offset) in offsets.iter().enumerate() {
            m[i * 5 + i] = sign;
            m[i * 5 + 4] = round_3(*offset);
        }
        m[19] = 1.0;
        m
    };
    let mask_of = |g: &mut Graph, input: Input| {
        let mut m = [0.0; 20];
        m[15] = s;
        m[16] = s;
        m[17] = s;
        g.push(Primitive::ColorMatrix {
            input,
            matrix: ColorMatrix::Matrix(Box::new(m)),
        })
    };
    let over = g.push(Primitive::ColorMatrix {
        input: last,
        matrix: ColorMatrix::Matrix(Box::new(matrix(1.0, [-rf, -gf, -bf]))),
    });
    let over_mask = mask_of(g, over);
    let under = g.push(Primitive::ColorMatrix {
        input: last,
        matrix: ColorMatrix::Matrix(Box::new(matrix(-1.0, [rf, gf, bf]))),
    });
    let under_mask = mask_of(g, under);
    let mask = g.merge(vec![over_mask, under_mask]);
    let keep = g.composite(last, mask, CompositeOp::In);
    if to.alpha <= 0.0 {
        return keep;
    }
    let matched = g.alpha_map(mask, Transfer::Table(vec![1.0, 0.0]));
    let hit = g.composite(matched, last, CompositeOp::In);
    let flood = g.flood(*to);
    let painted = g.composite(flood, hit, CompositeOp::In);
    g.merge(vec![keep, painted])
}

/// `items` (a picture in its box `size`) with `eff`'s filter and the
/// picture's `alpha`: a group carrying both, the filter in sRGB over the
/// items' box grown by a tenth each side (SVG's default region, which
/// SlideGlance 1 drew with). The items alone when there is nothing to do.
pub fn filtered(
    items: Vec<Item>,
    eff: Option<&BlipEffects>,
    alpha: f64,
    size: (f64, f64),
    source_pixel: Option<(f64, f64)>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let primitives = match eff {
        Some(eff) if !items.is_empty() => {
            let mut cx = BlipCx {
                chain: ChainCx {
                    size,
                    outline: None,
                    to_page: None,
                    under: false,
                    opacity: 1.0,
                    list,
                    notes,
                },
                source_pixel,
            };
            blip_primitives(eff, &mut cx)?
        }
        _ => Vec::new(),
    };
    let region = items_bbox(&items).map(|b| {
        Rect::new(
            b.x - b.width * 0.1,
            b.y - b.height * 0.1,
            b.width * 1.2,
            b.height * 1.2,
        )
    });
    let filter = match region {
        Some(region) if !primitives.is_empty() && region.has_area() => {
            Some(Filter::new(region, primitives)?.with_space(FilterSpace::Srgb))
        }
        _ => None,
    };
    if filter.is_none() && alpha >= 1.0 {
        return Ok(items);
    }
    let mut group = Group::new(items);
    group.filter = filter.map(Box::new);
    group.opacity = Opacity::new(alpha.clamp(0.0, 1.0))?;
    Ok(vec![Item::Group(group)])
}

#[cfg(test)]
mod tests;
