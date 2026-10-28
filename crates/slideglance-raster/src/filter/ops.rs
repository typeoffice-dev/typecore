//! The primitives that move, combine and reshape images: offset,
//! composite, blend, merge, morphology, displacement and tiling, on
//! premultiplied channels as Filter Effects 1 and Compositing 1 state them.

use slideglance_draw::{BlendMode, Channel, CompositeOp, FilterSpace, MorphologyOp};

use super::parallel;
use super::plane::{Plane, to_linear, to_srgb};
use super::pool::{self, Kept};
use super::roi::{Roi, TILE};

/// A move of `d` pixels along a side `side` pixels long, held within the side: a
/// move past it leaves nothing of the plane either way, and holding it keeps the
/// arithmetic on it from overflowing whatever move an untrusted filter states.
pub(crate) fn held(d: isize, side: usize) -> isize {
    let side = isize::try_from(side).unwrap_or(isize::MAX);
    d.clamp(-side, side)
}

/// `plane` moved by whole pixels; what moves in from past the edge is
/// transparent.
pub(crate) fn offset(plane: &Plane, dx: isize, dy: isize) -> Plane {
    let (dx, dy) = (held(dx, plane.width), held(dy, plane.height));
    let mut out = Plane::clear(plane.width, plane.height);
    let (w, h) = (plane.width as isize, plane.height as isize);
    // The columns of a row that a source pixel lands on, and where they come from.
    let (x0, x1) = ((dx.max(0)).min(w), (w + dx.min(0)).max(0));
    if x0 >= x1 {
        return out;
    }
    let (from, len) = ((x0 - dx) as usize, (x1 - x0) as usize);
    parallel::row_chunks(&mut out.px, plane.width, |first, rows| {
        for (k, row) in rows.chunks_exact_mut(plane.width).enumerate() {
            let sy = (first + k) as isize - dy;
            if sy < 0 || sy >= h {
                continue;
            }
            let src = sy as usize * plane.width + from;
            row[x0 as usize..x1 as usize].copy_from_slice(&plane.px[src..src + len]);
        }
    });
    out
}

/// `a` combined with `b` by `op` on the spans `spans` gives for each row of tiles;
/// past them a pixel is any finite value.
pub(crate) fn composite(
    a: &Plane,
    b: &Plane,
    op: CompositeOp,
    spans: &[Vec<(usize, usize)>],
) -> Plane {
    Plane {
        width: a.width,
        height: a.height,
        px: parallel::generate_in(a.px.len().min(b.px.len()), a.width, spans, |i| {
            composite_px(&a.px[i], &b.px[i], op)
        }),
    }
}

/// One pixel of [`composite`].
fn composite_px(a: &[f32; 4], b: &[f32; 4], op: CompositeOp) -> [f32; 4] {
    let (aa, ab) = (a[3], b[3]);
    let mix = |fa: f32, fb: f32| -> [f32; 4] {
        [
            a[0] * fa + b[0] * fb,
            a[1] * fa + b[1] * fb,
            a[2] * fa + b[2] * fb,
            a[3] * fa + b[3] * fb,
        ]
    };
    match op {
        CompositeOp::Over => mix(1.0, 1.0 - aa),
        CompositeOp::In => mix(ab, 0.0),
        CompositeOp::Out => mix(1.0 - ab, 0.0),
        CompositeOp::Atop => mix(ab, 1.0 - aa),
        CompositeOp::Xor => mix(1.0 - ab, 1.0 - aa),
        CompositeOp::Arithmetic { k1, k2, k3, k4 } => {
            let (k1, k2, k3, k4) = (k1 as f32, k2 as f32, k3 as f32, k4 as f32);
            let f = |i: usize| (k1 * a[i] * b[i] + k2 * a[i] + k3 * b[i] + k4).clamp(0.0, 1.0);
            let alpha = f(3);
            [f(0).min(alpha), f(1).min(alpha), f(2).min(alpha), alpha]
        }
    }
}

/// [`composite`] of `a` with a plane whose colour channels are all zero, given by
/// its alpha `b`, by in or out (`None` for another operator), on the spans `spans`
/// gives for each row of tiles: these weigh only `a`'s channels, by `b`'s alpha, as
/// `composite_px` weighs them.
pub(crate) fn composite_by_alpha(
    a: &Plane,
    b: &[f32],
    op: CompositeOp,
    spans: &[Vec<(usize, usize)>],
) -> Option<Plane> {
    let weight: fn(f32) -> f32 = match op {
        CompositeOp::In => |ab| ab,
        CompositeOp::Out => |ab| 1.0 - ab,
        _ => return None,
    };
    Some(Plane {
        width: a.width,
        height: a.height,
        px: parallel::generate_in(a.px.len().min(b.len()), a.width, spans, |i| {
            let fa = weight(b[i]);
            // The other plane's colour is zero and weighs nothing.
            a.px[i].map(|c| c * fa + 0.0)
        }),
    })
}

/// The alpha of [`composite`] of two planes whose colour channels are all zero,
/// each given by its alpha, for any operator but arithmetic (`None` for it): each
/// channel is weighed on its own, so the alpha is the composite's, computed as
/// `composite_px` computes it, and zero colour stays zero.
pub(crate) fn composite_alpha(
    a: &[f32],
    b: &[f32],
    op: CompositeOp,
    width: usize,
    spans: &[Vec<(usize, usize)>],
) -> Option<Vec<f32>> {
    let mix: fn(f32, f32) -> f32 = match op {
        CompositeOp::Over => |a, b| a * 1.0 + b * (1.0 - a),
        CompositeOp::In => |a, b| a * b + b * 0.0,
        CompositeOp::Out => |a, b| a * (1.0 - b) + b * 0.0,
        CompositeOp::Atop => |a, b| a * b + b * (1.0 - a),
        CompositeOp::Xor => |a, b| a * (1.0 - b) + b * (1.0 - a),
        CompositeOp::Arithmetic { .. } => return None,
    };
    Some(parallel::generate_in(
        a.len().min(b.len()),
        width,
        spans,
        |i| mix(a[i], b[i]),
    ))
}

/// `top` blended over `bottom` by `mode`: Compositing 1's source-over with the mode's
/// mixing function, on straight colours for the modes past the first five.
pub(crate) fn blend(top: &Plane, bottom: &Plane, mode: BlendMode) -> Plane {
    let px = parallel::zip_map(&top.px, &bottom.px, top.width, |s, b| {
        let (as_, ab) = (s[3], b[3]);
        let alpha = as_ + ab - as_ * ab;
        let channel = |i: usize, mixed: f32| -> f32 {
            s[i] * (1.0 - ab) + b[i] * (1.0 - as_) + as_ * ab * mixed
        };
        let out: [f32; 3] = match mode {
            BlendMode::Normal => [0, 1, 2].map(|i| s[i] + b[i] * (1.0 - as_)),
            BlendMode::Multiply => {
                [0, 1, 2].map(|i| s[i] * b[i] + s[i] * (1.0 - ab) + b[i] * (1.0 - as_))
            }
            BlendMode::Screen => [0, 1, 2].map(|i| s[i] + b[i] - s[i] * b[i]),
            BlendMode::Darken => [0, 1, 2]
                .map(|i| (s[i] * ab).min(b[i] * as_) + s[i] * (1.0 - ab) + b[i] * (1.0 - as_)),
            BlendMode::Lighten => [0, 1, 2]
                .map(|i| (s[i] * ab).max(b[i] * as_) + s[i] * (1.0 - ab) + b[i] * (1.0 - as_)),
            _ => {
                let cs = Plane::straight(*s);
                let cb = Plane::straight(*b);
                let mixed = mix(mode, [cb[0], cb[1], cb[2]], [cs[0], cs[1], cs[2]]);
                [0, 1, 2].map(|i| channel(i, mixed[i]))
            }
        };
        [
            out[0].clamp(0.0, alpha),
            out[1].clamp(0.0, alpha),
            out[2].clamp(0.0, alpha),
            alpha,
        ]
    });
    Plane {
        width: top.width,
        height: top.height,
        px,
    }
}

/// The colour `mode` mixes from a bottom colour `cb` and a top colour `cs`, both straight
/// (Compositing 1, 5.10 and 5.11); the first five modes are not asked here.
fn mix(mode: BlendMode, cb: [f32; 3], cs: [f32; 3]) -> [f32; 3] {
    let separable = |f: fn(f32, f32) -> f32| [f(cb[0], cs[0]), f(cb[1], cs[1]), f(cb[2], cs[2])];
    match mode {
        BlendMode::Overlay => separable(|b, s| hard_light(s, b)),
        BlendMode::HardLight => separable(hard_light),
        BlendMode::ColorDodge => separable(|b, s| {
            if b == 0.0 {
                0.0
            } else if s >= 1.0 {
                1.0
            } else {
                (b / (1.0 - s)).min(1.0)
            }
        }),
        BlendMode::ColorBurn => separable(|b, s| {
            if b >= 1.0 {
                1.0
            } else if s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - b) / s).min(1.0)
            }
        }),
        BlendMode::SoftLight => separable(|b, s| {
            if s <= 0.5 {
                b - (1.0 - 2.0 * s) * b * (1.0 - b)
            } else {
                let d = if b <= 0.25 {
                    ((16.0 * b - 12.0) * b + 4.0) * b
                } else {
                    b.sqrt()
                };
                b + (2.0 * s - 1.0) * (d - b)
            }
        }),
        BlendMode::Difference => separable(|b, s| (b - s).abs()),
        BlendMode::Exclusion => separable(|b, s| b + s - 2.0 * b * s),
        BlendMode::Hue => set_lum(set_sat(cs, sat(cb)), lum(cb)),
        BlendMode::Saturation => set_lum(set_sat(cb, sat(cs)), lum(cb)),
        BlendMode::Color => set_lum(cs, lum(cb)),
        BlendMode::Luminosity => set_lum(cb, lum(cs)),
        BlendMode::Normal
        | BlendMode::Multiply
        | BlendMode::Screen
        | BlendMode::Darken
        | BlendMode::Lighten => cs,
    }
}

/// Compositing 1's hard light of a bottom value `b` and a top value `s`.
fn hard_light(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        b * 2.0 * s
    } else {
        let s = 2.0 * s - 1.0;
        b + s - b * s
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut out = c;
    if n < 0.0 && l - n != 0.0 {
        out = out.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 && x - l != 0.0 {
        out = out.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    out
}

fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_color(c.map(|v| v + d))
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    if max <= min {
        return [0.0; 3];
    }
    c.map(|v| (v - min) * s / (max - min))
}

/// `plane` with each pixel moved by the channels of `map`'s pixel there as PowerPoint holds
/// the map ([`held_map`]), `(value - 0.5)` times `scale_x` and `scale_y` pixels, to the
/// nearest pixel; a pixel moved in from past the edge is transparent. `space` is the colour
/// space the map is read in.
pub(crate) fn displace(
    plane: &Plane,
    map: &Plane,
    scale_x: f32,
    scale_y: f32,
    channels: (Channel, Channel),
    space: FilterSpace,
) -> Plane {
    let (w, h) = (plane.width, plane.height);
    let mut out = Plane::clear(w, h);
    let pick = |p: [f32; 4], c: Channel| match c {
        Channel::R => p[0],
        Channel::G => p[1],
        Channel::B => p[2],
        Channel::A => p[3],
    };
    for y in 0..h {
        for x in 0..w {
            let m = held_map(map.px[y * w + x], space);
            let dx = (pick(m, channels.0) - 0.5) * scale_x;
            let dy = (pick(m, channels.1) - 0.5) * scale_y;
            // Finite and within the buffer's reach, so the casts saturate at worst.
            let sx = (x as f32 + dx).round() as isize;
            let sy = (y as f32 + dy).round() as isize;
            if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                out.px[y * w + x] = plane.px[sy as usize * w + sx as usize];
            }
        }
    }
    out
}

/// A map pixel (premultiplied, in `space`) as PowerPoint 16.114 holds and reads it, straight:
/// held as an 8-bit sRGB pixel, each channel's level times the alpha rounded to a level and
/// the alpha rounded to a level, divided back to the nearest level; read in linearRGB at the
/// level below its value in linear light. A displacement by floods of #C080 and #9080 at
/// opacities 0.15 to 0.85 in both colour spaces moved an edge as this predicts in 44 of 44
/// slides (`testing/powerpoint-probes/frames-and-pictures`, deck `svg-maps`): #C0 at 0.5 reads
/// 191 in sRGB and 132 in linearRGB, at 0.4 193 and 135, at 1 192 and 134. Fractal noise in
/// linearRGB read so moved stripes nearer PowerPoint's (60303 pixels over 32 levels of
/// 2639532) than at its own nearest levels (75816).
pub(crate) fn held_map(p: [f32; 4], space: FilterSpace) -> [f32; 4] {
    let s = Plane::straight(p);
    let a = s[3].clamp(0.0, 1.0);
    let alpha = (a * 255.0).round();
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    let read = |c: f32| {
        // The colour's own 8-bit level: f32 brings white back from linear light a hair
        // under 255, which the premultiplication would round down.
        let level = (match space {
            FilterSpace::Srgb => c,
            FilterSpace::LinearRgb => to_srgb(c),
        }
        .clamp(0.0, 1.0)
            * 255.0)
            .round();
        let straight = ((level * a).round() * 255.0 / alpha).round().min(255.0) / 255.0;
        match space {
            FilterSpace::Srgb => straight,
            // A hair over the level below, so a level f32 brings back a hair under it stays.
            FilterSpace::LinearRgb => (to_linear(straight) * 255.0 + 1e-3).floor() / 255.0,
        }
    };
    [read(s[0]), read(s[1]), read(s[2]), alpha / 255.0]
}

/// The pixels of `plane` inside `cell` (x0, y0, x1, y1 in its pixels) repeated across the
/// whole plane, the cell's origin a tile's.
pub(crate) fn tile(plane: &Plane, cell: (usize, usize, usize, usize)) -> Plane {
    let (w, h) = (plane.width, plane.height);
    let (x0, y0, x1, y1) = cell;
    let (cw, ch) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
    if cw == 0 || ch == 0 {
        return Plane::clear(w, h);
    }
    let mut out = Plane::clear(w, h);
    for y in 0..h {
        let sy = y0 + (y + ch - y0 % ch) % ch;
        for x in 0..w {
            let sx = x0 + (x + cw - x0 % cw) % cw;
            out.px[y * w + x] = plane.px[sy * w + sx];
        }
    }
    out
}

/// `layers` drawn one over another, the first at the bottom, each moved by its
/// whole pixels `(plane, dx, dy)` as [`offset`] moves it.
///
/// A layer is drawn row by row over the part of the row it covers: a pixel moved
/// in from past the edge is transparent, and over leaves what is below a
/// transparent pixel exactly as it is, so skipping it gives the pixels a moved
/// copy merged would.
pub(crate) fn merge(
    width: usize,
    height: usize,
    layers: &[(&Plane, isize, isize)],
    spans: &[Vec<(usize, usize)>],
) -> Plane {
    let mut out = Plane {
        width,
        height,
        px: pool::take(width * height),
    };
    let (w, h) = (width as isize, height as isize);
    parallel::row_chunks(&mut out.px, width, |first, rows| {
        for (k, row) in rows.chunks_exact_mut(width).enumerate() {
            for &(span0, span1) in &spans[(first + k) / TILE] {
                row[span0..span1].fill([0.0; 4]);
                for &(layer, dx, dy) in layers {
                    let (dx, dy) = (held(dx, width), held(dy, height));
                    let sy = (first + k) as isize - dy;
                    let (x0, x1) = (
                        dx.max(0).min(w).max(span0 as isize),
                        (w + dx.min(0)).max(0).min(span1 as isize),
                    );
                    if sy < 0 || sy >= h || x0 >= x1 {
                        continue;
                    }
                    let src = sy as usize * width + (x0 - dx) as usize;
                    let len = (x1 - x0) as usize;
                    let dst = &mut row[x0 as usize..x1 as usize];
                    for (below, top) in dst.iter_mut().zip(&layer.px[src..src + len]) {
                        *below = composite_px(top, below, CompositeOp::Over);
                    }
                }
            }
        }
    });
    out
}

/// The alpha of [`merge`] of layers whose colour channels are all zero, each
/// given by its alpha alone: over adds each channel on its own, so the alpha is
/// the merge's and the colour stays zero.
pub(crate) fn merge_alpha(
    width: usize,
    height: usize,
    layers: &[(&[f32], isize, isize)],
    spans: &[Vec<(usize, usize)>],
) -> Vec<f32> {
    let mut out = pool::take(width * height);
    let (w, h) = (width as isize, height as isize);
    parallel::row_chunks(&mut out, width, |first, rows| {
        for (k, row) in rows.chunks_exact_mut(width).enumerate() {
            for &(span0, span1) in &spans[(first + k) / TILE] {
                row[span0..span1].fill(0.0);
                for &(layer, dx, dy) in layers {
                    let (dx, dy) = (held(dx, width), held(dy, height));
                    let sy = (first + k) as isize - dy;
                    let (x0, x1) = (
                        dx.max(0).min(w).max(span0 as isize),
                        (w + dx.min(0)).max(0).min(span1 as isize),
                    );
                    if sy < 0 || sy >= h || x0 >= x1 {
                        continue;
                    }
                    let src = sy as usize * width + (x0 - dx) as usize;
                    let len = (x1 - x0) as usize;
                    let dst = &mut row[x0 as usize..x1 as usize];
                    for (below, top) in dst.iter_mut().zip(&layer[src..src + len]) {
                        // Over's alpha, as `composite_px` computes it.
                        *below = top * 1.0 + *below * (1.0 - top);
                    }
                }
            }
        }
    });
    out
}

/// `plane` grown or shrunk by `rx` and `ry` pixels: each channel the
/// largest or smallest within the window, pixels past the edge transparent;
/// computed on the tiles `roi` needs.
///
/// A needed span of a line is taken from as far before and after it as the
/// window reaches, cut to the line, so each pixel's window is the one the whole
/// line gives it; the largest and smallest of a set do not depend on how it is
/// read, so the pixels are the same however the plane is split.
/// A morphology's window, in pixels each side, of radii `radius_x` and `radius_y`
/// scaled by `sx` and `sy` in a `w` by `h` buffer: rounded, and capped at the
/// buffer's sides, as a wider window reaches nothing more; `None` when both are
/// zero, which leaves the input as it is.
pub(crate) fn morphology_window(
    (radius_x, radius_y): (f64, f64),
    (sx, sy): (f64, f64),
    (w, h): (usize, usize),
) -> Option<(usize, usize)> {
    let (rx, ry) = ((radius_x * sx).round(), (radius_y * sy).round());
    if rx <= 0.0 && ry <= 0.0 {
        return None;
    }
    let cap = |r: f64, side: usize| r.clamp(0.0, side as f64) as usize;
    Some((cap(rx, w), cap(ry, h)))
}

pub(crate) fn morphology(
    plane: &Plane,
    op: MorphologyOp,
    window: (usize, usize),
    roi: &Roi,
) -> Plane {
    let (w, h) = (plane.width, plane.height);
    Plane {
        width: w,
        height: h,
        px: extremes(&plane.px, w, h, op, window, roi),
    }
}

/// The alpha of a plane whose colour channels are all zero, `width` by `height`,
/// through [`morphology`]: the extreme of zeros is zero, so the alpha alone is
/// the plane's.
pub(crate) fn morphology_alpha(
    alpha: &[f32],
    (width, height): (usize, usize),
    op: MorphologyOp,
    window: (usize, usize),
    roi: &Roi,
) -> Vec<f32> {
    extremes(alpha, width, height, op, window, roi)
}

/// `src`, `width` by `height`, through the window of `rx` columns and then `ry`
/// rows on each side, on the tiles `roi` needs; past them a pixel is any finite
/// value.
fn extremes<L: Extreme>(
    src: &[L],
    width: usize,
    height: usize,
    op: MorphologyOp,
    (rx, ry): (usize, usize),
    roi: &Roi,
) -> Vec<L> {
    // A tile whose window reaches only tiles of one value inside the plane is that
    // value: the extreme of a set of one value is it. Those tiles are filled, and the
    // windows slide over the rest.
    let level = levels(src, width, height, &roi.grown(rx, ry));
    let (cols, rows) = roi.grid();
    let (gx, gy) = (rx.div_ceil(TILE), ry.div_ceil(TILE));
    let mut filled: Vec<Option<L>> = vec![None; cols * rows];
    for ty in 0..rows {
        for tx in 0..cols {
            if !roi.has(tx, ty) {
                continue;
            }
            // The window of a tile's pixels reaches gx tiles across and gy down, and the
            // plane past its sides is transparent, which an edge tile's window reads.
            let (x0, y0) = (tx.checked_sub(gx), ty.checked_sub(gy));
            let (x1, y1) = (tx + gx + 1, ty + gy + 1);
            let (Some(x0), Some(y0)) = (x0, y0) else {
                continue;
            };
            if x1 > cols || y1 > rows || (x1 == cols && !width.is_multiple_of(TILE) && rx > 0) {
                continue;
            }
            if y1 == rows && !height.is_multiple_of(TILE) && ry > 0 {
                continue;
            }
            let first = level[y0 * cols + x0];
            let same =
                first.is_some() && (y0..y1).all(|y| (x0..x1).all(|x| level[y * cols + x] == first));
            if same {
                filled[ty * cols + tx] = first;
            }
        }
    }
    let skip: Vec<bool> = filled.iter().map(Option::is_some).collect();
    let roi = &roi.without(&skip);
    // The columns' windows read the rows' result as far above and below.
    let spans = roi.grown(0, ry).spans();
    let mut out: Vec<L> = pool::take(src.len());
    parallel::row_chunks(&mut out, width, |first, rows| {
        let mut window = Window::default();
        let mut line = Vec::with_capacity(width);
        for (r, row) in rows.chunks_exact_mut(width).enumerate() {
            let y = first + r;
            let original = &src[y * width..(y + 1) * width];
            for &(x0, x1) in &spans[y / TILE] {
                if rx == 0 {
                    row[x0..x1].copy_from_slice(&original[x0..x1]);
                    continue;
                }
                let (s0, s1) = (x0.saturating_sub(rx), (x1 + rx).min(width));
                line.clear();
                line.extend_from_slice(&original[s0..s1]);
                window.run(&mut line, 1, rx, op);
                row[x0..x1].copy_from_slice(&line[x0 - s0..x1 - s0]);
            }
        }
    });
    if ry > 0 {
        parallel::down_bands(&mut out, width, height, &roi.runs(), ry, |line, bw| {
            Window::default().run(line, bw, ry, op);
        });
    }
    parallel::row_chunks(&mut out, width, |first, rows| {
        for (r, row) in rows.chunks_exact_mut(width).enumerate() {
            let ty = (first + r) / TILE;
            for (tx, value) in filled[ty * cols..(ty + 1) * cols].iter().enumerate() {
                if let Some(v) = value {
                    row[tx * TILE..((tx + 1) * TILE).min(width)].fill(*v);
                }
            }
        }
    });
    out
}

/// For each tile of `roi` in `src`, `width` by `height`, its one value when every
/// pixel of it holds the same; `None` for a tile of several values or not in `roi`.
fn levels<L: Extreme>(src: &[L], width: usize, height: usize, roi: &Roi) -> Vec<Option<L>> {
    let (cols, rows) = roi.grid();
    let mut level: Vec<Vec<Option<L>>> = vec![Vec::new(); rows];
    parallel::each(&mut level, width * TILE, |ty, row| {
        *row = (0..cols)
            .map(|tx| {
                if !roi.has(tx, ty) {
                    return None;
                }
                let (x0, x1) = (tx * TILE, ((tx + 1) * TILE).min(width));
                let first = src[ty * TILE * width + x0];
                let same = (ty * TILE..((ty + 1) * TILE).min(height)).all(|y| {
                    src[y * width + x0..y * width + x1]
                        .iter()
                        .all(|p| *p == first)
                });
                same.then_some(first)
            })
            .collect();
    });
    level.concat()
}

/// A pixel's channels as a window's extreme takes them: each channel on its own.
trait Extreme: Kept + Sync + PartialEq {
    const ZERO: Self;
    fn pick(a: Self, b: Self, op: MorphologyOp) -> Self;
}

impl Extreme for [f32; 4] {
    const ZERO: Self = [0.0; 4];
    fn pick(a: Self, b: Self, op: MorphologyOp) -> Self {
        match op {
            MorphologyOp::Erode => [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].min(b[2]),
                a[3].min(b[3]),
            ],
            MorphologyOp::Dilate => [
                a[0].max(b[0]),
                a[1].max(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ],
        }
    }
}

impl Extreme for f32 {
    const ZERO: Self = 0.0;
    fn pick(a: Self, b: Self, op: MorphologyOp) -> Self {
        match op {
            MorphologyOp::Erode => a.min(b),
            MorphologyOp::Dilate => a.max(b),
        }
    }
}

/// The buffers of van Herk and Gil and Werman's running extreme: the line
/// padded with transparent pixels, cut into blocks as wide as the window,
/// and the extreme of each block from its start and from its end, so any
/// window is the extreme of one block's tail and the next one's head. The
/// largest and smallest of a set are the same in any order, so this gives
/// the pixels the window read pixel by pixel gives.
struct Window<L> {
    padded: Vec<L>,
    head: Vec<L>,
    tail: Vec<L>,
}

impl<L> Default for Window<L> {
    fn default() -> Self {
        Self {
            padded: Vec::new(),
            head: Vec::new(),
            tail: Vec::new(),
        }
    }
}

impl<L: Extreme> Window<L> {
    /// Each of the `bw` lines interleaved in `line` (pixel `i` of line `c` at
    /// `i * bw + c`) replaced by the extreme within `r` pixels on either side.
    fn run(&mut self, line: &mut [L], bw: usize, r: usize, op: MorphologyOp) {
        let n = line.len() / bw;
        let k = 2 * r + 1;
        // Pixels past the line are transparent; padded out to whole blocks.
        let len = (n + 2 * r).div_ceil(k) * k;
        for v in [&mut self.padded, &mut self.head, &mut self.tail] {
            v.clear();
            v.resize(len * bw, L::ZERO);
        }
        self.padded[r * bw..(r + n) * bw].copy_from_slice(line);
        let pick = |out: &mut [L], a: &[L], b: &[L]| {
            for ((o, a), b) in out.iter_mut().zip(a).zip(b) {
                *o = L::pick(*a, *b, op);
            }
        };
        let padded = &self.padded;
        for (block, head) in self.head.chunks_exact_mut(k * bw).enumerate() {
            let src = &padded[block * k * bw..(block + 1) * k * bw];
            head[..bw].copy_from_slice(&src[..bw]);
            for i in 1..k {
                let (done, rest) = head.split_at_mut(i * bw);
                pick(
                    &mut rest[..bw],
                    &done[(i - 1) * bw..],
                    &src[i * bw..(i + 1) * bw],
                );
            }
        }
        for (block, tail) in self.tail.chunks_exact_mut(k * bw).enumerate() {
            let src = &padded[block * k * bw..(block + 1) * k * bw];
            tail[(k - 1) * bw..].copy_from_slice(&src[(k - 1) * bw..]);
            for i in (0..k - 1).rev() {
                let (rest, done) = tail.split_at_mut((i + 1) * bw);
                pick(&mut rest[i * bw..], &done[..bw], &src[i * bw..(i + 1) * bw]);
            }
        }
        // Pixel i's window is padded[i ..= i + 2r].
        for i in 0..n {
            pick(
                &mut line[i * bw..(i + 1) * bw],
                &self.tail[i * bw..(i + 1) * bw],
                &self.head[(i + k - 1) * bw..(i + k) * bw],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::roi::Roi;
    use super::*;

    /// [`composite`] on every pixel.
    fn composite_all(a: &Plane, b: &Plane, op: CompositeOp) -> Plane {
        composite(a, b, op, &Roi::all(a.width, a.height).spans())
    }

    fn one(p: [f32; 4]) -> Plane {
        Plane::filled(1, 1, p)
    }

    /// A plane of reproducible values from 0 to 1, large enough to be split among threads.
    fn noisy(width: usize, height: usize) -> Plane {
        let mut state = 0x2545_f491_u32;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 8) as f32 / (1u32 << 24) as f32
        };
        let px = (0..width * height)
            .map(|_| [next(), next(), next(), next()])
            .collect();
        Plane { width, height, px }
    }

    #[test]
    fn tiles_of_one_value_are_filled_as_their_windows_give() {
        // A silhouette: opaque inside, transparent outside, noisy along its edge, on
        // planes whose sides are and are not whole tiles, and one opaque up to the
        // plane's sides, past which a window reads transparency; every pixel against
        // the window read pixel by pixel.
        for (w, h, margin) in [(256usize, 192usize, 60), (301, 263, 60), (301, 263, 0)] {
            let mut plane = Plane::clear(w, h);
            for y in 0..h {
                for x in 0..w {
                    let (inside, edge) = if margin == 0 {
                        // Opaque to every side but a noisy patch in the middle.
                        let patch = (100..140).contains(&x) && (100..140).contains(&y);
                        (!patch, patch)
                    } else {
                        (
                            (margin + 10..w - margin).contains(&x)
                                && (margin + 6..h - margin).contains(&y),
                            (margin..w - margin + 10).contains(&x)
                                && (margin - 4..h - margin + 10).contains(&y),
                        )
                    };
                    let a = if inside {
                        1.0
                    } else if edge {
                        ((x * 7 + y * 13) % 10) as f32 / 10.0
                    } else {
                        0.0
                    };
                    plane.px[y * w + x] = [0.0, 0.0, 0.0, a];
                }
            }
            let alpha: Vec<f32> = plane.px.iter().map(|p| p[3]).collect();
            for op in [MorphologyOp::Erode, MorphologyOp::Dilate] {
                for (rx, ry) in [(3, 0), (0, 9), (11, 2), (23, 23), (70, 5)] {
                    let pick = |a: f32, b: f32| match op {
                        MorphologyOp::Erode => a.min(b),
                        MorphologyOp::Dilate => a.max(b),
                    };
                    let at = |v: &[f32], x: isize, y: isize| {
                        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
                            0.0
                        } else {
                            v[y as usize * w + x as usize]
                        }
                    };
                    let mut rows = alpha.clone();
                    for y in 0..h as isize {
                        for x in 0..w as isize {
                            let mut v = at(&alpha, x, y);
                            for d in -(rx as isize)..=rx as isize {
                                v = pick(v, at(&alpha, x + d, y));
                            }
                            rows[y as usize * w + x as usize] = v;
                        }
                    }
                    let mut want = rows.clone();
                    for y in 0..h as isize {
                        for x in 0..w as isize {
                            let mut v = at(&rows, x, y);
                            for d in -(ry as isize)..=ry as isize {
                                v = pick(v, at(&rows, x, y + d));
                            }
                            want[y as usize * w + x as usize] = v;
                        }
                    }
                    let got = morphology_alpha(&alpha, (w, h), op, (rx, ry), &Roi::all(w, h));
                    assert!(got == want, "{w}x{h} {margin} {op:?} {rx} {ry}");
                }
            }
        }
    }

    #[test]
    fn morphology_is_the_extreme_of_every_window() {
        let plane = noisy(301, 263);
        for op in [MorphologyOp::Erode, MorphologyOp::Dilate] {
            for (rx, ry) in [(1, 0), (0, 2), (3, 5), (40, 1), (400, 300)] {
                let out = morphology(&plane, op, (rx, ry), &Roi::all(301, 263));
                // Each pixel the extreme over the rectangle around it read pixel by pixel,
                // transparent past the edges (rows first, then columns, as both axes are
                // separable for the largest and the smallest).
                let at = |x: isize, y: isize| -> [f32; 4] {
                    if x < 0 || y < 0 || x >= 301 || y >= 263 {
                        [0.0; 4]
                    } else {
                        plane.px[y as usize * 301 + x as usize]
                    }
                };
                for (x, y) in [(0, 0), (150, 131), (300, 262), (7, 250), (299, 3)] {
                    let mut want = at(x, y);
                    for dy in -(ry as isize)..=ry as isize {
                        for dx in -(rx as isize)..=rx as isize {
                            let p = at(x + dx, y + dy);
                            for c in 0..4 {
                                want[c] = match op {
                                    MorphologyOp::Erode => want[c].min(p[c]),
                                    MorphologyOp::Dilate => want[c].max(p[c]),
                                };
                            }
                        }
                    }
                    assert_eq!(
                        out.px[y as usize * 301 + x as usize],
                        want,
                        "{op:?} {rx} {ry} at {x},{y}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_move_of_any_size_leaves_the_plane_or_moves_within_it() {
        let plane = noisy(40, 30);
        let empty = Plane::clear(40, 30);
        let spans = Roi::all(40, 30).spans();
        for (dx, dy) in [
            (isize::MAX, 0),
            (isize::MIN, 0),
            (0, isize::MAX),
            (0, isize::MIN),
            (isize::MIN, isize::MAX),
        ] {
            assert!(offset(&plane, dx, dy) == empty, "{dx} {dy}");
            assert!(
                merge(40, 30, &[(&plane, dx, dy)], &spans) == empty,
                "{dx} {dy}"
            );
            let alpha: Vec<f32> = plane.px.iter().map(|p| p[3]).collect();
            let merged = merge_alpha(40, 30, &[(&alpha, dx, dy)], &spans);
            assert!(merged.iter().all(|a| *a == 0.0), "{dx} {dy}");
        }
    }

    #[test]
    fn an_offset_moves_every_row() {
        let plane = noisy(500, 300);
        for (dx, dy) in [(0, 0), (7, -3), (-499, 12), (600, 0), (-2, 299)] {
            let out = offset(&plane, dx, dy);
            for y in 0..300isize {
                for x in 0..500isize {
                    let (sx, sy) = (x - dx, y - dy);
                    let want = if (0..500).contains(&sx) && (0..300).contains(&sy) {
                        plane.px[(sy * 500 + sx) as usize]
                    } else {
                        [0.0; 4]
                    };
                    assert_eq!(out.px[(y * 500 + x) as usize], want, "{dx} {dy} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn a_merge_is_each_layer_over_the_ones_below() {
        let layers = [noisy(400, 250), noisy(400, 250), noisy(400, 250)];
        let refs: Vec<(&Plane, isize, isize)> = layers.iter().map(|l| (l, 0, 0)).collect();
        let mut want = Plane::clear(400, 250);
        for layer in &layers {
            want = composite_all(layer, &want, CompositeOp::Over);
        }
        assert_eq!(merge(400, 250, &refs, &Roi::all(400, 250).spans()), want);
    }

    #[test]
    fn a_merge_of_moved_layers_is_the_merge_of_their_offsets() {
        let layers = [noisy(300, 170), noisy(300, 170), noisy(300, 170)];
        for (dx, dy) in [(0, 0), (7, -3), (-12, 25), (400, 0), (0, -170)] {
            let moved: Vec<(&Plane, isize, isize)> = layers
                .iter()
                .enumerate()
                .map(|(k, l)| (l, dx * k as isize, dy - k as isize))
                .collect();
            let offsets: Vec<Plane> = moved.iter().map(|(l, x, y)| offset(l, *x, *y)).collect();
            let mut want = Plane::clear(300, 170);
            for layer in &offsets {
                want = composite_all(layer, &want, CompositeOp::Over);
            }
            assert!(
                merge(300, 170, &moved, &Roi::all(300, 170).spans()) == want,
                "{dx} {dy}"
            );
        }
    }

    #[test]
    fn composite_operators_follow_porter_duff() {
        let red = one([0.5, 0.0, 0.0, 0.5]);
        let blue = one([0.0, 0.0, 1.0, 1.0]);
        assert_eq!(
            composite_all(&red, &blue, CompositeOp::Over).px[0],
            [0.5, 0.0, 0.5, 1.0]
        );
        assert_eq!(
            composite_all(&red, &blue, CompositeOp::In).px[0],
            [0.5, 0.0, 0.0, 0.5]
        );
        assert_eq!(composite_all(&red, &blue, CompositeOp::Out).px[0], [0.0; 4]);
        let sum = CompositeOp::Arithmetic {
            k1: 0.0,
            k2: 1.0,
            k3: 1.0,
            k4: 0.0,
        };
        assert_eq!(composite_all(&red, &blue, sum).px[0], [0.5, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn a_merge_draws_the_last_input_on_top() {
        let red = one([1.0, 0.0, 0.0, 1.0]);
        let blue = one([0.0, 0.0, 1.0, 1.0]);
        assert_eq!(
            merge(
                1,
                1,
                &[(&red, 0, 0), (&blue, 0, 0)],
                &Roi::all(1, 1).spans()
            )
            .px[0],
            [0.0, 0.0, 1.0, 1.0]
        );
    }

    #[test]
    fn a_multiply_of_white_keeps_the_other_colour() {
        let white = one([1.0; 4]);
        let grey = one([0.5, 0.5, 0.5, 1.0]);
        assert_eq!(
            blend(&white, &grey, BlendMode::Multiply).px[0],
            [0.5, 0.5, 0.5, 1.0]
        );
        assert_eq!(
            blend(&white, &grey, BlendMode::Darken).px[0],
            [0.5, 0.5, 0.5, 1.0]
        );
    }

    #[test]
    fn the_modes_past_the_first_five_mix_straight_colours() {
        let top = one([0.25, 0.75, 0.5, 1.0]);
        let bottom = one([0.5, 0.5, 0.5, 1.0]);
        assert_eq!(
            blend(&top, &bottom, BlendMode::Difference).px[0],
            [0.25, 0.25, 0.0, 1.0]
        );
        // Overlay on a mid grey bottom is the hard light of the bottom over the top.
        let overlay = blend(&top, &bottom, BlendMode::Overlay).px[0];
        assert!((overlay[0] - 0.25).abs() < 1e-6 && (overlay[1] - 0.75).abs() < 1e-6);
        // Luminosity keeps the bottom's grey hue at the top's luminosity.
        let l = blend(&top, &bottom, BlendMode::Luminosity).px[0];
        assert!((l[0] - l[1]).abs() < 1e-6 && (l[1] - l[2]).abs() < 1e-6);
        assert!((l[0] - (0.3 * 0.25 + 0.59 * 0.75 + 0.11 * 0.5)).abs() < 1e-6);
    }

    #[test]
    fn a_displacement_reads_the_maps_straight_channels() {
        let mut plane = Plane::clear(4, 1);
        plane.px[3] = [1.0; 4];
        // Red 1.0 moves by half the scale: x 1 reads x 3 at a scale of 4.
        let map = Plane::filled(4, 1, [0.5, 0.25, 0.0, 0.5]);
        let moved = displace(
            &plane,
            &map,
            4.0,
            0.0,
            (Channel::R, Channel::G),
            FilterSpace::Srgb,
        );
        assert_eq!(moved.px[1], [1.0; 4]);
        assert_eq!(moved.px[3], [0.0; 4]);
    }

    #[test]
    fn a_displacement_moves_by_the_map_at_8_bit_levels() {
        // Red 0.5271 (#C0 in linear light) is 134 of 255, 0.5255: at a scale of 19 it moves
        // 0.48 pixels, which rounds to none, where 0.5271 moves 0.51.
        let mut plane = Plane::clear(4, 1);
        plane.px[1] = [1.0; 4];
        let map = Plane::filled(4, 1, [0.5271, 0.5, 0.5, 1.0]);
        let moved = displace(
            &plane,
            &map,
            19.0,
            0.0,
            (Channel::R, Channel::G),
            FilterSpace::Srgb,
        );
        assert_eq!(moved.px[1], [1.0; 4]);
        assert_eq!(moved.px[0], [0.0; 4]);
    }

    /// The red level PowerPoint reads from a flood of red #C0 at `opacity`, computed and
    /// read in `space`.
    fn read_red(opacity: f32, space: FilterSpace) -> f32 {
        let c = match space {
            FilterSpace::Srgb => 192.0 / 255.0,
            FilterSpace::LinearRgb => to_linear(192.0 / 255.0),
        };
        held_map([c * opacity, 0.0, 0.0, opacity], space)[0] * 255.0
    }

    #[test]
    fn a_map_is_held_as_8_bit_srgb_premultiplied() {
        for (opacity, srgb, linear) in [
            (0.5, 191.0, 132.0),
            (0.4, 193.0, 135.0),
            (1.0, 192.0, 134.0),
        ] {
            let s = read_red(opacity, FilterSpace::Srgb);
            let l = read_red(opacity, FilterSpace::LinearRgb);
            assert!((s - srgb).abs() < 1e-3, "{opacity}: {s}");
            assert!((l - linear).abs() < 1e-3, "{opacity}: {l}");
        }
        // White at half opacity reads white in linear light too.
        let white = held_map([0.5, 0.5, 0.5, 0.5], FilterSpace::LinearRgb);
        assert_eq!(white[0], 1.0);
    }

    #[test]
    fn a_tile_repeats_its_cell_from_the_cells_origin() {
        let mut plane = Plane::clear(6, 1);
        plane.px[2] = [1.0; 4];
        let tiled = tile(&plane, (2, 0, 4, 1));
        let lit: Vec<usize> = (0..6).filter(|&x| tiled.px[x][3] > 0.0).collect();
        assert_eq!(lit, [0, 2, 4]);
    }

    #[test]
    fn morphology_on_some_tiles_or_by_the_alpha_matches_the_whole_plane() {
        let (w, h) = (300, 230);
        let mut bare = noisy(w, h);
        for p in &mut bare.px {
            *p = [0.0, 0.0, 0.0, p[3]];
        }
        let mut roi = Roi::none(w, h);
        roi.set(2, 1);
        roi.set(4, 3);
        for op in [MorphologyOp::Erode, MorphologyOp::Dilate] {
            for window in [(3, 0), (0, 70), (11, 9), (65, 130)] {
                let whole = morphology(&bare, op, window, &Roi::all(w, h));
                let some = morphology(&bare, op, window, &roi);
                let alphas: Vec<f32> = bare.px.iter().map(|p| p[3]).collect();
                let alpha = morphology_alpha(&alphas, (w, h), op, window, &roi);
                for (ty, tx) in [(1, 2), (3, 4)] {
                    for y in ty * TILE..((ty + 1) * TILE).min(h) {
                        for x in tx * TILE..((tx + 1) * TILE).min(w) {
                            let i = y * w + x;
                            assert_eq!(some.px[i], whole.px[i], "{window:?} {x},{y}");
                            assert_eq!(alpha[i], whole.px[i][3], "{window:?} {x},{y}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_dilate_grows_a_dot_into_its_window_and_an_erode_removes_it() {
        let mut plane = Plane::clear(5, 5);
        plane.px[12] = [1.0; 4];
        let grown = morphology(&plane, MorphologyOp::Dilate, (1, 1), &Roi::all(5, 5));
        assert_eq!(grown.px.iter().filter(|p| p[3] > 0.0).count(), 9);
        let shrunk = morphology(&plane, MorphologyOp::Erode, (1, 0), &Roi::all(5, 5));
        assert!(shrunk.px.iter().all(|p| p[3] == 0.0));
    }

    #[test]
    fn an_offset_moves_by_whole_pixels_and_clears_behind() {
        let mut plane = Plane::clear(3, 1);
        plane.px[0] = [1.0; 4];
        let moved = offset(&plane, 2, 0);
        assert_eq!(moved.px[2], [1.0; 4]);
        assert_eq!(moved.px[0], [0.0; 4]);
    }
}
