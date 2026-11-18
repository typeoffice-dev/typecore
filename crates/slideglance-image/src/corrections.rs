//! A picture's corrections (`a14:imgEffect` under a blip's `a14:imgLayer`): sharpness,
//! brightness, contrast, saturation and colour temperature, computed from the original picture
//! into the
//! corrected picture a deck shows, as PowerPoint 16.114 for macOS writes it: an RGBA PNG at the
//! original's pixel size (`testing/powerpoint-probes/picture-corrections`).
//!
//! Each correction but sharpness works on straight (unpremultiplied) colour, in linear light
//! (the sRGB transfer) or, where it says so, on linear light raised to 1 / 2.2, the display
//! gamma. They apply in one order whatever order they were set in: sharpness, temperature,
//! saturation, brightness, contrast, which is also the order the file states them in.
//!
//! - **Sharpness** `a` in [-1, 1], on linear light multiplied by alpha, each colour channel and
//!   alpha alike, a pixel past the picture's edge taking the value of the nearest edge pixel; the
//!   result is divided by its alpha again and clamped to [0, 1]. A Gaussian `G` of standard
//!   deviation `σ`, each pixel's weight the Gaussian integrated over that pixel, `ceil(3σ)` pixels
//!   each side (at least one) and normalized to 1, applied along rows and then columns, makes
//!   both: sharpen (`a > 0`) is `in + a (in - G(in))` with `σ = 4a` pixels, whatever the
//!   picture's size; soften (`a < 0`) is `G(in)` with `σ = 0.005 |a|` times the picture's longer
//!   side in pixels.
//! - **Temperature** `T` kelvin, neutral at 6500 K. Below it, with `a = (T - 1500) / 5000` and
//!   `s = 1 - a`: red times `1 - 0.2 s`, green over `1 - 0.25 s²`, blue over `a`, each kept at 1
//!   once it reaches its divisor (red: once it reaches 1; at 1500 K a blue of 0 stays 0). Above it, a mix by
//!   `w = (T - 6500) / 5000` toward red times 1.25 (1 from 0.8 up), green, blue times 0.7. The
//!   colour the rule starts from is the colour multiplied by its alpha, and the result is again
//!   taken as straight colour: a transparent pixel ends darker, as PowerPoint draws it.
//! - **Saturation** `s` (1 is neutral): with `L` the unweighted mean of red, green and blue, each
//!   channel becomes `L + s' (c - L)`, clamped to [0, 1], where `s' = s` up to 1 and above it
//!   `1 + (s - 1) m / 4`, `m` being how far the colour can be pushed from `L` before a channel
//!   leaves [0, 1] (0 for a grey within 1/256).
//! - **Brightness** `b` in (-1, 1): on linear light raised to 1 / 2.2, each channel times
//!   `1 + b` below 0 and `1 / (1 - b)` above; at 1 every channel is white.
//! - **Contrast** `c` in [-1, 1]: a natural cubic spline through (0, 0), (1/4 + d, 1/4),
//!   (3/4 - d, 3/4) and (1, 1), `d = min(|c| / 4, 0.2499999)`, tabulated at 256 levels and
//!   truncated to 8 bits; a negative contrast takes the inverse of that table. On linear light
//!   raised to 1 / 2.2 each channel is looked up at its nearest level, and so is alpha, which is
//!   why a strong negative contrast makes the whole picture partly transparent.
//!
//! Measured in PowerPoint 16.114 (macOS) on the probe's bakes: an opaque picture under
//! brightness, saturation and temperature is within one level of what these rules give;
//! sharpness is held to the bounds recorded in this crate's `tests/corrections.rs`; contrast
//! is within two levels except where its curve is steepest (up to five at +80 %), since one
//! lookup level is several output levels there; a JPEG original differs further by the decoders'
//! pixels (up to three levels); a partly transparent pixel is not held to a bound. The last level
//! depends on the platform's own image arithmetic, which is why the bound is one level and not
//! zero. The display gamma is fixed at 2.2, the value on common displays. A fully transparent
//! pixel is written black.
//!
//! Arithmetic is `f64` with `libm`, so every target gives the same bytes. The work grows with the
//! picture's pixels, and for sharpness with the kernel's width as well; the picture is decoded
//! under the crate's pixel budget ([`crate::MAX_PIXELS`]), so a larger picture is corrected at
//! the reduced size it is drawn at. Sharpness holds the filtered rows the kernel spans,
//! `2 ceil(3σ) + 1` rows of 32 bytes a pixel (16 MiB at the budget's 4096 pixels and soften
//! -100 %), not the whole picture.

use std::array;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::error::Error;
use std::f64::consts::SQRT_2;
use std::fmt;

// The `image` crate's codec names are renamed apart from the display list's formats.
use image::ImageFormat as Codec;
use slideglance_draw::ImageFormat;

use crate::{ImageError, MAX_PIXELS, Pixels, Samples, sixteen_to_eight};

/// The display gamma the brightness and contrast rules raise linear light by.
const GAMMA: f64 = 2.2;

/// A picture's corrections, in the units the file states them: sharpness, brightness and
/// contrast in thousandths of a percent (-100000 to 100000, sharpness sharpening above 0 and
/// softening below), saturation in thousandths of a percent (0 to 400000, 100000 neutral),
/// temperature in kelvin (1500 to 11500, 6500 neutral).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Corrections {
    pub sharpness: i32,
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub temperature: i32,
}

impl Default for Corrections {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

impl Corrections {
    /// The corrections that change nothing.
    pub const NEUTRAL: Self = Self {
        sharpness: 0,
        brightness: 0,
        contrast: 0,
        saturation: 100_000,
        temperature: 6500,
    };

    /// Whether these corrections leave a picture as it is.
    #[must_use]
    pub fn is_neutral(&self) -> bool {
        *self == Self::NEUTRAL
    }

    /// Refuses a value outside the range the file allows.
    ///
    /// # Errors
    ///
    /// [`CorrectionsError`] naming the value.
    pub fn check(&self) -> Result<(), CorrectionsError> {
        let ranges = [
            ("sharpness", self.sharpness, -100_000, 100_000),
            ("brightness", self.brightness, -100_000, 100_000),
            ("contrast", self.contrast, -100_000, 100_000),
            ("saturation", self.saturation, 0, 400_000),
            ("temperature", self.temperature, 1500, 11_500),
        ];
        for (name, value, min, max) in ranges {
            if !(min..=max).contains(&value) {
                return Err(CorrectionsError {
                    name,
                    value,
                    min,
                    max,
                });
            }
        }
        Ok(())
    }
}

/// A correction outside the range the file allows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorrectionsError {
    pub name: &'static str,
    pub value: i32,
    pub min: i32,
    pub max: i32,
}

impl fmt::Display for CorrectionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} is outside {}..={}",
            self.name, self.value, self.min, self.max
        )
    }
}

impl Error for CorrectionsError {}

/// Why a picture could not be corrected.
#[derive(Debug)]
pub enum CorrectError {
    /// A correction outside its range.
    Value(CorrectionsError),
    /// The picture could not be decoded.
    Image(ImageError),
    /// The corrected picture could not be encoded.
    Encode(String),
}

impl fmt::Display for CorrectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(e) => write!(f, "the correction is refused: {e}"),
            Self::Image(e) => write!(f, "the picture cannot be corrected: {e}"),
            Self::Encode(e) => write!(f, "the corrected picture cannot be written: {e}"),
        }
    }
}

impl Error for CorrectError {}

impl From<ImageError> for CorrectError {
    fn from(e: ImageError) -> Self {
        Self::Image(e)
    }
}

/// The corrected picture of the picture file `bytes` (PNG, JPEG, GIF, BMP, TIFF or WebP), as an
/// RGBA PNG.
///
/// # Errors
///
/// [`CorrectError`] for a value outside its range, a picture that does not decode, or an
/// encoding failure.
pub fn correct_file(bytes: &[u8], corrections: &Corrections) -> Result<Vec<u8>, CorrectError> {
    corrections.check().map_err(CorrectError::Value)?;
    let format = file_format(bytes).ok_or_else(|| {
        CorrectError::Image(ImageError::Malformed(
            "not a picture format that is corrected".into(),
        ))
    })?;
    let pixels = decode_file(bytes, format)?;
    let rgba = correct_pixels(&pixels, corrections);
    encode_png(pixels.width, pixels.height, &rgba)
}

/// The format of a picture file by its signature.
#[must_use]
pub fn file_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Some(ImageFormat::Tiff)
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageFormat::Webp)
    } else {
        None
    }
}

fn decode_file(bytes: &[u8], format: ImageFormat) -> Result<Pixels, ImageError> {
    match format {
        ImageFormat::Png => crate::from_png::decode(bytes, MAX_PIXELS),
        ImageFormat::Jpeg => crate::from_jpeg::decode(bytes, MAX_PIXELS),
        ImageFormat::Gif => crate::from_gif::decode(bytes, MAX_PIXELS),
        ImageFormat::Tiff => crate::from_tiff::decode(bytes, MAX_PIXELS),
        ImageFormat::Bmp => crate::via_image::decode(bytes, Codec::Bmp, MAX_PIXELS),
        ImageFormat::Webp => crate::via_image::decode(bytes, Codec::WebP, MAX_PIXELS),
        other => Err(ImageError::Unsupported(other)),
    }
}

/// The tables one set of corrections uses, so no power is taken per pixel: the sRGB decoding of
/// each 8-bit level; the linear values at which the sRGB encoding and the gamma level step up; the
/// contrast map and the linear value of each of its levels; and, when neither temperature nor
/// saturation mixes the channels, the whole correction of each 8-bit level.
struct Tables {
    linear: [f64; 256],
    /// `encode[k - 1]`: the least linear value written as level `k` or above.
    encode: [f64; 255],
    /// `gamma[k - 1]`: the least linear value whose 1 / 2.2 power is level `k` or above.
    gamma: [f64; 255],
    /// The contrast map, and each mapped level's linear value.
    contrast: Option<([u8; 256], [f64; 256])>,
    /// Brightness as a gain on linear light: `k` raised to 2.2, or white.
    gain: Option<f64>,
    /// The corrected level of each 8-bit level, when the channels are corrected apart.
    direct: Option<[u8; 256]>,
}

impl Tables {
    fn new(c: &Corrections) -> Self {
        let linear: [f64; 256] = array::from_fn(|level| decode_srgb(level as f64 / 255.0));
        let encode = steps(|v| to_level(encode_srgb(v.clamp(0.0, 1.0))).into());
        let gamma = steps(|v| gamma_level(libm::pow(v.max(0.0), 1.0 / GAMMA)));
        let contrast = (c.contrast != 0).then(|| {
            let map = contrast_map(f64::from(c.contrast) / 100_000.0);
            let lin = map.map(|m| libm::pow(f64::from(m) / 255.0, GAMMA));
            (map, lin)
        });
        let b = f64::from(c.brightness) / 100_000.0;
        let gain = (c.brightness != 0).then(|| {
            if b >= 1.0 {
                f64::INFINITY
            } else {
                libm::pow(if b < 0.0 { 1.0 + b } else { 1.0 / (1.0 - b) }, GAMMA)
            }
        });
        let mut tables = Self {
            linear,
            encode,
            gamma,
            contrast,
            gain,
            direct: None,
        };
        if c.temperature == 6500 && c.saturation == 100_000 && c.sharpness == 0 {
            tables.direct = Some(array::from_fn(|level| tables.channel(tables.linear[level])));
        }
        tables
    }

    /// One channel's brightness, contrast and encoding.
    fn channel(&self, v: f64) -> u8 {
        let mut v = v;
        if let Some(gain) = self.gain {
            v = if gain.is_infinite() { 1.0 } else { v * gain };
        }
        if let Some((_, lin)) = &self.contrast {
            v = lin[level_of(&self.gamma, v)];
        }
        // In 0..=255: a level index.
        level_of(&self.encode, v) as u8
    }
}

/// The 255 values at which the rising function `f` of linear light, a level from 0 to 255,
/// steps up, each the least value giving that level or above (to the last bit by bisection).
fn steps(f: impl Fn(f64) -> usize) -> [f64; 255] {
    array::from_fn(|i| {
        let target = i + 1;
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        if f(lo) >= target {
            return lo;
        }
        if f(hi) < target {
            return f64::INFINITY;
        }
        for _ in 0..80 {
            let mid = lo + (hi - lo) / 2.0;
            if mid <= lo || mid >= hi {
                break;
            }
            if f(mid) >= target {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        hi
    })
}

/// The level a value takes by the steps of [`steps`].
fn level_of(steps: &[f64; 255], v: f64) -> usize {
    steps.partition_point(|&s| s <= v)
}

/// The corrected straight RGBA bytes of `pixels`.
#[must_use]
pub fn correct_pixels(pixels: &Pixels, corrections: &Corrections) -> Vec<u8> {
    let tables = Tables::new(corrections);
    let source = match &pixels.samples {
        Samples::Eight(v) => Cow::Borrowed(v.as_slice()),
        Samples::Sixteen(v) => Cow::Owned(v.iter().map(|&s| sixteen_to_eight(s)).collect()),
    };
    if corrections.sharpness != 0 {
        // In `usize` on every target the crate builds for.
        let (w, h) = (pixels.width as usize, pixels.height as usize);
        return sharpened(&source, w, h, corrections, &tables);
    }
    let alpha_map = tables.contrast.as_ref().map(|(map, _)| *map);
    let mut out = Vec::with_capacity(source.len());
    for px in source.as_chunks::<4>().0 {
        match &tables.direct {
            Some(direct) => {
                let a = alpha_map.map_or(px[3], |map| map[usize::from(px[3])]);
                if a == 0 {
                    // A fully transparent pixel is written black (measured in PowerPoint 16.114).
                    out.extend_from_slice(&[0; 4]);
                    continue;
                }
                let [r, g, b] = [px[0], px[1], px[2]].map(|v| direct[usize::from(v)]);
                out.extend_from_slice(&[r, g, b, a]);
            }
            None => {
                let rgb = [px[0], px[1], px[2]].map(|v| tables.linear[usize::from(v)]);
                let alpha = f64::from(px[3]) / 255.0;
                out.extend_from_slice(&finish(rgb, alpha, corrections, &tables));
            }
        }
    }
    out
}

/// A pixel's straight linear colour and alpha after sharpness, corrected by the rest of the
/// chain into straight RGBA bytes.
fn finish(rgb: [f64; 3], alpha: f64, c: &Corrections, t: &Tables) -> [u8; 4] {
    let level = to_level(alpha);
    let a = t
        .contrast
        .as_ref()
        .map_or(level, |(map, _)| map[usize::from(level)]);
    if a == 0 {
        // A fully transparent pixel is written black (measured in PowerPoint 16.114).
        return [0; 4];
    }
    let mut rgb = rgb;
    if c.temperature != 6500 {
        rgb = temperature(rgb.map(|v| v * alpha), f64::from(c.temperature));
    }
    if c.saturation != 100_000 {
        rgb = saturation(rgb, f64::from(c.saturation) / 100_000.0);
    }
    let [r, g, b] = rgb.map(|v| t.channel(v));
    [r, g, b, a]
}

/// A Gaussian kernel of standard deviation `sigma`, each weight the Gaussian integrated over its
/// pixel, normalized to 1, and its radius, `ceil(3 sigma)` and at least 1. At a small `sigma`
/// the integral, not the Gaussian's value at the pixel's centre, is what PowerPoint 16.114 spreads
/// (soften -25 % on a 256 pixel picture, `sigma` 0.32: 236 at a white impulse on grey 128, where
/// the value at the centre gives 252).
fn gaussian(sigma: f64) -> (Vec<f64>, usize) {
    // A few hundred pixels at most: sigma is at most 0.005 times a side the pixel budget bounds.
    let radius = (libm::ceil(3.0 * sigma) as usize).max(1);
    let weights: Vec<f64> = (0..=2 * radius)
        .map(|i| {
            let d = i as f64 - radius as f64;
            let scale = 1.0 / (sigma * SQRT_2);
            0.5 * (libm::erf((d + 0.5) * scale) - libm::erf((d - 0.5) * scale))
        })
        .collect();
    let sum: f64 = weights.iter().sum();
    (weights.into_iter().map(|w| w / sum).collect(), radius)
}

/// The pixels of `source` (straight RGBA bytes, `w` by `h`) under the corrections `c` whose
/// sharpness is not 0: sharpened or softened on linear light multiplied by alpha, divided by
/// alpha again, then corrected by the rest of the chain. The vertical pass reads the rows the
/// horizontal pass made, kept only for the rows the kernel spans.
fn sharpened(source: &[u8], w: usize, h: usize, c: &Corrections, t: &Tables) -> Vec<u8> {
    let mut out = Vec::with_capacity(source.len());
    if w == 0 || h == 0 {
        return out;
    }
    let amount = f64::from(c.sharpness) / 100_000.0;
    let sigma = if amount > 0.0 {
        4.0 * amount
    } else {
        0.005 * -amount * w.max(h) as f64
    };
    let (kernel, radius) = gaussian(sigma);
    let pixels = source.as_chunks::<4>().0;
    let premultiplied = |px: &[u8; 4]| {
        let a = f64::from(px[3]) / 255.0;
        [
            t.linear[usize::from(px[0])] * a,
            t.linear[usize::from(px[1])] * a,
            t.linear[usize::from(px[2])] * a,
            a,
        ]
    };
    let row = |y: usize| -> Vec<[f64; 4]> {
        let line: Vec<[f64; 4]> = pixels[y * w..(y + 1) * w]
            .iter()
            .map(premultiplied)
            .collect();
        (0..w)
            .map(|x| {
                let mut acc = [0.0; 4];
                for (j, k) in kernel.iter().enumerate() {
                    let at = (x + j).saturating_sub(radius).min(w - 1);
                    for (sum, v) in acc.iter_mut().zip(line[at]) {
                        *sum += k * v;
                    }
                }
                acc
            })
            .collect()
    };
    // The horizontally filtered rows from `first` on.
    let mut rows: VecDeque<Vec<[f64; 4]>> = VecDeque::new();
    let mut first = 0usize;
    let mut column = vec![[0.0; 4]; w];
    for y in 0..h {
        let low = y.saturating_sub(radius);
        let high = (y + radius).min(h - 1);
        while first < low {
            rows.pop_front();
            first += 1;
        }
        while first + rows.len() <= high {
            rows.push_back(row(first + rows.len()));
        }
        column.iter_mut().for_each(|v| *v = [0.0; 4]);
        for (j, k) in kernel.iter().enumerate() {
            let at = (y + j).saturating_sub(radius).min(h - 1);
            for (sum, v) in column.iter_mut().zip(&rows[at - first]) {
                for (s, x) in sum.iter_mut().zip(v) {
                    *s += k * x;
                }
            }
        }
        for (x, blurred) in column.iter().enumerate() {
            let input = premultiplied(&pixels[y * w + x]);
            let v: [f64; 4] = if amount > 0.0 {
                array::from_fn(|i| input[i] + amount * (input[i] - blurred[i]))
            } else {
                *blurred
            };
            let alpha = v[3].clamp(0.0, 1.0);
            let rgb = if alpha > 0.0 {
                [v[0], v[1], v[2]].map(|c| (c / alpha).clamp(0.0, 1.0))
            } else {
                [0.0; 3]
            };
            out.extend_from_slice(&finish(rgb, alpha, c, t));
        }
    }
    out
}

/// The nearest of 256 levels to `v`, clamped.
fn gamma_level(v: f64) -> usize {
    let level = libm::round(v * 255.0).clamp(0.0, 255.0);
    // In 0..=255 by the clamp above.
    level as usize
}

fn to_level(v: f64) -> u8 {
    // In 0..=255 by the clamp.
    libm::round(v.clamp(0.0, 1.0) * 255.0) as u8
}

fn decode_srgb(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

fn encode_srgb(l: f64) -> f64 {
    if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * libm::pow(l, 1.0 / 2.4) - 0.055
    }
}

fn temperature([r, g, b]: [f64; 3], kelvin: f64) -> [f64; 3] {
    if kelvin < 6500.0 {
        let a = (kelvin - 1500.0) * 0.0002;
        let s = 1.0 - a;
        let green = 1.0 - 0.25 * s * s;
        [
            if r >= 1.0 { 1.0 } else { r * (1.0 - 0.2 * s) },
            if g >= green { 1.0 } else { g / green },
            // At 1500 K the divisor is 0: a blue of 0 stays 0, any other becomes 1 (measured in
            // PowerPoint 16.114).
            if a == 0.0 && b <= 0.0 {
                0.0
            } else if b >= a {
                1.0
            } else {
                b / a
            },
        ]
    } else {
        let w = (kelvin - 6500.0) * 0.0002;
        let hot = [if r >= 0.8 { 1.0 } else { r * 1.25 }, g, b * 0.7];
        [
            r + (hot[0] - r) * w,
            g + (hot[1] - g) * w,
            b + (hot[2] - b) * w,
        ]
    }
}

fn saturation(rgb: [f64; 3], s: f64) -> [f64; 3] {
    let mean = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    let d = rgb.map(|v| v - mean);
    let factor = if s > 1.0 {
        let room = if d.iter().all(|v| v.abs() <= 1.0 / 256.0) {
            0.0
        } else {
            let reach = d
                .map(|v| {
                    if v > 0.0 {
                        (1.0 - mean) / v
                    } else if v < 0.0 {
                        -mean / v
                    } else {
                        1.0
                    }
                })
                .into_iter()
                .fold(f64::INFINITY, f64::min);
            reach - 1.0
        };
        1.0 + (s - 1.0) * 0.25 * room
    } else {
        s
    };
    d.map(|v| (mean + factor * v).clamp(0.0, 1.0))
}

/// The 8-bit contrast map of contrast `c` in [-1, 1], `c != 0`.
fn contrast_map(c: f64) -> [u8; 256] {
    let d = (c.abs() * 0.25).min(0.249_999_880_790_710_45);
    let spline = Spline::natural(&[(0.0, 0.0), (0.25 + d, 0.25), (0.75 - d, 0.75), (1.0, 1.0)]);
    let table: [f64; 256] = array::from_fn(|i| spline.at(i as f64 / 255.0));
    let values = if c >= 0.0 { table } else { inverse(&table) };
    values.map(|v| {
        // A truncation to an integer, kept within a byte.
        (v * 255.0).trunc().clamp(0.0, 255.0) as u8
    })
}

/// The inverse of a rising table of 256 values: for each level `j`, the position at which the
/// table reaches `j / 255`, linear between its entries; levels the table never reaches are 1. Its
/// first and last entries are the last position still at or below 0 and the first at or above 1.
fn inverse(table: &[f64; 256]) -> [f64; 256] {
    let mut out = [1.0; 256];
    let mut j = 0usize;
    let mut t = 0.0;
    while j < 256 && t <= table[0] {
        out[j] = 0.0;
        j += 1;
        t = j as f64 / 255.0;
    }
    for k in 1..256 {
        let (lo, hi) = (table[k - 1], table[k]);
        while j < 256 && t <= hi {
            out[j] = if hi == lo {
                k as f64
            } else {
                (t - lo) / (hi - lo) + k as f64 - 1.0
            } / 255.0;
            j += 1;
            t = j as f64 / 255.0;
        }
    }
    let last_zero = (0..256).rev().find(|&k| table[k] <= 0.0).unwrap_or(0);
    let first_one = (0..256)
        .filter(|&k| table[k] < 1.0)
        .map(|k| k + 1)
        .max()
        .map_or(255, |k| k.min(255));
    out[0] = last_zero as f64 / 255.0;
    out[255] = first_one as f64 / 255.0;
    out
}

/// A natural cubic spline (no curvature at either end) through points of rising `x`.
struct Spline {
    /// Per piece: its start `x`, `y`, and the first, second and third order coefficients.
    pieces: Vec<[f64; 5]>,
    first: (f64, f64),
    last: (f64, f64),
}

impl Spline {
    fn natural(points: &[(f64, f64)]) -> Self {
        let n = points.len();
        let h: Vec<f64> = points.windows(2).map(|w| w[1].0 - w[0].0).collect();
        let mut alpha = vec![0.0; n];
        for i in 1..n - 1 {
            alpha[i] = 3.0 / h[i] * (points[i + 1].1 - points[i].1)
                - 3.0 / h[i - 1] * (points[i].1 - points[i - 1].1);
        }
        let (mut l, mut mu, mut z) = (vec![1.0; n], vec![0.0; n], vec![0.0; n]);
        for i in 1..n - 1 {
            l[i] = 2.0 * (points[i + 1].0 - points[i - 1].0) - h[i - 1] * mu[i - 1];
            mu[i] = h[i] / l[i];
            z[i] = (alpha[i] - h[i - 1] * z[i - 1]) / l[i];
        }
        let mut c = vec![0.0; n];
        let mut pieces = vec![[0.0; 5]; n - 1];
        for j in (0..n - 1).rev() {
            c[j] = z[j] - mu[j] * c[j + 1];
            let b = (points[j + 1].1 - points[j].1) / h[j] - h[j] * (c[j + 1] + 2.0 * c[j]) / 3.0;
            let d = (c[j + 1] - c[j]) / (3.0 * h[j]);
            pieces[j] = [points[j].0, points[j].1, b, c[j], d];
        }
        Self {
            pieces,
            first: points[0],
            last: points[n - 1],
        }
    }

    /// The spline's value at `x`: its first point's `y` up to that point's level, its last
    /// point's from that point's level on (levels of 256 per unit, floored), the piece holding
    /// `x` between.
    fn at(&self, x: f64) -> f64 {
        let level = |v: f64| libm::floor(v * 255.999_99);
        if level(x) <= level(self.first.0) {
            return self.first.1;
        }
        if level(x) >= level(self.last.0) {
            return self.last.1;
        }
        let piece = self
            .pieces
            .iter()
            .rev()
            .find(|p| x > p[0])
            .unwrap_or(&self.pieces[0]);
        let t = x - piece[0];
        piece[1] + piece[2] * t + piece[3] * t * t + piece[4] * t * t * t
    }
}

/// An RGBA PNG of straight 8-bit samples.
fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, CorrectError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    // The fast deflate level: about 60 times faster than the default on a 4000 by 3000 picture
    // for files about 40 % larger, and as deterministic.
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder
        .write_header()
        .map_err(|e| CorrectError::Encode(e.to_string()))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| CorrectError::Encode(e.to_string()))?;
    writer
        .finish()
        .map_err(|e| CorrectError::Encode(e.to_string()))?;
    Ok(out)
}
