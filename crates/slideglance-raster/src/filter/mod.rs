//! Filters: a filtered group's drawing computed primitive by primitive on
//! its pixels.
//!
//! The group's items are drawn into a buffer over the filter's region at
//! the resolution the group is drawn at, each primitive runs on that
//! buffer's planes in the filter's colour space ([`plane`]), and the last
//! primitive's result is drawn where the region lies. Lengths stated in
//! the group's user space (a deviation, an offset, a radius) are scaled by
//! the group's map into the buffer.
//!
//! Where the group's map keeps the axes and flips none, the buffer is on
//! the target's own pixel grid and its result lands pixel for pixel. Under
//! a turn or a skew the buffer is the region stretched by the map's two
//! axis scales, and its result is resampled through the rest of the map.
//!
//! The buffer covers the region rounded out to whole pixels, cut to what
//! can reach the target: the target's area grown by every distance a
//! primitive can carry a pixel (three deviations a blur, an offset's move,
//! a morphology's radius).

mod blur;
mod color;
mod ops;
mod plane;

use std::sync::Arc;

use slideglance_draw::{DisplayList, Filter, Group, Input, Primitive};
use vello_cpu::Pixmap;
use vello_cpu::kurbo::{self, Rect};

use crate::MAX_PIXELS;
use crate::canvas::{Painter, Target};
use crate::convert;
use crate::error::RasterError;
use plane::Plane;

/// A filter's result and where it lands.
pub(crate) struct Filtered {
    /// The result, premultiplied.
    pub(crate) pixels: Arc<Pixmap>,
    /// The map from the result's pixels to the target's.
    pub(crate) to_device: kurbo::Affine,
    /// The result's pixels to draw, in its own pixels.
    pub(crate) area: Rect,
    /// True when the result lies on the target's pixel grid.
    pub(crate) on_grid: bool,
}

/// Draws items into a fresh buffer of the filter's grid, as a plane.
type DrawItems<'a, 'f> =
    dyn Fn(&mut Painter<'f>, &[slideglance_draw::Item]) -> Result<Plane, RasterError> + 'a;

/// How the group's user space maps onto the buffer.
struct Grid {
    /// User space to the buffer's pixels before the cut is taken off.
    user_to_space: kurbo::Affine,
    /// The buffer's space to the target's pixels.
    space_to_device: kurbo::Affine,
    scale_x: f64,
    scale_y: f64,
    on_grid: bool,
}

fn grid(at: kurbo::Affine) -> Grid {
    let [a, b, c, d, _, _] = at.as_coeffs();
    if b == 0.0 && c == 0.0 && a > 0.0 && d > 0.0 {
        Grid {
            user_to_space: at,
            space_to_device: kurbo::Affine::IDENTITY,
            scale_x: a,
            scale_y: d,
            on_grid: true,
        }
    } else {
        let (sx, sy) = (
            libm::hypot(a, b).max(f64::MIN_POSITIVE),
            libm::hypot(c, d).max(f64::MIN_POSITIVE),
        );
        Grid {
            user_to_space: kurbo::Affine::scale_non_uniform(sx, sy),
            space_to_device: at * kurbo::Affine::scale_non_uniform(1.0 / sx, 1.0 / sy),
            scale_x: sx,
            scale_y: sy,
            on_grid: false,
        }
    }
}

/// The farthest a primitive of `filter` can carry a pixel, in buffer
/// pixels: the sum over every primitive, since each may read the last.
fn reach(filter: &Filter, sx: f64, sy: f64) -> f64 {
    filter
        .primitives()
        .iter()
        .map(|p| match p {
            Primitive::GaussianBlur {
                std_dev_x,
                std_dev_y,
                ..
            } => 3.0 * (std_dev_x * sx).max(std_dev_y * sy) + 2.0,
            Primitive::Offset { dx, dy, .. } => (dx * sx).abs() + (dy * sy).abs() + 1.0,
            Primitive::Morphology {
                radius_x, radius_y, ..
            } => (radius_x * sx).max(radius_y * sy) + 1.0,
            _ => 0.0,
        })
        .sum()
}

impl<'f> Painter<'f> {
    /// `group`'s items filtered by `filter`, the group drawn through `at`;
    /// `None` when none of the region reaches the target.
    pub(crate) fn filtered(
        &mut self,
        target: &Target,
        list: &DisplayList,
        group: &Group,
        filter: &Filter,
        at: kurbo::Affine,
    ) -> Result<Option<Filtered>, RasterError> {
        let g = grid(at);
        let region = g
            .user_to_space
            .transform_rect_bbox(convert::rect(filter.region()));
        let mut area = Rect::new(
            region.x0.floor(),
            region.y0.floor(),
            region.x1.ceil(),
            region.y1.ceil(),
        );
        let canvas = Rect::new(0.0, 0.0, f64::from(target.width), f64::from(target.height));
        let reach = reach(filter, g.scale_x, g.scale_y);
        if let Some(back) = invert(g.space_to_device) {
            let seen = back.transform_rect_bbox(canvas).inflate(reach, reach);
            area = area.intersect(Rect::new(
                seen.x0.floor(),
                seen.y0.floor(),
                seen.x1.ceil(),
                seen.y1.ceil(),
            ));
        }
        if area.width() < 1.0 || area.height() < 1.0 {
            return Ok(None);
        }
        let (w, h) = (area.width(), area.height());
        if w * h > MAX_PIXELS as f64 || w > f64::from(u16::MAX) || h > f64::from(u16::MAX) {
            return Err(RasterError::TooLarge {
                width: w as u64,
                height: h as u64,
            });
        }
        // Whole numbers within the engine's side, so the casts are exact.
        let (w, h) = (w as u32, h as u32);
        let shift = kurbo::Affine::translate((-area.x0, -area.y0));
        let to_buffer = shift * g.user_to_space;
        let space = filter.space();
        let draw = |painter: &mut Self, items: &[slideglance_draw::Item]| {
            let mut buffer = Target::new(w, h)?;
            painter.items(&mut buffer, list, items, to_buffer)?;
            Ok::<_, RasterError>(Plane::from_pixmap(&buffer.finish(), space))
        };
        let source = draw(self, &group.items)?;
        let result = self.run(filter, source, g.scale_x, g.scale_y, &draw)?;
        let Some(pixels) = result.to_pixmap(space) else {
            return Ok(None);
        };
        Ok(Some(Filtered {
            pixels: Arc::new(pixels),
            to_device: g.space_to_device * kurbo::Affine::translate((area.x0, area.y0)),
            area: Rect::new(0.0, 0.0, f64::from(w), f64::from(h)),
            on_grid: g.on_grid,
        }))
    }

    /// The filter's primitives run on `source`; the last one's result.
    /// Each result is released after the last primitive that reads it.
    fn run(
        &mut self,
        filter: &Filter,
        source: Plane,
        sx: f64,
        sy: f64,
        draw: &DrawItems<'_, 'f>,
    ) -> Result<Plane, RasterError> {
        let primitives = filter.primitives();
        let mut last_read = vec![0usize; primitives.len()];
        for (i, p) in primitives.iter().enumerate() {
            for input in p.inputs() {
                if let Input::Result(j) = input {
                    last_read[j] = i;
                }
            }
        }
        let (w, h) = (source.width, source.height);
        let alpha = Plane {
            width: w,
            height: h,
            px: source.px.iter().map(|p| [0.0, 0.0, 0.0, p[3]]).collect(),
        };
        let mut results: Vec<Option<Plane>> = vec![None; primitives.len()];
        for (i, primitive) in primitives.iter().enumerate() {
            let read = |input: Input| -> &Plane {
                match input {
                    Input::SourceGraphic => &source,
                    Input::SourceAlpha => &alpha,
                    // `Filter::new` refuses a result read before it is made,
                    // and a result is kept until its last reader.
                    Input::Result(j) => results[j].as_ref().unwrap_or(&source),
                }
            };
            let out = match primitive {
                Primitive::GaussianBlur {
                    input,
                    std_dev_x,
                    std_dev_y,
                } => blur::blur(read(*input), std_dev_x * sx, std_dev_y * sy),
                Primitive::Offset { input, dx, dy } => {
                    // Rounded to whole pixels; finite and within the
                    // buffer's reach, so the casts saturate at worst.
                    ops::offset(
                        read(*input),
                        (dx * sx).round() as isize,
                        (dy * sy).round() as isize,
                    )
                }
                Primitive::Flood { color } => {
                    let straight = [
                        f32::from(color.rgb.r) / 255.0,
                        f32::from(color.rgb.g) / 255.0,
                        f32::from(color.rgb.b) / 255.0,
                    ];
                    let c = match filter.space() {
                        slideglance_draw::FilterSpace::Srgb => straight,
                        slideglance_draw::FilterSpace::LinearRgb => straight.map(plane::to_linear),
                    };
                    let a = color.alpha as f32;
                    Plane::filled(w, h, [c[0] * a, c[1] * a, c[2] * a, a])
                }
                Primitive::Composite { input, input2, op } => {
                    ops::composite(read(*input), read(*input2), *op)
                }
                Primitive::Blend {
                    input,
                    input2,
                    mode,
                } => ops::blend(read(*input), read(*input2), *mode),
                Primitive::Merge { inputs } => {
                    let layers: Vec<&Plane> = inputs.iter().map(|i| read(*i)).collect();
                    ops::merge(w, h, &layers)
                }
                Primitive::ColorMatrix { input, matrix } => {
                    color::color_matrix(read(*input), matrix)
                }
                Primitive::ComponentTransfer { input, r, g, b, a } => {
                    color::component_transfer(read(*input), [r, g, b, a])
                }
                Primitive::Morphology {
                    input,
                    op,
                    radius_x,
                    radius_y,
                } => {
                    let (rx, ry) = ((radius_x * sx).round(), (radius_y * sy).round());
                    if rx <= 0.0 && ry <= 0.0 {
                        // A radius of zero leaves the input as it is.
                        read(*input).clone()
                    } else {
                        // Capped at the buffer's sides: a wider window
                        // reaches nothing more.
                        let cap = |r: f64, side: usize| r.min(side as f64) as usize;
                        ops::morphology(read(*input), *op, cap(rx, w), cap(ry, h))
                    }
                }
                Primitive::Image { items } => draw(self, items)?,
            };
            results[i] = Some(out);
            for (j, slot) in results.iter_mut().enumerate().take(i) {
                if last_read[j] <= i {
                    *slot = None;
                }
            }
        }
        Ok(results
            .pop()
            .flatten()
            .unwrap_or_else(|| Plane::clear(w, h)))
    }
}

/// The inverse of `at`; `None` when it collapses the plane.
fn invert(at: kurbo::Affine) -> Option<kurbo::Affine> {
    let det = at.determinant();
    (det != 0.0 && det.is_finite()).then(|| at.inverse())
}
