//! A filter's working image: premultiplied channels as `f32`, in the
//! filter's colour space, and the conversions from and to engine pixels.

use slideglance_draw::FilterSpace;
use vello_cpu::Pixmap;
use vello_cpu::color::PremulRgba8;

use crate::canvas::premultiplied_pixmap;

/// Four premultiplied channels a pixel, red, green, blue and alpha, each
/// from 0 to 1, rows top first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plane {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) px: Vec<[f32; 4]>,
}

impl Plane {
    /// A transparent plane.
    pub(crate) fn clear(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            px: vec![[0.0; 4]; width * height],
        }
    }

    /// A plane of one premultiplied colour.
    pub(crate) fn filled(width: usize, height: usize, color: [f32; 4]) -> Self {
        Self {
            width,
            height,
            px: vec![color; width * height],
        }
    }

    /// `pixmap`'s pixels in `space`.
    pub(crate) fn from_pixmap(pixmap: &Pixmap, space: FilterSpace) -> Self {
        let px = pixmap
            .data()
            .iter()
            .map(|p| {
                if p.a == 0 {
                    return [0.0; 4];
                }
                let a = f32::from(p.a) / 255.0;
                let straight = |c: u8| (f32::from(c) / f32::from(p.a)).min(1.0);
                let c = [straight(p.r), straight(p.g), straight(p.b)];
                let c = match space {
                    FilterSpace::Srgb => c,
                    FilterSpace::LinearRgb => c.map(to_linear),
                };
                [c[0] * a, c[1] * a, c[2] * a, a]
            })
            .collect();
        Self {
            width: usize::from(pixmap.width()),
            height: usize::from(pixmap.height()),
            px,
        }
    }

    /// The plane, computed in `space`, as engine pixels in sRGB, each
    /// channel rounded to the nearest level and no colour above its alpha.
    pub(crate) fn to_pixmap(&self, space: FilterSpace) -> Option<Pixmap> {
        let data: Vec<PremulRgba8> = self
            .px
            .iter()
            .map(|p| {
                let a = p[3].clamp(0.0, 1.0);
                if a <= 0.0 {
                    return PremulRgba8 {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 0,
                    };
                }
                let straight = |c: f32| (c / a).clamp(0.0, 1.0);
                let c = [straight(p[0]), straight(p[1]), straight(p[2])];
                let c = match space {
                    FilterSpace::Srgb => c,
                    FilterSpace::LinearRgb => c.map(to_srgb),
                };
                let a8 = level(a);
                let channel = |v: f32| level(v * a).min(a8);
                PremulRgba8 {
                    r: channel(c[0]),
                    g: channel(c[1]),
                    b: channel(c[2]),
                    a: a8,
                }
            })
            .collect();
        let width = u16::try_from(self.width).ok()?;
        let height = u16::try_from(self.height).ok()?;
        Some(premultiplied_pixmap(&data, width, height, true))
    }

    /// The plane, computed in `from`, with its colours in `to`.
    pub(crate) fn converted(&self, from: FilterSpace, to: FilterSpace) -> Self {
        if from == to {
            return self.clone();
        }
        let curve = match to {
            FilterSpace::LinearRgb => to_linear,
            FilterSpace::Srgb => to_srgb,
        };
        let px = self
            .px
            .iter()
            .map(|p| {
                let s = Self::straight(*p);
                Self::premultiplied([curve(s[0]), curve(s[1]), curve(s[2]), s[3]])
            })
            .collect();
        Self {
            width: self.width,
            height: self.height,
            px,
        }
    }

    /// The smallest box holding every pixel that is not transparent, as x0, y0, x1, y1 in
    /// its pixels; empty, at the origin, when every pixel is.
    pub(crate) fn covered(&self) -> (usize, usize, usize, usize) {
        let (mut x0, mut y0, mut x1, mut y1) = (self.width, self.height, 0, 0);
        for (i, p) in self.px.iter().enumerate() {
            if p[3] > 0.0 {
                let (x, y) = (i % self.width, i / self.width);
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
        if x1 == 0 {
            (0, 0, 0, 0)
        } else {
            (x0, y0, x1, y1)
        }
    }

    /// The plane with every pixel outside `area` (x0, y0, x1, y1 in its pixels) transparent.
    pub(crate) fn clipped(mut self, area: (usize, usize, usize, usize)) -> Self {
        let (x0, y0, x1, y1) = area;
        let w = self.width;
        for (i, p) in self.px.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            if x < x0 || x >= x1 || y < y0 || y >= y1 {
                *p = [0.0; 4];
            }
        }
        self
    }

    /// The plane with every colour divided by its alpha, as a channel
    /// function or a colour matrix reads it.
    pub(crate) fn straight(p: [f32; 4]) -> [f32; 4] {
        if p[3] <= 0.0 {
            return [0.0; 4];
        }
        [p[0] / p[3], p[1] / p[3], p[2] / p[3], p[3]]
    }

    /// A straight colour multiplied by its alpha, each channel kept from 0
    /// to 1.
    pub(crate) fn premultiplied(p: [f32; 4]) -> [f32; 4] {
        let a = p[3].clamp(0.0, 1.0);
        [
            p[0].clamp(0.0, 1.0) * a,
            p[1].clamp(0.0, 1.0) * a,
            p[2].clamp(0.0, 1.0) * a,
            a,
        ]
    }
}

/// A value from 0 to 1 at the nearest 8-bit level, as a pixel PowerPoint
/// keeps between two filter primitives holds it.
pub(crate) fn at_level(v: f32) -> f32 {
    f32::from(level(v)) / 255.0
}

/// A value from 0 to 1 as the nearest 8-bit level.
fn level(v: f32) -> u8 {
    // Clamped to 0..=255 before the cast, so it is exact.
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// An sRGB channel's value in linear light (IEC 61966-2-1).
pub(crate) fn to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        libm::powf((c + 0.055) / 1.055, 2.4)
    }
}

/// A linear-light channel's value in sRGB (IEC 61966-2-1).
pub(crate) fn to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * libm::powf(c, 1.0 / 2.4) - 0.055
    }
}
