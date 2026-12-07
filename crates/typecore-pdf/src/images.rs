//! Pictures: a JPEG's bytes as a `DCTDecode` stream, every other format
//! decoded by `typecore-image` and written as `FlateDecode` samples with
//! an `SMask` for alpha, and an SVG picture read into display list items:
//! a metafile played to SVG drawn in place as vectors, an `asvg:svgBlip`
//! drawn from them into a 300 dpi raster, as PowerPoint 16.114 writes each.
//!
//! A picture maps its source rectangle of pixels onto its destination:
//! the image is drawn whole through that map, cut to the destination, so
//! the pixels outside the source are cut away as the SVG writer's nested
//! viewport cuts them.

use std::sync::Arc;

use pdf_writer::{Content, Filter, Finish, Name, Ref};
use typecore_draw::{Affine, Alpha, DisplayList, ImageData, ImageFormat, Picture, Rect, SvgOrigin};
use typecore_image::{
    ImageError, SvgFonts, SvgPicture, decode, read_svg, reduced_size, unpremultiply,
};
use typecore_raster::{print_area, print_raster};

use crate::draw::{Walk, render_items};
use crate::error::PageError;
use crate::jpeg::{JpegInfo, probe_jpeg};
use crate::page::{Canvas, GroupColor, SoftMask, push_transform, write_form};
use crate::paths::emit_rect;
use crate::writer::{Writer, deflate};

/// A pixel count as the integer a stream dictionary takes.
fn dimension(pixels: u32) -> i32 {
    i32::try_from(pixels).unwrap_or(i32::MAX)
}

fn write_jpeg(writer: &mut Writer, data: &[u8], info: JpegInfo) -> Ref {
    let id = writer.alloc();
    let mut xobject = writer.pdf.image_xobject(id, data);
    xobject
        .width(dimension(info.width))
        .height(dimension(info.height))
        .bits_per_component(8)
        .interpolate(true)
        .filter(Filter::DctDecode);
    match info.components {
        1 => xobject.color_space().device_gray(),
        3 => xobject.color_space().device_rgb(),
        _ => xobject.color_space().device_cmyk(),
    }
    if info.adobe_inverted {
        xobject.decode([1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0]);
    }
    xobject.finish();
    id
}

/// Write 8-bit samples, gray or RGB, as a Flate image, with `alpha` as a
/// gray soft mask when given.
///
/// Every image this crate writes asks to be interpolated: `PowerPoint`'s
/// own PDF of a 48 x 32 px picture drawn eight times its size states
/// `/Interpolate true` and its page shows the samples blended
/// (`probes/pdf-output.pptx` slides 4 to 6), as resvg draws them for the
/// PNG, where an image without it is drawn as hard-edged blocks.
pub(crate) fn write_samples(
    writer: &mut Writer,
    width: u32,
    height: u32,
    gray: bool,
    samples: &[u8],
    alpha: Option<&[u8]>,
) -> Ref {
    let smask_id = alpha.map(|alpha| {
        let id = writer.alloc();
        let deflated = deflate(alpha);
        let mut mask = writer.pdf.image_xobject(id, &deflated);
        mask.width(dimension(width))
            .height(dimension(height))
            .bits_per_component(8)
            .interpolate(true)
            .filter(Filter::FlateDecode);
        mask.color_space().device_gray();
        mask.finish();
        id
    });

    let id = writer.alloc();
    let deflated = deflate(samples);
    let mut xobject = writer.pdf.image_xobject(id, &deflated);
    xobject
        .width(dimension(width))
        .height(dimension(height))
        .bits_per_component(8)
        .interpolate(true)
        .filter(Filter::FlateDecode);
    if gray {
        xobject.color_space().device_gray();
    } else {
        xobject.color_space().device_rgb();
    }
    if let Some(smask_id) = smask_id {
        xobject.s_mask(smask_id);
    }
    xobject.finish();
    id
}

/// Decoded pixels written as samples: gray when every pixel is gray,
/// RGB otherwise, with an alpha mask when any pixel is not opaque.
fn write_pixels(writer: &mut Writer, width: u32, height: u32, rgba: &[u8]) -> Ref {
    let gray = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| p[0] == p[1] && p[1] == p[2]);
    let opaque = rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let samples: Vec<u8> = if gray {
        rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect()
    } else {
        rgba.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect()
    };
    let alpha: Option<Vec<u8>> =
        (!opaque).then(|| rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect());
    write_samples(writer, width, height, gray, &samples, alpha.as_deref())
}

/// The image object for `image`, with its size in pixels: a JPEG's bytes
/// under `DCTDecode` when its frame is one `DCTDecode` reads and the decoder
/// takes it whole; otherwise its decoded samples, straight alpha. A JPEG past
/// the decoder's budget is written reduced, as PowerPoint 16.114's PDF holds a
/// 6000 by 4000 one at 3000 by 2000 (`testing/powerpoint-probes/pictures-text`,
/// `big`).
pub(crate) fn image_object(
    writer: &mut Writer,
    image: &ImageData,
) -> Result<(Ref, u32, u32), ImageError> {
    if image.format == ImageFormat::Jpeg
        && let Ok(info) = probe_jpeg(&image.bytes)
        && reduced_size(info.width, info.height) == Some((info.width, info.height))
    {
        return Ok((
            write_jpeg(writer, &image.bytes, info),
            info.width,
            info.height,
        ));
    }
    let straight: Vec<u8>;
    let (width, height, rgba): (u32, u32, &[u8]) = match image.format {
        ImageFormat::Rgba8(Alpha::Straight) => (image.width, image.height, &image.bytes),
        ImageFormat::Rgba8(Alpha::Premultiplied) => {
            straight = image
                .bytes
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(unpremultiply)
                .collect();
            (image.width, image.height, &straight)
        }
        _ => {
            let pixels = decode(image)?;
            straight = pixels.to_rgba8();
            (pixels.width, pixels.height, &straight)
        }
    };
    let id = write_pixels(writer, width, height, rgba);
    // A picture past the decoder's budget is decoded reduced and drawn over
    // its own size, which its source rectangle is measured in.
    let reduced = (width, height) != (image.width, image.height)
        && reduced_size(image.width, image.height) == Some((width, height));
    if reduced {
        return Ok((id, image.width, image.height));
    }
    Ok((id, width, height))
}

/// Draw one picture under `at`, its image one of `scope`'s.
pub(crate) fn render_picture(
    picture: &Picture,
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let Some(image) = scope.image(picture.image()) else {
        // `validate` confirmed every picture names an image of its list.
        return Ok(());
    };
    let dest = picture.dest();
    let source = picture.source_in(image);
    // Image pixels to user space: the source rectangle onto the destination.
    let place = Affine::translate(dest.x, dest.y)
        .then(Affine::scale(
            dest.width / source.width,
            dest.height / source.height,
        ))
        .then(Affine::translate(-source.x, -source.y));
    let opacity = picture.opacity.get() as f32;
    if image.format.is_svg() {
        return svg_picture(image, picture, at, place, opacity, canvas, walk);
    }
    let key = (
        Arc::as_ptr(&image.bytes).cast::<u8>() as usize,
        image.bytes.len(),
    );
    if image.format == ImageFormat::Unread || walk.writer.unread.contains(&key) {
        unshown_box(dest, at, &mut canvas.content);
        walk.lose_picture();
        return Ok(());
    }
    let (id, width, height) = match walk.writer.images.get(&key) {
        Some(found) => *found,
        None => match image_object(walk.writer, image) {
            Ok(made) => {
                walk.writer.images.insert(key, made);
                made
            }
            // A picture that does not decode is drawn as a box, and the export goes on.
            Err(_) => {
                walk.writer.unread.insert(key);
                unshown_box(dest, at, &mut canvas.content);
                walk.lose_picture();
                return Ok(());
            }
        },
    };
    let name = canvas.x_object(id);
    let gs = (opacity < 1.0).then(|| {
        canvas.ext_g_state(
            walk.writer,
            opacity,
            opacity,
            pdf_writer::types::BlendMode::Normal,
            None,
        )
    });
    let content = &mut canvas.content;
    push_transform(content, at);
    emit_rect(dest, None, content);
    content.clip_nonzero().end_path();
    if let Some(gs) = gs {
        content.set_parameters(Name(gs.as_bytes()));
    }
    let [a, b, c, d, e, f] = place.matrix().map(|v| v as f32);
    content.transform([a, b, c, d, e, f]);
    let (w, h) = (width as f32, height as f32);
    // An image XObject fills the unit square, its top row at y = 1.
    content.transform([w, 0.0, 0.0, -h, 0.0, h]);
    content.x_object(Name(name.as_bytes()));
    content.restore_state();
    Ok(())
}

/// The width of the border round a picture that cannot be shown, in points.
const UNSHOWN_BORDER_PT: f64 = 1.0;

/// A picture that cannot be shown, at `dest` under `at`: a white box with a black border of
/// one point inside it, as PowerPoint 16.114 writes such a picture into its PDF (measured, with
/// its icon and words, which this writer does not draw).
fn unshown_box(dest: Rect, at: Affine, content: &mut Content) {
    push_transform(content, at);
    emit_rect(dest, None, content);
    content.set_fill_rgb(1.0, 1.0, 1.0);
    content.fill_nonzero();
    // One point on the page, whatever scale `at` places the box at.
    let [a, b, c, d, _, _] = at.matrix();
    let scale = (a * d - b * c).abs().sqrt();
    let width = if scale > 0.0 {
        UNSHOWN_BORDER_PT / scale
    } else {
        UNSHOWN_BORDER_PT
    };
    let half = width / 2.0;
    if dest.width > width && dest.height > width {
        let inner = Rect::new(
            dest.x + half,
            dest.y + half,
            dest.width - width,
            dest.height - width,
        );
        emit_rect(inner, None, content);
        content.set_stroke_rgb(0.0, 0.0, 0.0);
        content.set_line_width(width as f32);
        content.stroke();
    }
    content.restore_state();
}

/// An SVG picture: an `asvg:svgBlip` as its print raster ([`printed_svg`]),
/// otherwise its own list's items drawn through `place`, cut to the
/// destination, faded by the picture's opacity as one transparency group.
fn svg_picture(
    image: &ImageData,
    picture: &Picture,
    at: Affine,
    place: Affine,
    opacity: f32,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let svg = walk.svg_picture(image)?;
    if image.format == ImageFormat::Svg(SvgOrigin::Blip)
        && printed_svg(image, &svg, picture, at, place, opacity, canvas, walk)?
    {
        return Ok(());
    }
    let dest = picture.dest();
    canvas.content.save_state();
    emit_rect(dest, Some(at), &mut canvas.content);
    canvas.content.clip_nonzero().end_path();
    if opacity < 1.0 {
        let mut inner = Canvas::new(canvas.base);
        render_items(&svg.list.items, &svg.list, at.then(place), &mut inner, walk)?;
        let bbox = crate::page::pdf_rect(at.covering(dest));
        let form = write_form(walk.writer, inner, bbox, GroupColor::Parent);
        let gs = canvas.ext_g_state(
            walk.writer,
            opacity,
            opacity,
            pdf_writer::types::BlendMode::Normal,
            None::<SoftMask>,
        );
        let name = canvas.x_object(form);
        canvas
            .content
            .set_parameters(Name(gs.as_bytes()))
            .x_object(Name(name.as_bytes()));
    } else {
        render_items(&svg.list.items, &svg.list, at.then(place), canvas, walk)?;
    }
    canvas.content.restore_state();
    Ok(())
}

/// An `asvg:svgBlip` picture as PowerPoint writes it into its PDF: the part of
/// the picture that shows on the page, drawn by `typecore-raster` into
/// the raster `print_area` gives on the page's 300 dpi grid (so a picture in
/// a group lands on the grid the slide's origin starts, as PowerPoint 16.114
/// placed a 600 by 450 px box at 180, 120 as 1876 by 1407 pixels from 562,
/// 375), placed back on the page and cut to the destination; one image
/// object for each raster however often it is placed. False, with nothing
/// written, when the raster would take the export past its print budget
/// (`PRINT_BUDGET`): the caller writes the picture as vectors.
#[allow(clippy::too_many_arguments)]
fn printed_svg(
    image: &ImageData,
    svg: &SvgPicture,
    picture: &Picture,
    at: Affine,
    place: Affine,
    opacity: f32,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<bool, PageError> {
    let dest = picture.dest();
    // The image's pixels to the page, and what of the picture can show: its
    // destination on the page.
    let on_page = at.then(place);
    let Some(visible) = intersection(at.covering(dest), walk.page) else {
        return Ok(true);
    };
    let laid = on_page.covering(svg.list.bounds());
    let Some(area) = print_area(laid, visible) else {
        return Ok(true);
    };
    let pixels = u64::from(area.width) * u64::from(area.height);
    if walk.writer.print_pixels + pixels > walk.writer.print_budget {
        return Ok(false);
    }
    let Some(printed) =
        print_raster(image, svg, walk.faces, on_page, visible).map_err(PageError::Raster)?
    else {
        return Ok(true);
    };
    let print = printed.print;
    let id = match walk.writer.prints.get(&printed.key) {
        Some(id) => *id,
        None => {
            walk.writer.print_pixels += pixels;
            let raster = &printed.raster;
            let id = write_pixels(
                walk.writer,
                raster.width(),
                raster.height(),
                &raster.straight(),
            );
            walk.writer.prints.insert(printed.key, id);
            id
        }
    };
    let name = canvas.x_object(id);
    let gs = (opacity < 1.0).then(|| {
        canvas.ext_g_state(
            walk.writer,
            opacity,
            opacity,
            pdf_writer::types::BlendMode::Normal,
            None,
        )
    });
    let content = &mut canvas.content;
    content.save_state();
    emit_rect(dest, Some(at), content);
    content.clip_nonzero().end_path();
    if let Some(gs) = gs {
        content.set_parameters(Name(gs.as_bytes()));
    }
    // The raster covers its box on the page's print grid; an image XObject
    // fills the unit square, its top row at y = 1.
    let k = print.scale;
    let (x, y) = ((print.x / k) as f32, (print.y / k) as f32);
    let (w, h) = (
        (f64::from(print.width) / k) as f32,
        (f64::from(print.height) / k) as f32,
    );
    content.transform([w, 0.0, 0.0, -h, x, y + h]);
    content.x_object(Name(name.as_bytes()));
    content.restore_state();
    Ok(true)
}

/// The part `a` and `b` share; `None` when it has no area.
fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (
        (a.x + a.width).min(b.x + b.width),
        (a.y + a.height).min(b.y + b.height),
    );
    (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

/// `image` read as an SVG document into a display list the size its
/// picture states, its text set in `fonts`.
pub(crate) fn read_svg_picture(
    image: &ImageData,
    fonts: &SvgFonts,
) -> Result<SvgPicture, ImageError> {
    read_svg(
        &image.bytes,
        f64::from(image.width.max(1)),
        f64::from(image.height.max(1)),
        fonts,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An 8 by 8 JPEG a real encoder wrote (`typecore-image`'s fixture).
    fn encoded_jpeg() -> Vec<u8> {
        include_bytes!("../../typecore-image/testdata/flat-8x8.jpg").to_vec()
    }

    fn written(image: &ImageData) -> (Vec<u8>, u32, u32) {
        let mut writer = Writer::new();
        let (_, width, height) = image_object(&mut writer, image).expect("written");
        (writer.pdf.finish(), width, height)
    }

    /// A JPEG past the budget is not passed through: its reduced samples are written.
    #[test]
    fn a_jpeg_past_the_budget_is_written_reduced() {
        let mut big = encoded_jpeg();
        let at = big
            .windows(2)
            .position(|w| w == [0xFF, 0xC0])
            .expect("a frame header");
        big[at + 5..at + 7].copy_from_slice(&4000u16.to_be_bytes());
        big[at + 7..at + 9].copy_from_slice(&6000u16.to_be_bytes());
        let image = ImageData {
            format: ImageFormat::Jpeg,
            bytes: Arc::from(big),
            width: 6000,
            height: 4000,
        };
        let (pdf, width, height) = written(&image);
        assert_eq!((width, height), (6000, 4000));
        assert!(pdf.windows(11).any(|w| w == b"/Width 3000"));
        assert!(!pdf.windows(10).any(|w| w == b"/DCTDecode"));
    }

    #[test]
    fn a_picture_decoded_reduced_is_drawn_over_its_own_size() {
        // A grey PNG of 4097 by 3072, past the decoder's budget: written at 2049 by 1536,
        // its image object placed over the picture's own size.
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, 4097, 3072);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_compression(png::Compression::Fastest);
            let mut writer = encoder.write_header().expect("a header");
            let mut stream = writer.stream_writer().expect("a stream");
            let row = vec![90u8; 4097];
            for _ in 0..3072 {
                std::io::Write::write_all(&mut stream, &row).expect("a row");
            }
            stream.finish().expect("the end");
        }
        let image = ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(png),
            width: 4097,
            height: 3072,
        };
        let (pdf, width, height) = written(&image);
        assert_eq!((width, height), (4097, 3072));
        assert!(pdf.windows(11).any(|w| w == b"/Width 2049"));
    }

    #[test]
    fn a_jpeg_keeps_its_bytes_and_another_picture_is_decoded() {
        let jpeg = ImageData {
            format: ImageFormat::Jpeg,
            bytes: Arc::from(encoded_jpeg()),
            width: 8,
            height: 8,
        };
        let (pdf, width, height) = written(&jpeg);
        assert_eq!((width, height), (8, 8));
        assert!(pdf.windows(10).any(|w| w == b"/DCTDecode"));
        // A JPEG the sniffer refuses (its frame rewritten as lossless)
        // goes to the decoder, which refuses it too: a picture no decoder
        // reads fails its page rather than vanishing.
        let mut lossless = encoded_jpeg();
        if let Some(at) = lossless.windows(2).position(|w| w == [0xFF, 0xC0]) {
            lossless[at + 1] = 0xC3;
        }
        let refused = ImageData {
            bytes: Arc::from(lossless),
            ..jpeg
        };
        assert!(image_object(&mut Writer::new(), &refused).is_err());
        // An arithmetic coded JPEG, which `DCTDecode` does not read, is decoded and written
        // as samples (PowerPoint draws it: frames-and-pictures, jpeg).
        let arithmetic = ImageData {
            bytes: Arc::from(
                &include_bytes!("../../typecore-image/testdata/jpeg-processes/arithmetic.jpg")[..],
            ),
            width: 64,
            height: 64,
            ..jpeg
        };
        let (pdf, width, height) = written(&arithmetic);
        assert_eq!((width, height), (64, 64));
        assert!(pdf.windows(12).any(|w| w == b"/FlateDecode"));
        assert!(!pdf.windows(10).any(|w| w == b"/DCTDecode"));
        let pixels = ImageData::rgba8(
            2,
            1,
            Alpha::Premultiplied,
            Arc::from(&[128u8, 0, 0, 128, 0, 0, 255, 255][..]),
        )
        .expect("pixels");
        let (pdf, width, height) = written(&pixels);
        assert_eq!((width, height), (2, 1));
        assert!(pdf.windows(12).any(|w| w == b"/FlateDecode"));
        assert!(!pdf.windows(10).any(|w| w == b"/DCTDecode"));
        assert!(
            pdf.windows(6).any(|w| w == b"/SMask"),
            "a translucent pixel asks for a mask"
        );
    }
}
