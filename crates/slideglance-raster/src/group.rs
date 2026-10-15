//! Groups: items drawn together, then filtered, clipped, masked and faded
//! in that order, as the display list states.
//!
//! A clip, a mask and an opacity are one engine layer. A mask's items are
//! drawn first into a buffer the size of the target, whose luminance or
//! alpha the layer multiplies by. A filtered group's items are drawn into
//! a buffer of their own and filtered there ([`crate::filter`]); the result
//! is drawn into the layer as a picture.

use slideglance_draw::{DisplayList, Group, MaskKind};
use vello_cpu::kurbo;
use vello_cpu::peniko::{Extend, Fill, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, Mask};

use crate::canvas::{CRISP, Painter, Target, snapped};
use crate::convert;
use crate::error::RasterError;

impl Painter<'_> {
    pub(crate) fn group(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        group: &Group,
        at: kurbo::Affine,
    ) -> Result<(), RasterError> {
        let opacity = group.opacity.get();
        if opacity <= 0.0 {
            return Ok(());
        }
        let at = at * convert::affine(group.transform);
        let mask = match &group.mask {
            Some(mask) => {
                let mut buffer = Target::new(u32::from(target.width), u32::from(target.height))?;
                self.items(&mut buffer, list, &mask.items, at)?;
                let pixels = buffer.finish();
                Some(match mask.kind {
                    MaskKind::Luminance => Mask::new_luminance(&pixels),
                    MaskKind::Alpha => Mask::new_alpha(&pixels),
                })
            }
            None => None,
        };
        // The filtered drawing, before the layer is pushed: its own buffer
        // is drawn by another engine context.
        let filtered = match &group.filter {
            Some(filter) => match self.filtered(target, list, group, filter, at)? {
                Some(result) => Some(result),
                // Nothing of the filter's region reaches the target.
                None => return Ok(()),
            },
            None => None,
        };
        // A crisp clip is moved onto whole pixels and pushed on the
        // target's own grid, as a crisp fill is.
        let crisp = group
            .clip
            .as_ref()
            .is_some_and(|c| c.edges == slideglance_draw::EdgeMode::Crisp);
        let clip = group.clip.as_ref().map(|clip| {
            let path = convert::path(&clip.path);
            if crisp { snapped(&path, at) } else { path }
        });
        let layered = clip.is_some() || mask.is_some() || opacity < 1.0;
        if layered {
            let ctx = &mut target.ctx;
            ctx.set_transform(if crisp { kurbo::Affine::IDENTITY } else { at });
            if let Some(c) = &group.clip {
                ctx.set_fill_rule(convert::fill_rule(c.rule));
                ctx.set_aliasing_threshold(crisp.then_some(CRISP));
            }
            ctx.push_layer(
                clip.as_ref(),
                None,
                (opacity < 1.0).then_some(opacity as f32),
                mask,
                None,
            );
            ctx.set_aliasing_threshold(None);
        }
        let drawn = match filtered {
            Some(result) => {
                let ctx = &mut target.ctx;
                ctx.set_transform(result.to_device);
                ctx.set_fill_rule(Fill::NonZero);
                ctx.set_paint_transform(kurbo::Affine::IDENTITY);
                ctx.set_paint(Image {
                    image: ImageSource::Pixmap(result.pixels),
                    sampler: ImageSampler {
                        x_extend: Extend::Pad,
                        y_extend: Extend::Pad,
                        // Pixel for pixel when the buffer lies on the
                        // target's grid; resampled when it is turned.
                        quality: if result.on_grid {
                            ImageQuality::Low
                        } else {
                            ImageQuality::Medium
                        },
                        alpha: 1.0,
                    },
                });
                ctx.fill_rect(&result.area);
                Ok(())
            }
            None => self.items(target, list, &group.items, at),
        };
        if layered {
            target.ctx.pop_layer();
        }
        drawn
    }
}
