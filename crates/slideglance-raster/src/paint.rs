//! Paints set on the engine: a colour, a gradient with its spread, and a
//! pattern drawn once into a tile the engine repeats.

use std::sync::Arc;

use slideglance_draw::{DisplayList, Paint, Pattern};
use vello_cpu::kurbo;
use vello_cpu::peniko::{Extend, Gradient, ImageQuality, ImageSampler, InterpolationAlphaSpace};
use vello_cpu::{Image, ImageSource};

use crate::canvas::{Painter, Target};
use crate::convert;
use crate::error::RasterError;

impl Painter<'_> {
    /// Sets `paint` on `target` for an item drawn through `at`; false when
    /// the paint draws nothing (a pattern whose tile is empty).
    pub(crate) fn set_paint(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        paint: &Paint,
        at: kurbo::Affine,
    ) -> Result<bool, RasterError> {
        let ctx = &mut target.ctx;
        // A gradient of one colour, or along a line of no length, paints
        // its last stop, as SVG states.
        let flat = match paint {
            Paint::Linear(g) if g.start == g.end || g.stops.as_slice().len() == 1 => {
                g.stops.as_slice().last().map(|s| s.color)
            }
            Paint::Radial(g) if g.stops.as_slice().len() == 1 => {
                g.stops.as_slice().last().map(|s| s.color)
            }
            _ => None,
        };
        if let Some(c) = flat {
            ctx.reset_paint_transform();
            ctx.set_paint(convert::color(c));
            return Ok(true);
        }
        match paint {
            Paint::Solid(c) => {
                ctx.reset_paint_transform();
                ctx.set_paint(convert::color(*c));
            }
            Paint::Linear(g) => {
                let gradient = Gradient::new_linear(
                    kurbo::Point::new(g.start.x, g.start.y),
                    kurbo::Point::new(g.end.x, g.end.y),
                );
                ctx.set_paint_transform(convert::affine(g.transform));
                ctx.set_paint(finish(gradient, g.spread, g.stops.as_slice()));
            }
            Paint::Radial(g) => {
                let (c, f) = (g.center(), g.focus());
                let gradient = Gradient::new_two_point_radial(
                    kurbo::Point::new(f.x, f.y),
                    g.focus_radius() as f32,
                    kurbo::Point::new(c.x, c.y),
                    g.radius() as f32,
                );
                ctx.set_paint_transform(convert::affine(g.transform));
                ctx.set_paint(finish(gradient, g.spread, g.stops.as_slice()));
            }
            Paint::Pattern(p) => return self.set_pattern(target, list, p, at),
        }
        Ok(true)
    }

    /// A pattern: its tile drawn at the resolution the item is drawn at,
    /// repeated by the engine.
    fn set_pattern(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        pattern: &Pattern,
        at: kurbo::Affine,
    ) -> Result<bool, RasterError> {
        if pattern.items.is_empty() {
            return Ok(false);
        }
        let tile = pattern.tile();
        let to_device = at * convert::affine(pattern.transform);
        let [a, b, c, d, _, _] = to_device.as_coeffs();
        let (sx, sy) = (libm::hypot(a, b), libm::hypot(c, d));
        // A tile is drawn no larger than the target: past that its pixels
        // are sampled more coarsely than they were drawn, never finer.
        let side = |length: f64, scale: f64, limit: u16| -> u32 {
            let px = (length * scale).round().clamp(1.0, f64::from(limit));
            // Clamped to the target's side, so the cast is exact.
            px as u32
        };
        let (tw, th) = (
            side(tile.width, sx, target.width),
            side(tile.height, sy, target.height),
        );
        let mut cell = Target::new(tw, th)?;
        let to_tile = kurbo::Affine::scale_non_uniform(
            f64::from(tw) / tile.width,
            f64::from(th) / tile.height,
        );
        self.items(&mut cell, list, &pattern.items, to_tile)?;
        let pixels = cell.finish();
        let image = Image {
            image: ImageSource::Pixmap(Arc::new(pixels)),
            sampler: ImageSampler {
                x_extend: Extend::Repeat,
                y_extend: Extend::Repeat,
                quality: ImageQuality::Medium,
                alpha: 1.0,
            },
        };
        let paint_transform = convert::affine(pattern.transform)
            * kurbo::Affine::translate((tile.x, tile.y))
            * kurbo::Affine::scale_non_uniform(
                tile.width / f64::from(tw),
                tile.height / f64::from(th),
            );
        target.ctx.set_paint_transform(paint_transform);
        target.ctx.set_paint(image);
        Ok(true)
    }
}

/// `gradient` with its stops and spread, its colours interpolated with
/// straight alpha between stops as SVG renderers do.
fn finish(
    gradient: Gradient,
    spread: slideglance_draw::Spread,
    stops: &[slideglance_draw::GradientStop],
) -> Gradient {
    let mut out = gradient.with_stops(convert::stops(stops).as_slice());
    out.extend = convert::extend(spread);
    out.interpolation_alpha_space = InterpolationAlphaSpace::Unpremultiplied;
    out
}
