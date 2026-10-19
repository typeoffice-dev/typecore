//! The primitives that move, combine and reshape images: offset,
//! composite, blend, merge, morphology, displacement and tiling, on
//! premultiplied channels as Filter Effects 1 and Compositing 1 state them.

use slideglance_draw::{BlendMode, Channel, CompositeOp, FilterSpace, MorphologyOp};

use super::plane::{Plane, to_linear, to_srgb};

/// `plane` moved by whole pixels; what moves in from past the edge is
/// transparent.
pub(crate) fn offset(plane: &Plane, dx: isize, dy: isize) -> Plane {
    let mut out = Plane::clear(plane.width, plane.height);
    let (w, h) = (plane.width as isize, plane.height as isize);
    for y in 0..h {
        let sy = y - dy;
        if sy < 0 || sy >= h {
            continue;
        }
        for x in 0..w {
            let sx = x - dx;
            if sx < 0 || sx >= w {
                continue;
            }
            out.px[(y * w + x) as usize] = plane.px[(sy * w + sx) as usize];
        }
    }
    out
}

/// `a` combined with `b` by `op`.
pub(crate) fn composite(a: &Plane, b: &Plane, op: CompositeOp) -> Plane {
    let px = a
        .px
        .iter()
        .zip(&b.px)
        .map(|(a, b)| {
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
                    let f =
                        |i: usize| (k1 * a[i] * b[i] + k2 * a[i] + k3 * b[i] + k4).clamp(0.0, 1.0);
                    let alpha = f(3);
                    [f(0).min(alpha), f(1).min(alpha), f(2).min(alpha), alpha]
                }
            }
        })
        .collect();
    Plane {
        width: a.width,
        height: a.height,
        px,
    }
}

/// `top` blended over `bottom` by `mode`: Compositing 1's source-over with the mode's
/// mixing function, on straight colours for the modes past the first five.
pub(crate) fn blend(top: &Plane, bottom: &Plane, mode: BlendMode) -> Plane {
    let px = top
        .px
        .iter()
        .zip(&bottom.px)
        .map(|(s, b)| {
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
        })
        .collect();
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

/// `layers` drawn one over another, the first at the bottom.
pub(crate) fn merge(width: usize, height: usize, layers: &[&Plane]) -> Plane {
    let mut out = Plane::clear(width, height);
    for layer in layers {
        out = composite(layer, &out, CompositeOp::Over);
    }
    out
}

/// `plane` grown or shrunk by `rx` and `ry` pixels: each channel the
/// largest or smallest within the window, pixels past the edge transparent.
pub(crate) fn morphology(plane: &Plane, op: MorphologyOp, rx: usize, ry: usize) -> Plane {
    let pick = |a: f32, b: f32| match op {
        MorphologyOp::Erode => a.min(b),
        MorphologyOp::Dilate => a.max(b),
    };
    let (w, h) = (plane.width, plane.height);
    let window = |line: &[[f32; 4]], r: usize| -> Vec<[f32; 4]> {
        let n = line.len();
        (0..n)
            .map(|i| {
                let mut acc = line[i];
                for k in 1..=r {
                    let before = i.checked_sub(k).map_or([0.0; 4], |j| line[j]);
                    let after = line.get(i + k).copied().unwrap_or([0.0; 4]);
                    for c in 0..4 {
                        acc[c] = pick(pick(acc[c], before[c]), after[c]);
                    }
                }
                acc
            })
            .collect()
    };
    let mut out = plane.clone();
    if rx > 0 {
        for y in 0..h {
            let row = window(&out.px[y * w..(y + 1) * w], rx);
            out.px[y * w..(y + 1) * w].copy_from_slice(&row);
        }
    }
    if ry > 0 {
        for x in 0..w {
            let column: Vec<[f32; 4]> = (0..h).map(|y| out.px[y * w + x]).collect();
            for (y, p) in window(&column, ry).into_iter().enumerate() {
                out.px[y * w + x] = p;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(p: [f32; 4]) -> Plane {
        Plane::filled(1, 1, p)
    }

    #[test]
    fn composite_operators_follow_porter_duff() {
        let red = one([0.5, 0.0, 0.0, 0.5]);
        let blue = one([0.0, 0.0, 1.0, 1.0]);
        assert_eq!(
            composite(&red, &blue, CompositeOp::Over).px[0],
            [0.5, 0.0, 0.5, 1.0]
        );
        assert_eq!(
            composite(&red, &blue, CompositeOp::In).px[0],
            [0.5, 0.0, 0.0, 0.5]
        );
        assert_eq!(composite(&red, &blue, CompositeOp::Out).px[0], [0.0; 4]);
        let sum = CompositeOp::Arithmetic {
            k1: 0.0,
            k2: 1.0,
            k3: 1.0,
            k4: 0.0,
        };
        assert_eq!(composite(&red, &blue, sum).px[0], [0.5, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn a_merge_draws_the_last_input_on_top() {
        let red = one([1.0, 0.0, 0.0, 1.0]);
        let blue = one([0.0, 0.0, 1.0, 1.0]);
        assert_eq!(merge(1, 1, &[&red, &blue]).px[0], [0.0, 0.0, 1.0, 1.0]);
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
    fn a_dilate_grows_a_dot_into_its_window_and_an_erode_removes_it() {
        let mut plane = Plane::clear(5, 5);
        plane.px[12] = [1.0; 4];
        let grown = morphology(&plane, MorphologyOp::Dilate, 1, 1);
        assert_eq!(grown.px.iter().filter(|p| p[3] > 0.0).count(), 9);
        let shrunk = morphology(&plane, MorphologyOp::Erode, 1, 0);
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
