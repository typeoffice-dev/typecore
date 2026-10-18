//! Pictures: an image's source rectangle mapped onto its destination.
//!
//! An encoded image is decoded by `slideglance-image` once per call and
//! premultiplied into the engine's pixels. An SVG picture is read into a
//! display list of its own there and its items are drawn through the same
//! walk, cut to the destination, so its edges and fills are the engine's
//! like everything else on the slide.

use std::sync::Arc;

use slideglance_draw::{Alpha, DisplayList, ImageData, ImageFormat, Picture};
use slideglance_image::{Samples, SvgPicture, decode, read_svg, sixteen_to_eight};
use vello_cpu::color::PremulRgba8;
use vello_cpu::kurbo;
use vello_cpu::peniko::{Extend, Fill, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, Pixmap};

use crate::canvas::{Painter, Target, bytes_key, premultiplied_pixmap};
use crate::convert;
use crate::error::RasterError;

impl Painter<'_> {
    pub(crate) fn picture(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        picture: &Picture,
        at: kurbo::Affine,
    ) -> Result<(), RasterError> {
        let Some(image) = list.image(picture.image()) else {
            // `validate` confirmed every picture names an image of its list.
            return Ok(());
        };
        let dest = picture.dest();
        let source = picture.source_in(image);
        // Image pixels to user space: the source rectangle onto the
        // destination.
        let place = kurbo::Affine::translate((dest.x, dest.y))
            * kurbo::Affine::scale_non_uniform(
                dest.width / source.width,
                dest.height / source.height,
            )
            * kurbo::Affine::translate((-source.x, -source.y));
        let opacity = picture.opacity.get() as f32;
        if image.format == ImageFormat::Svg {
            return self.svg_picture(target, image, picture, at, place, opacity);
        }
        let pixmap = self.pixmap(image)?;
        let ctx = &mut target.ctx;
        ctx.set_transform(at);
        ctx.set_fill_rule(Fill::NonZero);
        // The engine refuses an image paint with an alpha of its own
        // (it panics), so a faded picture is drawn in an opacity layer.
        let faded = opacity < 1.0;
        if faded {
            ctx.push_opacity_layer(opacity);
        }
        ctx.set_paint_transform(place);
        ctx.set_paint(Image {
            image: ImageSource::Pixmap(pixmap),
            sampler: ImageSampler {
                x_extend: Extend::Pad,
                y_extend: Extend::Pad,
                quality: ImageQuality::Medium,
                alpha: 1.0,
            },
        });
        ctx.fill_rect(&convert::rect(dest));
        if faded {
            ctx.pop_layer();
        }
        Ok(())
    }

    /// An SVG picture: its own list's items drawn through `place`, cut to
    /// the destination and faded by the picture's opacity.
    fn svg_picture(
        &mut self,
        target: &mut Target,
        image: &ImageData,
        picture: &Picture,
        at: kurbo::Affine,
        place: kurbo::Affine,
        opacity: f32,
    ) -> Result<(), RasterError> {
        let key = bytes_key(&image.bytes);
        let svg = match self.svgs.get(&key) {
            Some(svg) => svg.clone(),
            None => {
                let fonts = self.svg_fonts();
                let read = read_svg(
                    &image.bytes,
                    f64::from(image.width.max(1)),
                    f64::from(image.height.max(1)),
                    &fonts,
                )?;
                let read = Arc::new(read);
                self.decoded += 1;
                self.svgs.insert(key, read.clone());
                read
            }
        };
        self.lose(&svg.losses);
        if svg.filtered {
            return self.printed_svg(target, image, &svg, picture, at, place, opacity);
        }
        let ctx = &mut target.ctx;
        ctx.set_transform(at);
        ctx.set_fill_rule(Fill::NonZero);
        ctx.push_layer(
            Some(&convert::rect_path(picture.dest())),
            None,
            (opacity < 1.0).then_some(opacity),
            None,
            None,
        );
        let drawn = self.items(target, &svg.list, &svg.list.items, at * place);
        target.ctx.pop_layer();
        drawn
    }

    /// A filtered SVG picture as PowerPoint draws it: the whole picture
    /// drawn into the raster [`crate::print_box`] gives for the box `place`
    /// lays its image on, and that raster placed back on that box like a
    /// decoded picture, cut to the destination.
    #[allow(clippy::too_many_arguments)]
    fn printed_svg(
        &mut self,
        target: &mut Target,
        image: &ImageData,
        svg: &SvgPicture,
        picture: &Picture,
        at: kurbo::Affine,
        place: kurbo::Affine,
        opacity: f32,
    ) -> Result<(), RasterError> {
        // The image's whole box on the slide: a cropped picture lays only
        // its source rectangle on the destination.
        let laid = place.transform_rect_bbox(convert::rect(svg.list.bounds()));
        let print = crate::print_box(laid.x0, laid.y0, laid.width(), laid.height());
        let pixmap = self.print_pixmap(image, svg, place, print)?;
        let dest = picture.dest();
        let to_slide =
            kurbo::Affine::scale(1.0 / print.scale) * kurbo::Affine::translate((print.x, print.y));
        let ctx = &mut target.ctx;
        ctx.set_transform(at);
        ctx.set_fill_rule(Fill::NonZero);
        let faded = opacity < 1.0;
        if faded {
            ctx.push_opacity_layer(opacity);
        }
        ctx.set_paint_transform(to_slide);
        ctx.set_paint(Image {
            image: ImageSource::Pixmap(pixmap),
            sampler: ImageSampler {
                x_extend: Extend::Pad,
                y_extend: Extend::Pad,
                quality: ImageQuality::Medium,
                alpha: 1.0,
            },
        });
        ctx.fill_rect(&convert::rect(dest));
        if faded {
            ctx.pop_layer();
        }
        Ok(())
    }

    /// `image`'s pixels, premultiplied, decoded on first use.
    fn pixmap(&mut self, image: &ImageData) -> Result<Arc<Pixmap>, RasterError> {
        let key = bytes_key(&image.bytes);
        if let Some(pixmap) = self.pixmaps.get(&key) {
            return Ok(pixmap.clone());
        }
        let pixmap = Arc::new(premultiplied(image)?);
        self.decoded += 1;
        self.pixmaps.insert(key, pixmap.clone());
        Ok(pixmap)
    }
}

/// `image` decoded into premultiplied engine pixels.
fn premultiplied(image: &ImageData) -> Result<Pixmap, RasterError> {
    let (width, height, data): (u32, u32, Vec<PremulRgba8>) = match image.format {
        ImageFormat::Rgba8(Alpha::Premultiplied) => (
            image.width,
            image.height,
            image
                .bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|px| PremulRgba8 {
                    r: px[0],
                    g: px[1],
                    b: px[2],
                    a: px[3],
                })
                .collect(),
        ),
        _ => {
            let pixels = decode(image)?;
            let data = match &pixels.samples {
                Samples::Eight(v) => v
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|px| premultiply([px[0], px[1], px[2], px[3]]))
                    .collect(),
                // Sixteen bits rounded to eight before the multiply, as
                // the SVG writer's PNG and every 8-bit compositor hold them.
                Samples::Sixteen(v) => v
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|px| premultiply([px[0], px[1], px[2], px[3]].map(sixteen_to_eight)))
                    .collect(),
            };
            (pixels.width, pixels.height, data)
        }
    };
    let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err(RasterError::TooLarge {
            width: u64::from(width),
            height: u64::from(height),
        });
    };
    let opaque = data.iter().all(|px| px.a == 255);
    Ok(premultiplied_pixmap(&data, w, h, !opaque))
}

/// A straight pixel premultiplied, each colour rounded to the nearest level.
fn premultiply(px: [u8; 4]) -> PremulRgba8 {
    let a = u16::from(px[3]);
    // At most 255 * 255 + 127, divided by 255: at most 255.
    let mul = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
    PremulRgba8 {
        r: mul(px[0]),
        g: mul(px[1]),
        b: mul(px[2]),
        a: px[3],
    }
}
