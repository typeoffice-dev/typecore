//! A decoded component's samples brought up to the frame's full size, and the components
//! turned into RGB: libjpeg's default upsampling (`jdsample.c`, the triangle filter for
//! halved widths and heights, replication otherwise) and its fixed-point colour conversion
//! (`jdcolor.c`).

/// One component's samples: `width` by `height`, rows of `stride`.
pub(super) struct Plane {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) stride: usize,
    pub(super) samples: Vec<u16>,
}

impl Plane {
    fn at(&self, x: usize, y: usize) -> i64 {
        i64::from(self.samples[y * self.stride + x])
    }
}

/// `plane` upsampled by `h` across and `v` down (the frame's largest factors over the
/// component's), cut to `width` by `height`: by the triangle filter where `fancy` allows it,
/// by replication otherwise. `None` for factors libjpeg does not upsample by (not whole
/// multiples).
pub(super) fn upsample(
    plane: &Plane,
    (h, v): (usize, usize),
    width: usize,
    height: usize,
    fancy: bool,
) -> Option<Vec<u16>> {
    let (w, ht) = (plane.width, plane.height);
    let mut out = vec![0u16; width * height];
    let row_of = |y: usize| y.min(ht - 1);
    let put = |out: &mut Vec<u16>, x: usize, y: usize, value: i64| {
        if x < width && y < height {
            // Every value is a weighted mean of samples, within their range.
            out[y * width + x] = u16::try_from(value).unwrap_or(u16::MAX);
        }
    };
    match (h, v) {
        (1, 1) => {
            for y in 0..height {
                for x in 0..width {
                    put(&mut out, x, y, plane.at(x.min(w - 1), row_of(y)));
                }
            }
        }
        (2, 1) if fancy && w > 2 => {
            for y in 0..height.min(ht) {
                for x in 0..w {
                    let here = plane.at(x, y) * 3;
                    let left = if x == 0 {
                        None
                    } else {
                        Some(plane.at(x - 1, y))
                    };
                    let right = if x + 1 == w {
                        None
                    } else {
                        Some(plane.at(x + 1, y))
                    };
                    let a = left.map_or(plane.at(x, y), |l| (here + l + 1) >> 2);
                    let b = right.map_or(plane.at(x, y), |r| (here + r + 2) >> 2);
                    put(&mut out, 2 * x, y, a);
                    put(&mut out, 2 * x + 1, y, b);
                }
            }
        }
        (1, 2) if fancy => {
            for y in 0..ht {
                let above = y.saturating_sub(1);
                let below = row_of(y + 1);
                for x in 0..width.min(w) {
                    let here = plane.at(x, y) * 3;
                    put(&mut out, x, 2 * y, (here + plane.at(x, above) + 1) >> 2);
                    put(&mut out, x, 2 * y + 1, (here + plane.at(x, below) + 2) >> 2);
                }
            }
        }
        (2, 2) if fancy && w > 2 => {
            for y in 0..ht {
                for (dy, other) in [(0, y.saturating_sub(1)), (1, row_of(y + 1))] {
                    let sum = |x: usize| plane.at(x, y) * 3 + plane.at(x, other);
                    let oy = 2 * y + dy;
                    for x in 0..w {
                        let this = sum(x);
                        let first = if x == 0 {
                            (this * 4 + 8) >> 4
                        } else {
                            (this * 3 + sum(x - 1) + 8) >> 4
                        };
                        let second = if x + 1 == w {
                            (this * 4 + 7) >> 4
                        } else {
                            (this * 3 + sum(x + 1) + 7) >> 4
                        };
                        put(&mut out, 2 * x, oy, first);
                        put(&mut out, 2 * x + 1, oy, second);
                    }
                }
            }
        }
        _ => {
            for y in 0..height {
                for x in 0..width {
                    put(&mut out, x, y, plane.at((x / h).min(w - 1), row_of(y / v)));
                }
            }
        }
    }
    Some(out)
}

/// How the frame's components stand for colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Space {
    Gray,
    Rgb,
    YCbCr,
    Cmyk { inverted: bool },
    Ycck,
}

/// The colour space libjpeg reads from the markers and component ids
/// (`default_decompress_parms`).
pub(super) fn space(ids: &[u8], jfif: bool, adobe: Option<u8>) -> Space {
    match ids.len() {
        1 => Space::Gray,
        3 => {
            if jfif {
                Space::YCbCr
            } else if let Some(transform) = adobe {
                if transform == 0 {
                    Space::Rgb
                } else {
                    Space::YCbCr
                }
            } else if ids == *b"RGB" {
                Space::Rgb
            } else {
                Space::YCbCr
            }
        }
        4 => match adobe {
            Some(2) => Space::Ycck,
            Some(_) => Space::Cmyk { inverted: true },
            None => Space::Cmyk { inverted: false },
        },
        _ => Space::Gray,
    }
}

/// The full-size `planes` at `precision` bits as RGB triples at the same precision.
pub(super) fn to_rgb(planes: &[Vec<u16>], space: Space, precision: u8) -> Vec<[u16; 3]> {
    let max = (1i64 << precision) - 1;
    let center = 1i64 << (precision - 1);
    let clamp = |v: i64| u16::try_from(v.clamp(0, max)).unwrap_or(0);
    let n = planes.first().map_or(0, Vec::len);
    const SCALE: u32 = 16;
    const HALF: i64 = 1 << 15;
    let ycc = |y: i64, cb: i64, cr: i64| {
        let (cb, cr) = (cb - center, cr - center);
        let r = y + ((91_881 * cr + HALF) >> SCALE);
        let g = y + ((-22_554 * cb + HALF - 46_802 * cr) >> SCALE);
        let b = y + ((116_130 * cb + HALF) >> SCALE);
        [clamp(r), clamp(g), clamp(b)]
    };
    let p = |c: usize, i: usize| i64::from(planes[c][i]);
    (0..n)
        .map(|i| match space {
            Space::Gray => {
                let g = planes[0][i];
                [g, g, g]
            }
            Space::Rgb => [planes[0][i], planes[1][i], planes[2][i]],
            Space::YCbCr => ycc(p(0, i), p(1, i), p(2, i)),
            Space::Cmyk { inverted } => cmyk([p(0, i), p(1, i), p(2, i), p(3, i)], inverted, max),
            Space::Ycck => {
                let [r, g, b] = ycc(p(0, i), p(1, i), p(2, i));
                // libjpeg's YCCK to CMYK: the colour channels complemented, K kept.
                let c = [max - i64::from(r), max - i64::from(g), max - i64::from(b)];
                cmyk([c[0], c[1], c[2], p(3, i)], true, max)
            }
        })
        .collect()
}

/// CMYK as RGB: an Adobe file stores the inks complemented.
fn cmyk(c: [i64; 4], inverted: bool, max: i64) -> [u16; 3] {
    let ink = |v: i64| if inverted { v } else { max - v };
    let k = ink(c[3]);
    let channel = |v: i64| u16::try_from((ink(v) * k + max / 2) / max).unwrap_or(0);
    [channel(c[0]), channel(c[1]), channel(c[2])]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane(width: usize, height: usize, samples: Vec<u16>) -> Plane {
        Plane {
            width,
            height,
            stride: width,
            samples,
        }
    }

    #[test]
    fn a_halved_row_is_filled_by_the_triangle_filter() {
        let p = plane(3, 1, vec![0, 100, 200]);
        let out = upsample(&p, (2, 1), 6, 1, true).expect("upsampled");
        // Three quarters of the nearer sample and a quarter of the further one.
        assert_eq!(out, [0, 25, 75, 125, 175, 200]);
    }

    #[test]
    fn grey_ycbcr_is_grey_and_red_ycbcr_is_red() {
        let planes = vec![vec![128u16], vec![128], vec![128]];
        assert_eq!(to_rgb(&planes, Space::YCbCr, 8), [[128, 128, 128]]);
        // Y 76, Cb 85, Cr 255 is pure red in JFIF's YCbCr.
        let red = vec![vec![76u16], vec![85], vec![255]];
        let [r, g, b] = to_rgb(&red, Space::YCbCr, 8)[0];
        assert!(r >= 253 && g <= 2 && b <= 2, "{r} {g} {b}");
    }

    #[test]
    fn the_colour_space_follows_the_markers() {
        assert_eq!(space(&[1, 2, 3], false, Some(0)), Space::Rgb);
        assert_eq!(space(&[1, 2, 3], true, Some(0)), Space::YCbCr);
        assert_eq!(space(b"RGB", false, None), Space::Rgb);
        assert_eq!(space(&[1, 2, 3, 4], false, Some(2)), Space::Ycck);
    }
}
