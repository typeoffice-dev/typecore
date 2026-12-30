//! Groups: items drawn together, then filtered, clipped, masked and faded
//! in that order, as the display list states.
//!
//! A clip, a mask, an opacity and an addition are one engine layer, and so is a group that adds one of
//! its items to the others. A mask's items are
//! drawn first into a buffer the size of the target, whose luminance or
//! alpha the layer multiplies by. A filtered group's items are drawn into
//! a buffer of their own and filtered there ([`crate::filter`]); the result
//! is drawn into the layer as a picture.

use typecore_draw::{Compose, DisplayList, Group, MaskKind};
use vello_cpu::kurbo;
use vello_cpu::peniko::{self, BlendMode, Extend, Fill, ImageQuality, ImageSampler, Mix};
use vello_cpu::{Image, ImageSource, Mask};

use crate::canvas::{CRISP, Painter, Target, snapped};
use crate::convert;
use crate::curves::cut;
use crate::error::RasterError;
use crate::outline::{Fit, line_fit};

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
        // A group moved with a line takes the line's fit for its mask and
        // its items, the fit of an enclosing one giving way to it.
        let outer = self.fit;
        if let Some(snap) = &group.snap {
            let path = convert::path(&snap.path);
            let frame = snap
                .frame
                .map(|f| kurbo::Rect::new(f.x, f.y, f.right(), f.bottom()));
            self.fit = line_fit(snap.edges, &path, snap.width, at, frame);
        }
        // A line's mask and its open arrowheads widen as the line does,
        // an arrowhead keeping its tip on the line's end.
        let mask_fit = match (&group.snap, self.fit) {
            (Some(snap), Some(fit)) => {
                let widened = fit.widened(snap.width, true);
                self.fit = Some(widened);
                Some(fit.widened(snap.width, false))
            }
            (_, fit) => fit,
        };
        let drawn = self.group_items(target, list, group, at, (opacity, mask_fit));
        self.fit = outer;
        drawn
    }

    /// The group's mask, filter, clip and items through `at`, its mask
    /// drawn by `mask_fit`.
    fn group_items(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        group: &Group,
        at: kurbo::Affine,
        (opacity, mask_fit): (f64, Option<Fit>),
    ) -> Result<(), RasterError> {
        let mask = match &group.mask {
            Some(mask) => {
                let mut buffer = Target::new(u32::from(target.width), u32::from(target.height))?;
                let fit = std::mem::replace(&mut self.fit, mask_fit);
                let drawn = self.items(&mut buffer, list, &mask.items, at);
                self.fit = fit;
                drawn?;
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
            .is_some_and(|c| c.edges == typecore_draw::EdgeMode::Crisp);
        let clip_at = self.moved(at);
        let clip = group.clip.as_ref().map(|clip| {
            let path = convert::path(&clip.path);
            let (path, at) = if crisp {
                (snapped(&path, clip_at), kurbo::Affine::IDENTITY)
            } else {
                (path, clip_at)
            };
            cut(&path, at, (target.width, target.height)).into_owned()
        });
        let added = group.compose == Compose::Plus;
        let apart = mask.is_some() || opacity < 1.0 || added || group.adds();
        // A crisp clip cuts on whole pixels, item by item as well as all of them together: a group
        // that is only cut needs no layer, where the colour of a pixel would be rounded once more.
        let only_cut = crisp && !apart;
        let layered = !only_cut && (apart || clip.is_some());
        if layered || only_cut {
            let ctx = &mut target.ctx;
            ctx.set_transform(if crisp {
                kurbo::Affine::IDENTITY
            } else {
                clip_at
            });
            if let Some(c) = &group.clip {
                ctx.set_fill_rule(convert::fill_rule(c.rule));
                ctx.set_aliasing_threshold(crisp.then_some(CRISP));
            }
            match &clip {
                Some(clip) if only_cut => ctx.push_clip_path(clip),
                _ => ctx.push_layer(
                    clip.as_ref(),
                    added.then_some(BlendMode::new(Mix::Normal, peniko::Compose::Plus)),
                    (opacity < 1.0).then_some(opacity as f32),
                    mask,
                    None,
                ),
            }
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
        if only_cut {
            target.ctx.pop_clip();
        } else if layered {
            target.ctx.pop_layer();
        }
        drawn
    }
}
