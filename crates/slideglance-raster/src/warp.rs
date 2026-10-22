//! Warps: the source drawn once into a buffer at the device's scale, then each cell a
//! triangle of that buffer drawn onto its target triangle.
//!
//! The buffer's pixels are sampled bilinearly, clamped at its edges. A cell's triangle is
//! filled with the coverage threshold of a crisp edge, a pixel belonging to the cell whose
//! triangle covers at least half of it, so two cells sharing an edge leave no seam between
//! them and the same list gives the same pixels on every target.

use std::sync::Arc;

use slideglance_draw::{DisplayList, Warp};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{self, BezPath};
use vello_cpu::peniko::{Extend, Fill, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource};

use crate::MAX_PIXELS;
use crate::canvas::{CRISP, Painter, Target};
use crate::convert;
use crate::error::RasterError;

/// How many times the target's pixels a warp's buffer may hold: a source seen at its full
/// size and turned keeps its detail, and a source scaled far past the target is drawn at
/// the scale that fits.
const BUFFER_TARGETS: f64 = 4.0;

impl Painter<'_> {
    pub(crate) fn warp(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        warp: &Warp,
        at: kurbo::Affine,
    ) -> Result<(), RasterError> {
        if warp.cells().is_empty() {
            return Ok(());
        }
        let area = warp.area();
        // The device pixels a source unit takes, along the larger axis.
        let [a, b, c, d, _, _] = at.as_coeffs();
        let mut scale = libm::hypot(a, b).max(libm::hypot(c, d));
        let budget = (f64::from(target.width) * f64::from(target.height) * BUFFER_TARGETS)
            .min(MAX_PIXELS as f64);
        let pixels = area.width * area.height * scale * scale;
        if !(pixels.is_finite() && scale > 0.0) {
            return Ok(());
        }
        if pixels > budget {
            scale *= (budget / pixels).sqrt();
        }
        // Within the budget, so each side fits the engine's.
        let (w, h) = (
            (area.width * scale).ceil().max(1.0) as u32,
            (area.height * scale).ceil().max(1.0) as u32,
        );
        let to_buffer = kurbo::Affine::scale(scale) * kurbo::Affine::translate((-area.x, -area.y));
        let mut buffer = Target::new(w, h)?;
        self.group(&mut buffer, list, warp.source(), to_buffer)?;
        let pixels = Arc::new(buffer.finish());
        let back = to_buffer.inverse();
        for cell in warp.cells() {
            let Some(map) = cell.map() else {
                continue;
            };
            let device = at * convert::affine(map) * back;
            let mut triangle = BezPath::new();
            for (i, p) in cell.from.iter().enumerate() {
                let q = to_buffer * kurbo::Point::new(p.x, p.y);
                if i == 0 {
                    triangle.move_to(q);
                } else {
                    triangle.line_to(q);
                }
            }
            triangle.close_path();
            let ctx = &mut target.ctx;
            ctx.set_transform(device);
            ctx.set_fill_rule(Fill::NonZero);
            ctx.set_aliasing_threshold(Some(CRISP));
            ctx.set_paint_transform(kurbo::Affine::IDENTITY);
            ctx.set_paint(Image {
                image: ImageSource::Pixmap(pixels.clone()),
                sampler: ImageSampler {
                    x_extend: Extend::Pad,
                    y_extend: Extend::Pad,
                    quality: ImageQuality::Medium,
                    alpha: 1.0,
                },
            });
            ctx.fill_path(&triangle);
            if cell.shade > 0.0 {
                ctx.set_paint(AlphaColor::<Srgb>::new([0.0, 0.0, 0.0, cell.shade as f32]));
                ctx.fill_path(&triangle);
            }
            ctx.set_aliasing_threshold(None);
        }
        Ok(())
    }
}
