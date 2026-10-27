//! A filter's working image: premultiplied channels as `f32`, in the
//! filter's colour space, and the conversions from and to engine pixels.

use slideglance_draw::FilterSpace;
use vello_cpu::color::PremulRgba8;
use vello_cpu::peniko::ImageAlphaType;
use vello_cpu::{PixelMetadata, Pixmap};

use super::parallel;
use super::pool;
use super::roi::{Roi, TILE};

/// Four premultiplied channels a pixel, red, green, blue and alpha, each
/// from 0 to 1, rows top first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plane {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) px: Vec<[f32; 4]>,
}

impl Drop for Plane {
    fn drop(&mut self) {
        pool::give(std::mem::take(&mut self.px));
    }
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

    /// `pixmap`'s pixels in `space` on the spans `spans` gives for each row of tiles,
    /// transparent past them.
    pub(crate) fn from_pixmap(
        pixmap: &Pixmap,
        space: FilterSpace,
        spans: &[Vec<(usize, usize)>],
    ) -> Self {
        let data = pixmap.data();
        let px = parallel::generate_in(data.len(), usize::from(pixmap.width()), spans, |i| {
            let p = &data[i];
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
        });
        Self {
            width: usize::from(pixmap.width()),
            height: usize::from(pixmap.height()),
            px,
        }
    }

    /// The plane, computed in `space`, as engine pixels in sRGB, each
    /// channel rounded to the nearest level and no colour above its alpha. The tiles of `copied`, when given, are taken from the drawing `from` as they
    /// are rather than from the plane.
    pub(crate) fn to_pixmap(
        &self,
        space: FilterSpace,
        copied: Option<(&Pixmap, &Roi)>,
    ) -> Option<Pixmap> {
        let width = u16::try_from(self.width).ok()?;
        let height = u16::try_from(self.height).ok()?;
        let metadata = PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, true);
        let mut pixmap = Pixmap::from_parts(vec![0; self.px.len() * 4], width, height, metadata);
        let w = self.width;
        let copy_spans = copied.map(|(_, roi)| roi.spans());
        parallel::row_chunks(pixmap.data_mut(), w, |first, rows| {
            for (r, row) in rows.chunks_exact_mut(w).enumerate() {
                let y = first + r;
                let px = &self.px[y * w..(y + 1) * w];
                let (Some((from, _)), Some(spans)) = (copied, &copy_spans) else {
                    for (o, p) in row.iter_mut().zip(px) {
                        *o = Self::level8(p, space);
                    }
                    continue;
                };
                let src = &from.data()[y * w..(y + 1) * w];
                let mut x = 0;
                for &(x0, x1) in spans[y / TILE].iter().chain([(w, w)].iter()) {
                    for (o, p) in row[x..x0].iter_mut().zip(&px[x..x0]) {
                        *o = Self::level8(p, space);
                    }
                    row[x0..x1].copy_from_slice(&src[x0..x1]);
                    x = x1;
                }
            }
        });
        Some(pixmap)
    }

    /// One pixel of [`Self::to_pixmap`].
    fn level8(p: &[f32; 4], space: FilterSpace) -> PremulRgba8 {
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
        parallel::row_chunks(&mut self.px, w, |first, rows| {
            for (k, row) in rows.chunks_exact_mut(w).enumerate() {
                let y = first + k;
                if y < y0 || y >= y1 || x0 >= x1 {
                    row.fill([0.0; 4]);
                } else {
                    row[..x0.min(w)].fill([0.0; 4]);
                    row[x1.min(w)..].fill([0.0; 4]);
                }
            }
        });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opaque_pixel_comes_back_from_srgb_planes_as_it_went_in() {
        // What lets a filter copy the drawing's opaque tiles rather than compute them.
        let data: Vec<PremulRgba8> = (0..=255u8)
            .map(|c| PremulRgba8 {
                r: c,
                g: 255 - c,
                b: c / 2,
                a: 255,
            })
            .collect();
        let bytes = data.iter().flat_map(|p| [p.r, p.g, p.b, p.a]).collect();
        let metadata = PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, false);
        let pixmap = Pixmap::from_parts(bytes, 256, 1, metadata);
        let plane = Plane::from_pixmap(&pixmap, FilterSpace::Srgb, &Roi::all(256, 1).spans());
        let back = plane.to_pixmap(FilterSpace::Srgb, None).expect("a pixmap");
        assert_eq!(back.data(), &data[..]);
    }
}
