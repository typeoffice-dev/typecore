//! The pixels PowerPoint draws for a picture, where they differ from the
//! file's (SlideGlance 1's `image_pixels.rs`).
//!
//! PowerPoint draws a truecolour picture of 2 by 2 pixels as one colour:
//! each channel, alpha included, is the ceiling of the four pixels' plain
//! mean, colour not weighted by alpha. Measured in PowerPoint 16 by saving
//! documents as PDF and reading back the embedded images: red, green, blue and
//! white became `#808080`; red, red, red, white became `#FF4040`; greys 10,
//! 20, 30 and 41 became 26; red, green, blue and black at alpha 128 became
//! `#404040` at alpha 224. It does so for a picture, a picture bullet, a
//! shape's stretched or tiled picture fill and a page background, at any
//! drawn size, for an RGB or RGBA PNG and for a JPEG. A grey or grey and
//! alpha PNG of 8 bits is averaged the same way: greys 10, 20, 30 and 41
//! became 26, greys 0, 255, 255 and 255 became 192, and grey 0, 255, 255, 0
//! at alpha 255, 255, 0, 0 became 128 at alpha 128. A PNG of 16 bits a
//! channel, grey or RGB or RGBA, is averaged at 16 bits, the ceiling of the
//! mean, and then rounded to 8: greys 0, 65535, 65535 and 65535 became 191,
//! and red, green, blue and white became `#808080`. A grey PNG of 1 or 4
//! bits keeps its pixels, as a palette PNG of 2 by 2 does, and so does every
//! other size tried: 1 by 1, 1 by 2, 2 by 1, 3 by 3, 2 by 3, 3 by 2, 2 by 4,
//! 4 by 2, 1 by 4, 3 by 1, 3 by 4, 4 by 4, 5 by 5 and larger.
//!
//! A colour change (`a:clrChange`) is keyed on the picture's own pixels, as
//! PowerPoint keys it before resampling the picture to the page.
//!
//! The pixels made here go into the display list as [`ImageFormat::Rgba8`],
//! so no encoder is needed and a backend needs no decoder for them. A keyed
//! picture is held there uncompressed for the display list's lifetime: at
//! most [`typecore_image::MAX_PIXELS`] pixels, 64 MiB, per keyed picture;
//! the decoded copy it is made from is dropped when the call returns.

use std::sync::Arc;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Alpha, ImageData};
use typecore_image::{Pixels, Samples, decode, reduced_size, sixteen_to_eight};

/// The 2 by 2 picture of the one colour PowerPoint draws `image` as;
/// `None` where the picture cannot be decoded or is not 2 by 2, which
/// draws the file's own pixels.
pub fn averaged(image: &ImageData) -> Option<ImageData> {
    let pixels = decode(image).ok()?;
    if (pixels.width, pixels.height) != (2, 2) {
        return None;
    }
    let colour = mean_ceiling(&pixels)?;
    ImageData::rgba8(2, 2, Alpha::Straight, Arc::from(colour.repeat(4))).ok()
}

/// Each channel's ceiling of the plain mean over the picture's four pixels:
/// at 16 bits for a 16-bit picture, then rounded to 8.
fn mean_ceiling(pixels: &Pixels) -> Option<[u8; 4]> {
    let mut colour = [0u8; 4];
    for (channel, value) in colour.iter_mut().enumerate() {
        *value = match &pixels.samples {
            Samples::Eight(v) => {
                let sum: u32 = v
                    .iter()
                    .skip(channel)
                    .step_by(4)
                    .map(|&s| u32::from(s))
                    .sum();
                u8::try_from(sum.div_ceil(4)).ok()?
            }
            Samples::Sixteen(v) => {
                let sum: u32 = v
                    .iter()
                    .skip(channel)
                    .step_by(4)
                    .map(|&s| u32::from(s))
                    .sum();
                sixteen_to_eight(u16::try_from(sum.div_ceil(4)).ok()?)
            }
        };
    }
    Some(colour)
}

/// How far a channel may be from `a:clrFrom`'s and still be the colour the
/// change replaces, in 8-bit levels. A picture's pixel is replaced where all
/// three channels are within it. Measured in PowerPoint 16.113.4 on pure red
/// keyed over reds of 255, 254, 253, 251, 248, 240, 224 and 128
/// (`SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx` slide 60): 255 and 254 were
/// replaced and 253 was not.
const CLR_CHANGE_MATCH_LEVELS: u8 = 1;

/// `a:clrChange`: the colour replaced, the colour put in its place, and
/// whether the alpha must match too (`@useA`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColourChange {
    pub from: ResolvedColor,
    pub to: ResolvedColor,
    pub use_alpha: bool,
}

/// `image` with `change` applied to its own pixels; `None` where it cannot
/// be decoded (a metafile, an SVG, a picture the decoder refuses) or decodes
/// reduced past the decoder's pixel budget (a picture laid by its own pixel
/// size, a tile, would shrink with it), which the caller draws with the
/// change's filter instead.
///
/// PowerPoint 16.113.4 keys the colour on the picture's pixel grid and then
/// resamples the keyed picture to the page, so where a replaced pixel meets
/// a kept one the drawn edge blends the new colour with the old one across
/// a pixel of the source; keying the drawn page instead leaves that edge a
/// step one page pixel wide. A pixel is replaced where its colour is
/// `clrFrom`'s and, under `@useA`, its alpha is `clrFrom`'s too; the
/// replacement carries `clrTo`'s colour at `clrTo`'s alpha times the
/// pixel's own.
pub fn colour_changed(image: &ImageData, change: &ColourChange) -> Option<ImageData> {
    if image.format.is_svg() {
        return None;
    }
    let pixels = decode(image).ok()?;
    let (width, height) = (pixels.width, pixels.height);
    if (width, height) != (image.width, image.height)
        && reduced_size(image.width, image.height) == Some((width, height))
    {
        return None;
    }
    let mut bytes = pixels.to_rgba8();
    drop(pixels);
    let from = change.from.rgb;
    let from_alpha = alpha_level(change.from.alpha);
    let to = change.to.rgb;
    let to_alpha = change.to.alpha.clamp(0.0, 1.0);
    let near = |a: u8, b: u8| a.abs_diff(b) <= CLR_CHANGE_MATCH_LEVELS;
    for px in bytes.as_chunks_mut::<4>().0 {
        let [r, g, b, a] = [px[0], px[1], px[2], px[3]];
        if !(near(r, from.r) && near(g, from.g) && near(b, from.b)) {
            continue;
        }
        if change.use_alpha && !near(a, from_alpha) {
            continue;
        }
        px.copy_from_slice(&[
            to.r,
            to.g,
            to.b,
            alpha_level(f64::from(a) / 255.0 * to_alpha),
        ]);
    }
    ImageData::rgba8(width, height, Alpha::Straight, Arc::from(bytes)).ok()
}

/// The mean colour of the pixels of `image`, weighted by their alpha; `None` for a picture the
/// decoder cannot read and for one that is wholly transparent.
pub fn mean_colour(image: &ImageData) -> Option<ResolvedColor> {
    let rgba = decode(image).ok()?.to_rgba8();
    let (mut sum, mut weight) = ([0.0_f64; 3], 0.0_f64);
    for px in rgba.as_chunks::<4>().0 {
        let a = f64::from(px[3]);
        for (s, c) in sum.iter_mut().zip(px) {
            *s += f64::from(*c) * a;
        }
        weight += a;
    }
    if weight <= 0.0 {
        return None;
    }
    // A mean of bytes is a byte.
    let channel = |s: f64| (s / weight).round().clamp(0.0, 255.0) as u8;
    Some(ResolvedColor::opaque(Rgb::new(
        channel(sum[0]),
        channel(sum[1]),
        channel(sum[2]),
    )))
}

/// An opacity in `0.0..=1.0` as an 8-bit alpha level.
fn alpha_level(alpha: f64) -> u8 {
    // The clamp bounds the rounded value to a byte.
    u8::try_from((alpha.clamp(0.0, 1.0) * 255.0).round() as u32).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests;
