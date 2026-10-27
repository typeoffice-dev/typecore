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
//! a morphology's radius, a displacement's largest move, a kernel's size),
//! and not cut at all when a tile can bring pixels from anywhere. Within the
//! buffer each primitive computes only the tiles a later one reads ([`roi`]),
//! and offsets merged and alpha-only results are computed together ([`fuse`]).
//!
//! Each primitive computes in its own colour space, its inputs converted into
//! it, and its result is transparent past its subregion: the pixels whose top
//! left corner lies inside it, while an edge on or past the filter region's
//! keeps the region's pixels. PowerPoint 16.114 cuts a subregion so: a flood
//! from 234.875 to 422.375 pixels covered 235 to 422, and tiles from 190.81,
//! 94.25 and 234.875 repeated every 379, 131 and 375 pixels, where rounding out
//! repeats one pixel later (`testing/powerpoint-probes/frames-and-pictures`,
//! deck `svg-filters`), and a tile over the whole region reached its first
//! column. Noise is sampled at each pixel's point in the group's user space,
//! and a light's position is mapped into the buffer.

mod blur;
mod color;
mod convolve;
mod fuse;
mod lighting;
mod noise;
mod ops;
mod parallel;
mod plane;
mod pool;
mod roi;

use std::borrow::Cow;
use std::sync::Arc;

use slideglance_draw::{DisplayList, Filter, FilterSpace, Group, Input, Light, Primitive};
use vello_cpu::Pixmap;
use vello_cpu::kurbo::{self, Rect};

use crate::MAX_PIXELS;
use crate::canvas::{Painter, Target};
use crate::convert;
use crate::error::RasterError;
use plane::Plane;
use roi::Roi;

pub(crate) use pool::scope as keeping_planes;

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

/// Draws items into a fresh buffer of the filter's grid.
type DrawItems<'a, 'f> =
    dyn Fn(&mut Painter<'f>, &[slideglance_draw::Item]) -> Result<Pixmap, RasterError> + 'a;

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
            Primitive::DisplacementMap { scale, .. } => scale.abs() * sx.max(sy) / 2.0 + 1.0,
            Primitive::ConvolveMatrix {
                order_x, order_y, ..
            } => f64::from(*order_x.max(order_y)) + 1.0,
            Primitive::DiffuseLighting { .. } | Primitive::SpecularLighting { .. } => 1.0,
            Primitive::Tile { .. } => f64::INFINITY,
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
        let draw = |painter: &mut Self, items: &[slideglance_draw::Item]| {
            let mut buffer = Target::new(w, h)?;
            painter.items(&mut buffer, list, items, to_buffer)?;
            Ok::<_, RasterError>(buffer.finish())
        };
        let source = draw(self, &group.items)?;
        let at = Placement {
            to_buffer,
            region: shift.transform_rect_bbox(region),
            scale_x: g.scale_x,
            scale_y: g.scale_y,
        };
        let need = roi::demand(filter, &source, g.scale_x, g.scale_y);
        let (result, space) = pool::scope(|| self.run(filter, &source, &at, &need, &draw))?;
        // The tiles the result leaves as the drawing's own pixels come from the drawing.
        let copied = (!need.copied.is_none()).then_some((&source, &need.copied));
        let Some(pixels) = result.to_pixmap(space, copied) else {
            return Ok(None);
        };
        Ok(Some(Filtered {
            pixels: Arc::new(pixels),
            to_device: g.space_to_device * kurbo::Affine::translate((area.x0, area.y0)),
            area: Rect::new(0.0, 0.0, f64::from(w), f64::from(h)),
            on_grid: g.on_grid,
        }))
    }

    /// The filter's primitives run on `source`; the last one's result and the colour space
    /// it is computed in. Each result is released after the last primitive that reads it.
    fn run(
        &mut self,
        filter: &Filter,
        source: &Pixmap,
        at: &Placement,
        need: &roi::Demand,
        draw: &DrawItems<'_, 'f>,
    ) -> Result<(Plane, FilterSpace), RasterError> {
        let primitives = filter.primitives();
        let (sx, sy) = (at.scale_x, at.scale_y);
        let mut last_read = vec![0usize; primitives.len()];
        let mut readers: Vec<Vec<usize>> = vec![Vec::new(); primitives.len()];
        for (i, p) in primitives.iter().enumerate() {
            for input in p.inputs() {
                if let Input::Result(j) = input {
                    last_read[j] = i;
                    readers[j].push(i);
                }
            }
        }
        let fused = fuse::Fusion::of(filter, &readers, (sx, sy), &mut last_read);
        // The group's drawing in each colour space a primitive reads it in, taken from its
        // pixels once a space.
        let graphic_spans = need.graphic.spans();
        let mut sources: Vec<(FilterSpace, Plane)> = Vec::new();
        for (i, p) in primitives.iter().enumerate() {
            let space = filter.space_of(i);
            let reads = p.inputs().contains(&Input::SourceGraphic);
            if (reads || sources.is_empty()) && !sources.iter().any(|(s, _)| *s == space) {
                sources.push((space, Plane::from_pixmap(source, space, &graphic_spans)));
            }
        }
        let (w, h) = (usize::from(source.width()), usize::from(source.height()));
        let first = &sources[0];
        let data = source.data();
        let alpha = Plane {
            width: w,
            height: h,
            px: parallel::generate_in(w * h, w, &need.alpha.spans(), |i| {
                [0.0, 0.0, 0.0, f32::from(data[i].a) / 255.0]
            }),
        };
        let whole = (0, 0, w, h);
        // Where the group drew anything: a lighting that reads the source lights only there.
        let lights = primitives.iter().any(|p| {
            matches!(
                p,
                Primitive::DiffuseLighting { .. } | Primitive::SpecularLighting { .. }
            )
        });
        let drawn = if lights { alpha.covered() } else { whole };
        let mut areas: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(primitives.len());
        let mut results: Vec<Option<(Plane, FilterSpace)>> = vec![None; primitives.len()];
        for (i, primitive) in primitives.iter().enumerate() {
            let space = filter.space_of(i);
            let area = filter
                .subregion(i)
                .map_or(whole, |r| at.pixels(convert::rect(r), w, h));
            // An input in this primitive's colour space; the alpha has no colour to convert.
            let read = |input: Input| -> Cow<'_, Plane> {
                let (plane, from) = match input {
                    Input::SourceGraphic => sources
                        .iter()
                        .find(|(s, _)| *s == space)
                        .map_or((&first.1, first.0), |(s, p)| (p, *s)),
                    Input::SourceAlpha => return Cow::Borrowed(&alpha),
                    // `Filter::new` refuses a result read before it is made,
                    // and a result is kept until its last reader.
                    Input::Result(j) => results[j]
                        .as_ref()
                        .map_or((&first.1, first.0), |(p, s)| (p, *s)),
                };
                if from == space {
                    Cow::Borrowed(plane)
                } else {
                    Cow::Owned(plane.converted(from, space))
                }
            };
            let in_space = |rgb: slideglance_color::Rgb| -> [f32; 3] {
                let c = [rgb.r, rgb.g, rgb.b].map(|v| f32::from(v) / 255.0);
                match space {
                    FilterSpace::Srgb => c,
                    FilterSpace::LinearRgb => c.map(plane::to_linear),
                }
            };
            let out = match primitive {
                // Read nowhere: no later primitive takes a pixel of it.
                _ if need.results[i].is_none() => Plane {
                    width: w,
                    height: h,
                    px: pool::take(w * h),
                },
                Primitive::GaussianBlur {
                    input,
                    std_dev_x,
                    std_dev_y,
                } => {
                    let plane = read(*input);
                    let (dx, dy) = (std_dev_x * sx, std_dev_y * sy);
                    let bare_input = fused.is_bare(input);
                    match bare_input
                        .then(|| blur::blur_alpha(&plane, dx, dy, filter.kind(), &need.results[i]))
                        .flatten()
                    {
                        Some(out) => out,
                        None => blur::blur(&plane, dx, dy, filter.kind(), &need.results[i]),
                    }
                }
                // Drawn by the merges that read it.
                Primitive::Offset { .. } if fused.is_moved(i) => Plane::clear(0, 0),
                Primitive::Offset { input, dx, dy } => {
                    // Rounded to whole pixels; finite and within the
                    // buffer's reach, so the casts saturate at worst.
                    ops::offset(
                        &read(*input),
                        (dx * sx).round() as isize,
                        (dy * sy).round() as isize,
                    )
                }
                Primitive::Flood { color } => {
                    let c = in_space(color.rgb);
                    let a = color.alpha as f32;
                    let color = [c[0] * a, c[1] * a, c[2] * a, a];
                    if need.results[i].is_all() {
                        Plane::filled(w, h, color)
                    } else {
                        Plane {
                            width: w,
                            height: h,
                            px: parallel::generate_in(w * h, w, &need.results[i].spans(), |_| {
                                color
                            }),
                        }
                    }
                }
                Primitive::Composite { input, input2, op } => {
                    ops::composite(&read(*input), &read(*input2), *op, &need.results[i].spans())
                }
                Primitive::Blend {
                    input,
                    input2,
                    mode,
                } => ops::blend(&read(*input), &read(*input2), *mode),
                Primitive::Merge { inputs } => fused.merge(i, inputs, need, (w, h), &read),
                Primitive::ColorMatrix { input, matrix } => {
                    color::color_matrix(&read(*input), matrix)
                }
                Primitive::ComponentTransfer { input, r, g, b, a } => {
                    color::component_transfer(&read(*input), [r, g, b, a])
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
                        read(*input).into_owned()
                    } else {
                        // Capped at the buffer's sides: a wider window
                        // reaches nothing more.
                        let cap = |r: f64, side: usize| r.min(side as f64) as usize;
                        ops::morphology(&read(*input), *op, cap(rx, w), cap(ry, h))
                    }
                }
                Primitive::Image { items } => {
                    Plane::from_pixmap(&draw(self, items)?, space, &Roi::all(w, h).spans())
                }
                Primitive::Turbulence {
                    kind,
                    base_frequency_x,
                    base_frequency_y,
                    octaves,
                    seed,
                    stitch_tiles,
                } => {
                    let to_user = invert(at.to_buffer).unwrap_or(kurbo::Affine::IDENTITY);
                    let settings = noise::Noise {
                        kind: *kind,
                        base_frequency_x: *base_frequency_x,
                        base_frequency_y: *base_frequency_y,
                        octaves: *octaves,
                        seed: *seed,
                        stitch_tiles: *stitch_tiles,
                    };
                    noise::turbulence(&settings, w, h, to_user, area)
                }
                Primitive::DiffuseLighting {
                    input,
                    surface_scale,
                    diffuse_constant,
                    color,
                    light,
                } => lighting::light(
                    &read(*input),
                    (surface_scale * at.height_scale()) as f32,
                    lighting::Reflection::Diffuse {
                        constant: *diffuse_constant as f32,
                    },
                    in_space(color.rgb),
                    at.light(light),
                    space,
                ),
                Primitive::SpecularLighting {
                    input,
                    surface_scale,
                    specular_constant,
                    specular_exponent,
                    color,
                    light,
                } => lighting::light(
                    &read(*input),
                    (surface_scale * at.height_scale()) as f32,
                    lighting::Reflection::Specular {
                        constant: *specular_constant as f32,
                        exponent: *specular_exponent as f32,
                    },
                    in_space(color.rgb),
                    at.light(light),
                    space,
                ),
                Primitive::DisplacementMap {
                    input,
                    input2,
                    scale,
                    x_channel,
                    y_channel,
                } => ops::displace(
                    &read(*input),
                    &read(*input2),
                    (scale * sx) as f32,
                    (scale * sy) as f32,
                    (*x_channel, *y_channel),
                    space,
                ),
                Primitive::ConvolveMatrix {
                    input,
                    order_x,
                    order_y,
                    kernel,
                    divisor,
                    bias,
                    target_x,
                    target_y,
                    edge,
                    preserve_alpha,
                } => convolve::convolve(
                    &read(*input),
                    &convolve::Kernel {
                        order_x: *order_x as usize,
                        order_y: *order_y as usize,
                        values: kernel,
                        divisor: *divisor as f32,
                        bias: *bias as f32,
                        target_x: *target_x as usize,
                        target_y: *target_y as usize,
                        edge: *edge,
                        preserve_alpha: *preserve_alpha,
                    },
                ),
                Primitive::Tile { input } => {
                    // The input's subregion is the tile; a source is the whole buffer.
                    let cell = match input {
                        Input::Result(j) => areas.get(*j).copied().unwrap_or(whole),
                        Input::SourceGraphic | Input::SourceAlpha => whole,
                    };
                    ops::tile(&read(*input), cell)
                }
            };
            // PowerPoint 16.114 lights the source only within the box of what was drawn: a
            // rectangle's own alpha lit by a point light was lit inside the rectangle and
            // transparent past it, across the filter region's margin, while a blurred alpha
            // was lit across the whole region (`testing/powerpoint-probes/frames-and-pictures`,
            // deck `svg-filters`).
            let out = match primitive {
                Primitive::DiffuseLighting { input, .. }
                | Primitive::SpecularLighting { input, .. }
                    if matches!(input, Input::SourceGraphic | Input::SourceAlpha) =>
                {
                    out.clipped(drawn)
                }
                _ => out,
            };
            let out = if area == whole {
                out
            } else {
                out.clipped(area)
            };
            areas.push(area);
            results[i] = Some((out, space));
            for (j, slot) in results.iter_mut().enumerate().take(i) {
                if last_read[j] <= i {
                    *slot = None;
                }
            }
        }
        Ok(results
            .pop()
            .flatten()
            .unwrap_or_else(|| (Plane::clear(w, h), filter.space())))
    }
}

/// How the filtered group's user space lands on the buffer.
struct Placement {
    /// User space to the buffer's pixels.
    to_buffer: kurbo::Affine,
    /// The filter region in the buffer's pixels.
    region: Rect,
    scale_x: f64,
    scale_y: f64,
}

impl Placement {
    /// The buffer pixels a subregion `rect` (in user space) holds within a `w` by `h`
    /// buffer, as x0, y0, x1, y1: those whose top left corner lies inside it, an edge on or
    /// past the filter region's taking the region's pixels.
    fn pixels(&self, rect: Rect, w: usize, h: usize) -> (usize, usize, usize, usize) {
        let r = self.to_buffer.transform_rect_bbox(rect);
        let start = |v: f64, region: f64| if v <= region { v.floor() } else { v.ceil() };
        // Clamped to the buffer's sides before the casts, so they are exact.
        let side = |v: f64, max: usize| v.clamp(0.0, max as f64) as usize;
        (
            side(start(r.x0, self.region.x0), w),
            side(start(r.y0, self.region.y0), h),
            side(r.x1.ceil(), w),
            side(r.y1.ceil(), h),
        )
    }

    /// How many buffer pixels a user space unit of height is: the mean of the axes' scales,
    /// as resvg scales a light's height.
    fn height_scale(&self) -> f64 {
        ((self.scale_x * self.scale_x + self.scale_y * self.scale_y) / 2.0).sqrt()
    }

    /// `light` in the buffer's pixels: a position mapped as a point, a height scaled by
    /// [`Self::height_scale`].
    fn light(&self, light: &Light) -> lighting::BufferLight {
        let z_scale = self.height_scale();
        let point = |x: f64, y: f64, z: f64| {
            let p = self.to_buffer * kurbo::Point::new(x, y);
            [p.x as f32, p.y as f32, (z * z_scale) as f32]
        };
        match *light {
            Light::Distant { azimuth, elevation } => lighting::BufferLight::Distant {
                azimuth: azimuth as f32,
                elevation: elevation as f32,
            },
            Light::Point { x, y, z } => lighting::BufferLight::Point { at: point(x, y, z) },
            Light::Spot {
                x,
                y,
                z,
                points_at_x,
                points_at_y,
                points_at_z,
                specular_exponent,
                limiting_cone_angle,
            } => lighting::BufferLight::Spot {
                at: point(x, y, z),
                points_at: point(points_at_x, points_at_y, points_at_z),
                specular_exponent: specular_exponent as f32,
                limiting_cone_angle: limiting_cone_angle.map(|a| a as f32),
            },
        }
    }
}

/// The inverse of `at`; `None` when it collapses the plane.
fn invert(at: kurbo::Affine) -> Option<kurbo::Affine> {
    let det = at.determinant();
    (det != 0.0 && det.is_finite()).then(|| at.inverse())
}
