//! Pictures: a JPEG's bytes as a `DCTDecode` stream, every other format
//! decoded by `slideglance-image` and written as `FlateDecode` samples with
//! an `SMask` for alpha, and an SVG picture read into display list items
//! and drawn in place as vectors.
//!
//! A picture maps its source rectangle of pixels onto its destination:
//! the image is drawn whole through that map, cut to the destination, so
//! the pixels outside the source are cut away as the SVG writer's nested
//! viewport cuts them.

use std::sync::Arc;

use pdf_writer::{Filter, Finish, Name, Ref};
use slideglance_draw::{Affine, Alpha, DisplayList, ImageData, ImageFormat, Picture};
use slideglance_image::{ImageError, SvgPicture, decode, read_svg, unpremultiply};

use crate::draw::{Walk, render_items};
use crate::error::PageError;
use crate::page::{Canvas, GroupColor, SoftMask, push_transform, write_form};
use crate::paths::emit_rect;
use crate::writer::{Writer, deflate};

/// What a JPEG's header says about its samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct JpegInfo {
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// 1 (gray), 3 (YCbCr or RGB) or 4 (CMYK or YCCK).
    pub(crate) components: u8,
    /// An Adobe APP14 segment on a four-component image: Adobe writes
    /// those samples inverted, and the image's `/Decode` puts them back.
    pub(crate) adobe_inverted: bool,
}

/// Read the frame header of a JPEG without decoding it: the size, the
/// component count and whether Adobe wrote it.
///
/// Baseline and progressive frames (SOF0, SOF1, SOF2) with 8-bit samples
/// are what `DCTDecode` reads; anything else is refused.
pub(crate) fn probe_jpeg(data: &[u8]) -> Result<JpegInfo, String> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err("not a JPEG: no SOI marker".to_string());
    }
    let mut adobe = false;
    let mut i = 2;
    while i + 2 <= data.len() {
        if data[i] != 0xFF {
            return Err(format!("marker expected at byte {i}"));
        }
        let marker = data[i + 1];
        if marker == 0xFF {
            // A fill byte before the marker.
            i += 1;
            continue;
        }
        i += 2;
        match marker {
            // Standalone markers carry no length.
            0xD8 | 0x01 | 0xD0..=0xD7 => continue,
            0xD9 | 0xDA => return Err("no frame header before the scan".to_string()),
            _ => {}
        }
        if i + 2 > data.len() {
            return Err("truncated segment length".to_string());
        }
        let length = usize::from(u16::from_be_bytes([data[i], data[i + 1]]));
        if length < 2 || i + length > data.len() {
            return Err("truncated segment".to_string());
        }
        let segment = &data[i + 2..i + length];
        match marker {
            0xC0..=0xC2 => {
                if segment.len() < 6 {
                    return Err("truncated frame header".to_string());
                }
                let precision = segment[0];
                let height = u32::from(u16::from_be_bytes([segment[1], segment[2]]));
                let width = u32::from(u16::from_be_bytes([segment[3], segment[4]]));
                let components = segment[5];
                if precision != 8 {
                    return Err(format!("{precision}-bit JPEG samples are not supported"));
                }
                if width == 0 || height == 0 {
                    return Err("JPEG frame without a size".to_string());
                }
                if !matches!(components, 1 | 3 | 4) {
                    return Err(format!(
                        "JPEG with {components} components is not supported"
                    ));
                }
                return Ok(JpegInfo {
                    width,
                    height,
                    components,
                    adobe_inverted: adobe && components == 4,
                });
            }
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                return Err(format!(
                    "JPEG process SOF{} is not supported",
                    marker - 0xC0
                ));
            }
            0xEE if segment.starts_with(b"Adobe") => adobe = true,
            _ => {}
        }
        i += length;
    }
    Err("no frame header".to_string())
}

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
    let gray = rgba.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2]);
    let opaque = rgba.chunks_exact(4).all(|p| p[3] == 255);
    let samples: Vec<u8> = if gray {
        rgba.chunks_exact(4).map(|p| p[0]).collect()
    } else {
        rgba.chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect()
    };
    let alpha: Option<Vec<u8>> = (!opaque).then(|| rgba.chunks_exact(4).map(|p| p[3]).collect());
    write_samples(writer, width, height, gray, &samples, alpha.as_deref())
}

/// The image object for `image`, with its size in pixels: a JPEG's bytes
/// under `DCTDecode` when its frame is one `DCTDecode` reads; otherwise its
/// decoded samples, straight alpha.
pub(crate) fn image_object(
    writer: &mut Writer,
    image: &ImageData,
) -> Result<(Ref, u32, u32), ImageError> {
    if image.format == ImageFormat::Jpeg
        && let Ok(info) = probe_jpeg(&image.bytes)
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
                .chunks_exact(4)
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
    Ok((write_pixels(writer, width, height, rgba), width, height))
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
    if image.format == ImageFormat::Svg {
        return svg_picture(image, picture, at, place, opacity, canvas, walk);
    }
    let key = (
        Arc::as_ptr(&image.bytes).cast::<u8>() as usize,
        image.bytes.len(),
    );
    let (id, width, height) = match walk.writer.images.get(&key) {
        Some(found) => *found,
        None => {
            let made = image_object(walk.writer, image).map_err(PageError::Image)?;
            walk.writer.images.insert(key, made);
            made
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

/// An SVG picture: its own list's items drawn through `place`, cut to the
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

/// `image` read as an SVG document into a display list the size its
/// picture states, its text set in `fonts`.
pub(crate) fn read_svg_picture(
    image: &ImageData,
    fonts: &slideglance_image::SvgFonts,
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

    fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        let length = u16::try_from(payload.len() + 2).expect("short payload");
        let mut out = vec![0xFF, marker];
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn sof(marker: u8, precision: u8, width: u16, height: u16, components: u8) -> Vec<u8> {
        let mut payload = vec![precision];
        payload.extend_from_slice(&height.to_be_bytes());
        payload.extend_from_slice(&width.to_be_bytes());
        payload.push(components);
        // One byte triple per component, as a real header carries.
        for c in 0..components {
            payload.extend_from_slice(&[c + 1, 0x11, 0]);
        }
        segment(marker, &payload)
    }

    fn jpeg(segments: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        for s in segments {
            out.extend_from_slice(s);
        }
        out.extend_from_slice(&[0xFF, 0xDA, 0, 2, 0xFF, 0xD9]);
        out
    }

    /// An 8 by 8 JPEG a real encoder wrote (`slideglance-image`'s fixture).
    fn encoded_jpeg() -> Vec<u8> {
        include_bytes!("../../slideglance-image/testdata/flat-8x8.jpg").to_vec()
    }

    #[test]
    fn reads_a_baseline_rgb_frame() {
        let app0 = segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        let data = jpeg(&[app0, sof(0xC0, 8, 4, 3, 3)]);
        assert_eq!(
            probe_jpeg(&data),
            Ok(JpegInfo {
                width: 4,
                height: 3,
                components: 3,
                adobe_inverted: false
            })
        );
    }

    #[test]
    fn adobe_cmyk_is_marked_inverted_and_progressive_is_read() {
        let app14 = segment(0xEE, b"Adobe\0\x64\0\0\0\0\x02");
        let data = jpeg(&[app14, sof(0xC2, 8, 10, 20, 4)]);
        let info = probe_jpeg(&data).expect("a header");
        assert_eq!((info.width, info.height, info.components), (10, 20, 4));
        assert!(info.adobe_inverted);
        // The same marker on a three-component image inverts nothing.
        let app14 = segment(0xEE, b"Adobe\0\x64\0\0\0\0\x01");
        let data = jpeg(&[app14, sof(0xC0, 8, 10, 20, 3)]);
        assert!(!probe_jpeg(&data).expect("a header").adobe_inverted);
    }

    #[test]
    fn refuses_what_dct_decode_cannot_read() {
        assert!(
            probe_jpeg(&jpeg(&[sof(0xC3, 8, 4, 3, 3)]))
                .expect_err("lossless")
                .contains("SOF3")
        );
        assert!(
            probe_jpeg(&jpeg(&[sof(0xC0, 12, 4, 3, 3)]))
                .expect_err("12-bit")
                .contains("12-bit")
        );
        assert!(
            probe_jpeg(&jpeg(&[sof(0xC0, 8, 4, 3, 2)]))
                .expect_err("two components")
                .contains("components")
        );
        assert!(
            probe_jpeg(&jpeg(&[]))
                .expect_err("no frame")
                .contains("frame")
        );
        assert!(probe_jpeg(b"\x89PNG").is_err());
        let mut truncated = jpeg(&[sof(0xC0, 8, 4, 3, 3)]);
        truncated.truncate(9);
        assert!(probe_jpeg(&truncated).is_err());
    }

    #[test]
    fn a_real_encoder_output_is_read() {
        let info = probe_jpeg(&encoded_jpeg()).expect("a header");
        assert_eq!((info.width, info.height, info.components), (8, 8, 3));
    }

    fn written(image: &ImageData) -> (Vec<u8>, u32, u32) {
        let mut writer = Writer::new();
        let (_, width, height) = image_object(&mut writer, image).expect("written");
        (writer.pdf.finish(), width, height)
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
