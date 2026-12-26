//! Pictures: an image's source rectangle mapped onto its destination.
//!
//! An encoded image is decoded by `typecore-image` once per call and
//! premultiplied into the engine's pixels, within the amount the pictures of a page have
//! together (`typecore_image::PictureWork`). An SVG picture is read into a
//! display list of its own there and its items are drawn through the same
//! walk, cut to the destination, so its edges and fills are the engine's
//! like everything else on the slide.

use std::sync::Arc;

use typecore_draw::{Alpha, DisplayList, ImageData, ImageFormat, Picture, Rect};
use typecore_image::{ImageError, SvgPicture};
use typecore_image::{Samples, decode_within, read_svg_within, reduced_size, sixteen_to_eight};
use vello_cpu::color::PremulRgba8;
use vello_cpu::kurbo;
use vello_cpu::peniko::{Color, Extend, Fill, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, Pixmap};

use crate::canvas::{
    Painter, Target, bytes_key, premultiplied_pixmap, premultiplied_pixmap_of_bytes,
};
use crate::convert;
use crate::error::RasterError;
use crate::image_cache::compact;
use crate::output::UndrawnPicture;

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
        if image.format.is_svg() {
            let svg = match self.svg(image) {
                Ok(svg) => svg,
                // A document that does not read leaves the rest of the page drawn too.
                Err(error) => {
                    self.undrawn_box(target, dest, at, error);
                    return Ok(());
                }
            };
            return self.svg_picture(target, &svg, picture, at, place, opacity);
        }
        let pixmap = match self.pixmap(image) {
            Ok(pixmap) => pixmap,
            // A picture whose file does not decode leaves the rest of the page drawn: its frame
            // is a white box the host marks as a picture that cannot be shown, as PowerPoint
            // 16.114 draws one (measured).
            Err(RasterError::Image(error)) => {
                self.undrawn_box(target, dest, at, error);
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        // A picture past the decoder's budget is decoded reduced: its pixels
        // stretched back over the picture's own size.
        let reduced = kurbo::Affine::scale_non_uniform(
            f64::from(image.width.max(1)) / f64::from(pixmap.width().max(1)),
            f64::from(image.height.max(1)) / f64::from(pixmap.height().max(1)),
        );
        let ctx = &mut target.ctx;
        ctx.set_transform(at);
        ctx.set_fill_rule(Fill::NonZero);
        // The engine refuses an image paint with an alpha of its own
        // (it panics), so a faded picture is drawn in an opacity layer.
        let faded = opacity < 1.0;
        if faded {
            ctx.push_opacity_layer(opacity);
        }
        ctx.set_paint_transform(place * reduced);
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

    /// `image` read as an SVG document on first use, and within what the page has left to be drawn
    /// again. One that does not read is tried once.
    fn svg(&mut self, image: &ImageData) -> Result<Arc<SvgPicture>, ImageError> {
        let key = bytes_key(&image.bytes);
        if let Some(svg) = self.svgs.get(&key) {
            return match self.work.draw_again(svg) {
                true => Ok(svg.clone()),
                false => Err(ImageError::Malformed(String::new())),
            };
        }
        if let Some(error) = self.failed.get(&key) {
            return Err(error.clone());
        }
        let fonts = self.svg_fonts();
        self.decoded += 1;
        let read = read_svg_within(
            &image.bytes,
            f64::from(image.width.max(1)),
            f64::from(image.height.max(1)),
            &fonts,
            &mut self.work,
        );
        match read {
            Ok(read) => {
                let read = Arc::new(read);
                self.svgs.insert(key, read.clone());
                Ok(read)
            }
            Err(error) => {
                let error = compact(error);
                self.failed.insert(key, error.clone());
                Err(error)
            }
        }
    }

    /// The SVG picture `svg`: its own list's items drawn through `place`, cut to
    /// the destination and faded by the picture's opacity.
    fn svg_picture(
        &mut self,
        target: &mut Target,
        svg: &SvgPicture,
        picture: &Picture,
        at: kurbo::Affine,
        place: kurbo::Affine,
        opacity: f32,
    ) -> Result<(), RasterError> {
        self.lose(&svg.losses);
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

    /// The white box a picture that does not decode leaves at `dest`, and its frame on the
    /// target kept for the host.
    fn undrawn_box(
        &mut self,
        target: &mut Target,
        dest: Rect,
        at: kurbo::Affine,
        error: ImageError,
    ) {
        let ctx = &mut target.ctx;
        ctx.set_transform(at);
        ctx.set_fill_rule(Fill::NonZero);
        ctx.set_paint(Color::WHITE);
        ctx.fill_rect(&convert::rect(dest));
        let frame = at.transform_rect_bbox(convert::rect(dest));
        self.undrawn.push(UndrawnPicture {
            frame: [frame.x0, frame.y0, frame.width(), frame.height()],
            error,
        });
    }

    /// `image`'s pixels, premultiplied, decoded on first use. A picture that does not decode
    /// is tried once: the call and the cache keep why.
    fn pixmap(&mut self, image: &ImageData) -> Result<Arc<Pixmap>, RasterError> {
        let key = bytes_key(&image.bytes);
        if let Some(pixmap) = self.pixmaps.get(&key) {
            return Ok(pixmap.clone());
        }
        if let Some(error) = self.failed.get(&key) {
            return Err(RasterError::Image(error.clone()));
        }
        // The page's amount is taken before the caller's cache is asked, so that a page drawn
        // again leaves out what it left out before.
        let Some(most) = self.work.open(image.width, image.height) else {
            let error = ImageError::TooLarge {
                width: image.width,
                height: image.height,
            };
            self.failed.insert(key, error.clone());
            return Err(RasterError::Image(error));
        };
        // The cache holds each picture as it decodes by itself.
        let by_itself = reduced_size(image.width, image.height)
            .is_none_or(|(w, h)| u64::from(w) * u64::from(h) <= most);
        let cached = self
            .cache
            .filter(|_| by_itself)
            .map(|cache| (cache, cache.key(image)));
        if let Some(pixmap) = cached.as_ref().and_then(|(cache, k)| cache.get(k)) {
            self.hold(key, &pixmap);
            return Ok(pixmap);
        }
        if let Some(error) = cached.as_ref().and_then(|(cache, k)| cache.failed(k)) {
            self.failed.insert(key, error.clone());
            return Err(RasterError::Image(error));
        }
        let pixmap = match premultiplied(image, most) {
            Ok(pixmap) => Arc::new(pixmap),
            Err(RasterError::Image(error)) => {
                let error = compact(error);
                self.decoded += 1;
                self.failed.insert(key, error.clone());
                if let Some((cache, k)) = cached {
                    cache.fail(k, error.clone());
                }
                return Err(RasterError::Image(error));
            }
            Err(e) => return Err(e),
        };
        self.decoded += 1;
        self.hold(key, &pixmap);
        if let Some((cache, k)) = cached {
            cache.put(k, pixmap.clone());
        }
        Ok(pixmap)
    }

    /// Keeps `pixmap` for the pictures of the same bytes that follow.
    fn hold(&mut self, key: (usize, usize), pixmap: &Arc<Pixmap>) {
        self.work
            .hold(pixmap.width().into(), pixmap.height().into());
        self.pixmaps.insert(key, pixmap.clone());
    }
}

/// `image` decoded into premultiplied engine pixels, `most` of them at most.
pub(crate) fn premultiplied(image: &ImageData, most: u64) -> Result<Pixmap, RasterError> {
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
            let pixels = decode_within(image, most)?;
            let (width, height) = (pixels.width, pixels.height);
            let data = match pixels.samples {
                // Eight bits a channel are premultiplied where they lie: a picture
                // whose every alpha is 255 is its own premultiplied pixels (a
                // colour times 255, plus 127, over 255 is the colour), a JPEG or a
                // PNG with no alpha among them, and costs no pass but the check.
                Samples::Eight(samples) => {
                    return eight_bit_pixmap(samples, width, height);
                }
                // Sixteen bits rounded to eight before the multiply, as
                // the SVG writer's PNG and every 8-bit compositor hold them.
                Samples::Sixteen(v) => v
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|px| premultiply([px[0], px[1], px[2], px[3]].map(sixteen_to_eight)))
                    .collect(),
            };
            (width, height, data)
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

/// The pixmap of straight RGBA `samples`, eight bits a channel, premultiplied: in place where
/// some pixel is not opaque, as they are where every pixel is.
pub(crate) fn eight_bit_pixmap(
    mut samples: Vec<u8>,
    width: u32,
    height: u32,
) -> Result<Pixmap, RasterError> {
    let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err(RasterError::TooLarge {
            width: u64::from(width),
            height: u64::from(height),
        });
    };
    samples.truncate(samples.len() / 4 * 4);
    let opaque = samples.as_chunks::<4>().0.iter().all(|px| px[3] == 255);
    if !opaque {
        for px in samples.as_chunks_mut::<4>().0 {
            let p = premultiply([px[0], px[1], px[2], px[3]]);
            *px = [p.r, p.g, p.b, p.a];
        }
    }
    Ok(premultiplied_pixmap_of_bytes(samples, w, h, !opaque))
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
