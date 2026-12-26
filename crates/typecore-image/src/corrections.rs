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
//! - **Sharpness** `a` in [-1, 1]. A Gaussian `G` of standard deviation `σ`, each pixel's
//!   weight the Gaussian integrated over that pixel, `ceil(3σ)` pixels each side (at least one)
//!   and normalized to 1, applied along rows and then columns to linear light multiplied by
//!   alpha and to alpha, a pixel past the picture's edge taking the value of the nearest edge
//!   pixel, makes both. Soften (`a < 0`) is that blur with `σ = 0.005 |a|` times the picture's
//!   longer side in pixels, divided by the blurred alpha. Sharpen (`a > 0`), `σ = 4a` pixels
//!   whatever the picture's size, keeps each pixel's alpha and moves its straight colour `c`
//!   away from the blur of its neighbourhood, `B` (the blurred colour over the blurred alpha):
//!   `c + a (c - B)`, clamped to [0, 1].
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
//! pixels (up to three levels). A partly transparent pixel is written as its colour multiplied by
//! the alpha written, rounded to a whole level and divided by that alpha again, and is held to
//! the same bounds on that multiplied colour (`pc-alpha`: one level under brightness,
//! saturation, temperature and sharpening on all but 15 of 49,152 pixels, two under contrast
//! and softening); its straight colour can then move by up to 255 over its alpha. The last
//! level depends on the platform's own image arithmetic, which is why the bound is one level
//! and not zero. The display gamma is fixed at 2.2, the value on common displays. A fully
//! transparent pixel is written black.
//!
//! Arithmetic is `f64` with `libm` (the reduced blur's pictures `f32`), so every target gives the
//! same bytes. The picture is decoded under the crate's pixel budget ([`crate::MAX_PIXELS`]), so a
//! larger picture is corrected at the reduced size it is drawn at. The work grows with the
//! picture's pixels, times the kernel's width for sharpness: at most 25 taps a pass sharpening
//! (`σ` at most 4) and 49 softening, a soften past `σ` 8 being applied to the picture reduced by
//! `ceil(σ / 2.5)` and enlarged back (within 4 levels of the direct blur on the test below).
//! Beside the picture it reads and the pixels it writes, sharpness holds at most [`WORK_BUDGET`]
//! (48 MiB): the rows the kernel spans, or the reduced pictures, planned before anything is
//! allocated; a picture past it is refused ([`Refusal::TooLarge`]). A [`Preview`] corrects the
//! picture reduced to the size it is drawn at with sharpening's radius scaled with it, so its
//! cost follows the drawn size.

use std::array;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::error::Error;
use std::f64::consts::SQRT_2;
use std::fmt;
use std::sync::OnceLock;

// The `image` crate's codec names are renamed apart from the display list's formats.
use image::ImageFormat as Codec;
use typecore_draw::ImageFormat;

use crate::{ImageError, MAX_PIXELS, Pixels, Samples, from_jxr, reduce, sixteen_to_eight};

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

/// Why a picture takes no corrections, as the build reports it and an editor shows it beside
/// the settings it disables ([`refusal`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The picture, or the HD Photo layer PowerPoint kept, cannot be read or is past the pixel
    /// budget.
    Unreadable(String),
    /// Sharpening or softening the picture would hold more than [`WORK_BUDGET`].
    TooLarge,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "the picture cannot be corrected: {why}"),
            Self::TooLarge => f.write_str(
                "the picture is too large to sharpen or soften within the memory corrections may use",
            ),
        }
    }
}

/// Why the picture file `bytes` (the original, or the layer PowerPoint kept) takes no
/// corrections; `None` when it takes them. Decodes the picture, so the work is one decoding.
#[must_use]
pub fn refusal(bytes: &[u8]) -> Option<Refusal> {
    decode_layer(bytes, MAX_PIXELS)
        .err()
        .map(|e| Refusal::Unreadable(e.to_string()))
}

/// Why a picture could not be corrected.
#[derive(Debug)]
pub enum CorrectError {
    /// The picture takes no corrections.
    Refused(Refusal),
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
            Self::Refused(r) => r.fmt(f),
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

/// The corrected picture of the picture file `bytes` (PNG, JPEG, GIF, BMP, TIFF, WebP, or the
/// HD Photo layer PowerPoint keeps), as an RGBA PNG.
///
/// # Errors
///
/// [`CorrectError`] for a value outside its range, a picture that does not decode, one too
/// large to sharpen or soften ([`Refusal::TooLarge`]), or an encoding failure.
pub fn correct_file(bytes: &[u8], corrections: &Corrections) -> Result<Vec<u8>, CorrectError> {
    corrections.check().map_err(CorrectError::Value)?;
    let pixels = decode_layer(bytes, MAX_PIXELS)?;
    let rgba = correct_pixels(&pixels, corrections)?;
    encode_png(pixels.width, pixels.height, &rgba)
}

/// The pixels of the picture file `bytes` a correction starts from, reduced to at most `budget`
/// pixels: a picture of a format the display list draws, or the HD Photo layer PowerPoint keeps.
///
/// # Errors
///
/// [`ImageError`] for a format that is not corrected or a file that does not decode.
pub fn decode_layer(bytes: &[u8], budget: u64) -> Result<Pixels, ImageError> {
    if bytes.starts_with(&from_jxr::SIGNATURE) {
        return from_jxr::decode(bytes, budget.into());
    }
    let format = file_format(bytes)
        .ok_or_else(|| ImageError::Malformed("not a picture format that is corrected".into()))?;
    decode_file(bytes, format, budget)
}

/// A picture decoded once for previews of its corrections while they are edited: the layer
/// reduced to the size it is drawn at, so a preview costs that size's work, not the
/// original's. A drag's steps are corrected at a size that keeps to a frame
/// ([`Preview::step`]); the drawn size is corrected once the drag rests ([`Preview::correct`]).
#[derive(Clone, Debug)]
pub struct Preview {
    pixels: Pixels,
    /// The reduced width over the original's: sharpening's radius, fixed in the original's
    /// pixels, scales by it.
    scale: f64,
    /// The reduced picture halved again and again, down to [`STEP_SIDE`], each with its width
    /// over the original's: what a step of a drag is corrected at ([`Preview::step`]).
    halvings: Vec<(Pixels, f64)>,
}

/// The time a step of a drag is corrected in, at most, by [`STEP_COST`]: about one frame's
/// share of a 60 Hz screen's work over two frames.
pub const STEP_NANOS: f64 = 30_000_000.0;

/// What a pixel costs to correct, in nanoseconds, by what the corrections take: brightness and
/// contrast alone (a table per level), with temperature or saturation (each pixel mixed), and
/// added for sharpness. Measured on a 2000 by 1500 picture with a release build on a 16-core
/// Intel x86_64 at load 9 to 13, the larger of two runs, rounded up: contrast 14 ns a pixel,
/// saturation, temperature, brightness and contrast together 117, softening by 75 % (the
/// costliest of sharpen and soften) 283.
#[cfg(not(target_arch = "wasm32"))]
pub const STEP_COST: (f64, f64, f64) = (15.0, 120.0, 290.0);

/// [`STEP_COST`] in the browser: the same pictures measured in WebAssembly under Node 24 on the
/// same machine and load (contrast 21 ns a pixel, the four together 214, softening by 75 % 331).
#[cfg(target_arch = "wasm32")]
pub const STEP_COST: (f64, f64, f64) = (22.0, 215.0, 335.0);

/// The shorter side the halvings of a preview stop at.
pub const STEP_SIDE: u32 = 32;

impl Preview {
    /// The picture file `bytes` (as [`decode_layer`] reads it) reduced, by halving each side,
    /// to the smallest size still at least `width` by `height` pixels (the original's size
    /// when it is smaller). Decodes the original once at its full size.
    ///
    /// # Errors
    ///
    /// [`CorrectError::Image`] for a file that does not decode.
    pub fn new(bytes: &[u8], width: u32, height: u32) -> Result<Self, CorrectError> {
        let full = decode_layer(bytes, MAX_PIXELS)?;
        let (w, h) = (full.width, full.height);
        let mut shift = 0;
        while shift < 31
            && reduce::halved(w, shift + 1) >= width.max(1)
            && reduce::halved(h, shift + 1) >= height.max(1)
        {
            shift += 1;
        }
        let pixels = if shift == 0 {
            full
        } else {
            halved(&full, shift)?
        };
        let scale = f64::from(pixels.width) / f64::from(w);
        let mut halvings = Vec::new();
        let mut last = &pixels;
        while last.width.min(last.height) / 2 >= STEP_SIDE {
            let next = halved(last, 1)?;
            let next_scale = f64::from(next.width) / f64::from(w);
            halvings.push((next, next_scale));
            last = &halvings[halvings.len() - 1].0;
        }
        Ok(Self {
            pixels,
            scale,
            halvings,
        })
    }

    /// The size a step of a drag under `corrections` is corrected at: the largest of the
    /// reduced picture and its halvings whose pixels cost at most [`STEP_NANOS`] by
    /// [`STEP_COST`], or the smallest halving.
    #[must_use]
    pub fn step_size(&self, corrections: &Corrections) -> (u32, u32) {
        self.step_size_for(corrections, (u32::MAX, u32::MAX))
    }

    /// [`Preview::step_size`] for a picture drawn at `drawn` pixels: of the reduced picture and
    /// its halvings within the step's time, the smallest still at least `drawn`, or the largest
    /// within it when none is that large.
    #[must_use]
    pub fn step_size_for(&self, corrections: &Corrections, drawn: (u32, u32)) -> (u32, u32) {
        let (pixels, _) = self.step_source(corrections, drawn);
        (pixels.width, pixels.height)
    }

    fn step_source(&self, c: &Corrections, drawn: (u32, u32)) -> (&Pixels, f64) {
        let (table, mixed, sharp) = STEP_COST;
        let mut cost = if c.temperature != 6500 || c.saturation != 100_000 {
            mixed
        } else {
            table
        };
        if c.sharpness != 0 {
            cost += sharp;
        }
        let fits = |p: &Pixels| (f64::from(p.width) * f64::from(p.height)) * cost <= STEP_NANOS;
        let covers = |p: &Pixels| p.width >= drawn.0 && p.height >= drawn.1;
        let mut within = std::iter::once((&self.pixels, self.scale))
            .chain(self.halvings.iter().map(|(p, s)| (p, *s)))
            .filter(|(p, _)| fits(p));
        let largest = within.next();
        // Sizes fall along the list: the last one still covering the drawn size is the smallest.
        let smallest = std::iter::once(largest)
            .flatten()
            .chain(within)
            .take_while(|(p, _)| covers(p))
            .last();
        smallest
            .or(largest)
            .or_else(|| self.halvings.last().map(|(p, s)| (p, *s)))
            .unwrap_or((&self.pixels, self.scale))
    }

    /// A step of a drag: the picture under `corrections` at [`Preview::step_size`], to be drawn
    /// at the drawn size until the drag rests and [`Preview::correct`] gives the full preview.
    ///
    /// # Errors
    ///
    /// [`CorrectError::Value`] for a value outside its range.
    pub fn step(&self, corrections: &Corrections) -> Result<Pixels, CorrectError> {
        self.step_for(corrections, (u32::MAX, u32::MAX))
    }

    /// [`Preview::step`] for a picture drawn at `drawn` pixels, at
    /// [`Preview::step_size_for`]: a picture drawn small costs its drawn size.
    ///
    /// # Errors
    ///
    /// [`CorrectError::Value`] for a value outside its range.
    pub fn step_for(
        &self,
        corrections: &Corrections,
        drawn: (u32, u32),
    ) -> Result<Pixels, CorrectError> {
        corrections.check().map_err(CorrectError::Value)?;
        let (pixels, scale) = self.step_source(corrections, drawn);
        Ok(Pixels {
            width: pixels.width,
            height: pixels.height,
            samples: Samples::Eight(correct_scaled(pixels, corrections, scale)?),
        })
    }

    /// The reduced picture's size in pixels.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.pixels.width, self.pixels.height)
    }

    /// The reduced picture under `corrections`, as straight RGBA pixels: the corrected picture
    /// of [`correct_file`] at the reduced size, sharpening's radius scaled with it.
    ///
    /// # Errors
    ///
    /// [`CorrectError::Value`] for a value outside its range.
    pub fn correct(&self, corrections: &Corrections) -> Result<Pixels, CorrectError> {
        corrections.check().map_err(CorrectError::Value)?;
        Ok(Pixels {
            width: self.pixels.width,
            height: self.pixels.height,
            samples: Samples::Eight(correct_scaled(&self.pixels, corrections, self.scale)?),
        })
    }
}

/// `pixels` halved `shift` times, each output pixel the mean of the block it covers.
fn halved(pixels: &Pixels, shift: u32) -> Result<Pixels, ImageError> {
    let (w, h) = (pixels.width, pixels.height);
    let budget = u64::from(reduce::halved(w, shift)) * u64::from(reduce::halved(h, shift));
    let plan = reduce::plan(w, h, budget)?;
    let mut rows = reduce::Rows::new(plan);
    for row in pixels.to_rgba8().chunks_exact(w as usize * 4) {
        rows.push(row);
    }
    Ok(Pixels {
        width: plan.out_width(),
        height: plan.out_height(),
        samples: Samples::Eight(rows.finish()?),
    })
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

fn decode_file(bytes: &[u8], format: ImageFormat, budget: u64) -> Result<Pixels, ImageError> {
    let budget = budget.into();
    match format {
        ImageFormat::Png => crate::from_png::decode(bytes, budget),
        ImageFormat::Jpeg => crate::from_jpeg::decode(bytes, budget),
        ImageFormat::Gif => crate::from_gif::decode(bytes, budget),
        ImageFormat::Tiff => crate::from_tiff::decode(bytes, budget),
        ImageFormat::Bmp => crate::via_image::decode(bytes, Codec::Bmp, budget),
        ImageFormat::Webp => crate::via_image::decode(bytes, Codec::WebP, budget),
        other => Err(ImageError::Unsupported(other)),
    }
}

/// The tables one set of corrections uses, so no power is taken per pixel: the sRGB decoding of
/// each 8-bit level; the linear values at which the sRGB encoding and the gamma level step up; the
/// contrast map and the linear value of each of its levels; and, when neither temperature nor
/// saturation mixes the channels, the whole correction of each 8-bit level, as its level and its
/// encoding, which a partly transparent pixel is written from. A partly transparent pixel of a
/// mixed correction reads its encoding from the table [`encoded`] interpolates.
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
    /// The corrected level of each 8-bit level, and its sRGB-encoded value, when the channels
    /// are corrected apart.
    direct: Option<([u8; 256], [f64; 256])>,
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
            let corrected: [f64; 256] =
                array::from_fn(|level| tables.corrected(tables.linear[level]));
            let levels = corrected.map(|v| tables.level(v));
            let encoded = corrected.map(|v| encode_srgb(v.clamp(0.0, 1.0)));
            tables.direct = Some((levels, encoded));
        }
        tables
    }

    /// One channel's linear light after brightness and contrast.
    fn corrected(&self, v: f64) -> f64 {
        let mut v = v;
        if let Some(gain) = self.gain {
            v = if gain.is_infinite() { 1.0 } else { v * gain };
        }
        if let Some((_, lin)) = &self.contrast {
            v = lin[level_of(&self.gamma, v)];
        }
        v
    }

    /// The level linear light `v` is encoded as.
    fn level(&self, v: f64) -> u8 {
        // In 0..=255: a level index.
        level_of(&self.encode, v) as u8
    }
}

/// The straight byte a channel is written as beside the written alpha `a`, from its `level` and
/// its sRGB-encoded value in [0, 1] (`encoded`, read only for a partly transparent pixel): its
/// level when the pixel is opaque, else the colour multiplied by alpha, rounded to a whole level
/// and divided by alpha again, as PowerPoint 16.114 writes a partly transparent pixel
/// (`pc-alpha`: within one premultiplied level of every pixel).
fn written(level: u8, encoded: impl FnOnce() -> f64, a: u8) -> u8 {
    if a == u8::MAX {
        return level;
    }
    let alpha = f64::from(a);
    let premultiplied = libm::round(encoded() * alpha);
    // In 0..=255 by the `min`: `premultiplied` is at most `alpha`.
    libm::round(premultiplied * 255.0 / alpha).min(255.0) as u8
}

/// The points [`encoded`] interpolates the sRGB encoding between: 4096 equal steps of linear
/// light.
const ENCODED_STEPS: usize = 4096;

/// The sRGB encoding at each of [`ENCODED_STEPS`] steps of linear light, taken once.
fn encoded_table() -> &'static [f64; ENCODED_STEPS + 1] {
    static TABLE: OnceLock<[f64; ENCODED_STEPS + 1]> = OnceLock::new();
    TABLE.get_or_init(|| array::from_fn(|i| encode_srgb(i as f64 / ENCODED_STEPS as f64)))
}

/// The sRGB encoding of linear light `v`, clamped to [0, 1], interpolated in [`encoded_table`]:
/// within 0.005 of a level of the encoding itself, so a partly transparent pixel of a mixed
/// correction takes no power of its own.
fn encoded(v: f64) -> f64 {
    let table = encoded_table();
    let x = v.clamp(0.0, 1.0) * ENCODED_STEPS as f64;
    // In 0..=ENCODED_STEPS by the clamp.
    let i = (libm::floor(x) as usize).min(ENCODED_STEPS - 1);
    let t = x - i as f64;
    table[i] + (table[i + 1] - table[i]) * t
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
///
/// # Errors
///
/// [`CorrectError::Refused`] with [`Refusal::TooLarge`] when sharpening or softening would hold
/// more than [`WORK_BUDGET`].
pub fn correct_pixels(pixels: &Pixels, corrections: &Corrections) -> Result<Vec<u8>, CorrectError> {
    correct_scaled(pixels, corrections, 1.0)
}

/// [`correct_pixels`] of a picture `scale` times the size of the one the corrections were set
/// on: sharpening's radius, a number of the original's pixels, is scaled with it.
fn correct_scaled(
    pixels: &Pixels,
    corrections: &Corrections,
    scale: f64,
) -> Result<Vec<u8>, CorrectError> {
    let tables = Tables::new(corrections);
    let source = match &pixels.samples {
        Samples::Eight(v) => Cow::Borrowed(v.as_slice()),
        Samples::Sixteen(v) => Cow::Owned(v.iter().map(|&s| sixteen_to_eight(s)).collect()),
    };
    if corrections.sharpness != 0 {
        // In `usize` on every target the crate builds for.
        let (w, h) = (pixels.width as usize, pixels.height as usize);
        return sharpened(&source, (w, h), corrections, &tables, scale)
            .map_err(CorrectError::Refused);
    }
    let alpha_map = tables.contrast.as_ref().map(|(map, _)| *map);
    let mut out = Vec::with_capacity(source.len());
    for px in source.as_chunks::<4>().0 {
        match &tables.direct {
            Some((levels, encodings)) => {
                let a = alpha_map.map_or(px[3], |map| map[usize::from(px[3])]);
                if a == 0 {
                    // A fully transparent pixel is written black (measured in PowerPoint 16.114).
                    out.extend_from_slice(&[0; 4]);
                    continue;
                }
                if px[3] == 0 {
                    // A fully transparent pixel keeps no colour, whatever alpha contrast gives it
                    // (measured in PowerPoint 16.114, `pc-kinds`).
                    out.extend_from_slice(&[0, 0, 0, a]);
                    continue;
                }
                let [r, g, b] = [px[0], px[1], px[2]]
                    .map(|v| written(levels[usize::from(v)], || encodings[usize::from(v)], a));
                out.extend_from_slice(&[r, g, b, a]);
            }
            None if px[3] == 0 => {
                // As above: no colour, the alpha contrast gives it.
                out.extend_from_slice(&[0, 0, 0, alpha_map.map_or(0, |map| map[0])]);
            }
            None => {
                let rgb = [px[0], px[1], px[2]].map(|v| tables.linear[usize::from(v)]);
                let alpha = f64::from(px[3]) / 255.0;
                out.extend_from_slice(&finish(rgb, alpha, corrections, &tables));
            }
        }
    }
    Ok(out)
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
    let [r, g, b] = rgb.map(|v| {
        let v = t.corrected(v);
        written(t.level(v), || encoded(v), a)
    });
    [r, g, b, a]
}

/// The largest standard deviation, in pixels, the Gaussian is applied at directly; past it a
/// blur is applied to the picture reduced ([`blurred_reduced`]). Every measured bake lies
/// below it (soften -100 % on a 1600 pixel side reaches it).
const DIRECT_SIGMA: f64 = 8.0;

/// The standard deviation, in reduced pixels, a blur past [`DIRECT_SIGMA`] is applied at, at
/// most: the reduction factor is `ceil(σ / REDUCED_SIGMA)`.
const REDUCED_SIGMA: f64 = 2.5;

/// The bytes sharpness may hold beside the picture it reads and the pixels it writes: the
/// size of a picture at the pixel budget's four bytes a pixel (48 MiB).
pub const WORK_BUDGET: usize = MAX_PIXELS as usize * 4;

/// A normalized Gaussian kernel of standard deviation `sigma`, each weight the Gaussian
/// integrated over its pixel, and its radius, `ceil(3 sigma)` and at least 1. At a small
/// `sigma` the integral, not the Gaussian's value at the pixel's centre, is what PowerPoint
/// 16.114 spreads (soften -25 % on a 256 pixel picture, `sigma` 0.32: 236 at a white impulse on
/// grey 128, where the value at the centre gives 252).
fn gaussian(sigma: f64) -> (Vec<f64>, usize) {
    // At most ceil(3 DIRECT_SIGMA) = 24: a larger sigma is applied reduced.
    let radius = (libm::ceil(3.0 * sigma) as usize).max(1);
    let scale = 1.0 / (sigma * SQRT_2);
    let weights: Vec<f64> = (0..=2 * radius)
        .map(|i| {
            let d = i as f64 - radius as f64;
            0.5 * (libm::erf((d + 0.5) * scale) - libm::erf((d - 0.5) * scale))
        })
        .collect();
    let sum: f64 = weights.iter().sum();
    (weights.into_iter().map(|w| w / sum).collect(), radius)
}

/// The bytes [`blurred_rows`] holds for a `w` by `h` picture and a kernel of `radius`: the rows
/// the kernel spans, a source line and the column sums, 32 bytes a pixel.
fn window_bytes(w: usize, h: usize, radius: usize) -> Option<usize> {
    (2 * radius + 1)
        .min(h)
        .checked_add(2)?
        .checked_mul(w)?
        .checked_mul(32)
}

/// Blurs the `w` by `h` picture whose rows `row` gives (premultiplied linear RGBA) with
/// `kernel`, along rows and then columns, a pixel past the edge the nearest edge pixel's
/// value, handing each blurred row to `emit` top first. Holds the rows the kernel spans only.
fn blurred_rows(
    (w, h): (usize, usize),
    (kernel, radius): (&[f64], usize),
    row: impl Fn(usize, &mut Vec<[f64; 4]>),
    mut emit: impl FnMut(usize, &[[f64; 4]]),
) {
    let mut line = Vec::with_capacity(w);
    let mut horizontal = |y: usize| -> Vec<[f64; 4]> {
        line.clear();
        row(y, &mut line);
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
            rows.push_back(horizontal(first + rows.len()));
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
        emit(y, &column);
    }
}

/// How a blur of standard deviation `sigma` over a `w` by `h` picture is made, and the bytes
/// it holds: directly, or on the picture reduced by a factor.
#[derive(Clone, Copy, Debug, PartialEq)]
enum BlurPlan {
    Direct {
        sigma: f64,
        bytes: usize,
    },
    Reduced {
        factor: usize,
        sigma: f64,
        pad: usize,
        bytes: usize,
    },
}

impl BlurPlan {
    /// The plan for `sigma` over `w` by `h`; `None` when it holds more than [`WORK_BUDGET`].
    fn new(sigma: f64, (w, h): (usize, usize)) -> Option<Self> {
        let plan = if sigma <= DIRECT_SIGMA {
            let (_, radius) = gaussian(sigma);
            Self::Direct {
                sigma,
                bytes: window_bytes(w, h, radius)?,
            }
        } else {
            // In 4..: sigma past DIRECT_SIGMA over REDUCED_SIGMA.
            let factor = libm::ceil(sigma / REDUCED_SIGMA) as usize;
            let f = factor as f64;
            // The reduction's box and the enlargement's tent add (f² - 1) / 12 and (f² - 1) / 6
            // of variance in the picture's pixels; the reduced blur makes the rest.
            let reduced = libm::sqrt(sigma * sigma - (f * f - 1.0) / 4.0) / f;
            // The picture is extended by its edge pixels as far as the blur reaches, so the
            // reduced picture's edge blocks hold the edge as the direct blur sees it.
            let pad = libm::ceil(3.0 * sigma) as usize;
            let (rw, rh) = (
                w.checked_add(2 * pad)?.div_ceil(factor),
                h.checked_add(2 * pad)?.div_ceil(factor),
            );
            let (_, radius) = gaussian(reduced);
            // Two reduced pictures at 16 bytes a pixel, the reduced blur's rows, and two rows of
            // the enlargement.
            let bytes = rw
                .checked_mul(rh)?
                .checked_mul(32)?
                .checked_add(window_bytes(rw, rh, radius)?)?
                .checked_add(w.checked_mul(64)?)?;
            Self::Reduced {
                factor,
                sigma: reduced,
                pad,
                bytes,
            }
        };
        let bytes = match plan {
            Self::Direct { bytes, .. } | Self::Reduced { bytes, .. } => bytes,
        };
        (bytes <= WORK_BUDGET).then_some(plan)
    }
}

/// Blurs the `w` by `h` picture whose rows `row` gives as `plan` says, handing each blurred row
/// to `emit` top first.
fn blur(
    plan: BlurPlan,
    (w, h): (usize, usize),
    row: impl Fn(usize, &mut Vec<[f64; 4]>),
    emit: impl FnMut(usize, &[[f64; 4]]),
) {
    match plan {
        BlurPlan::Direct { sigma, .. } => {
            let (kernel, radius) = gaussian(sigma);
            blurred_rows((w, h), (&kernel, radius), row, emit);
        }
        BlurPlan::Reduced {
            factor, sigma, pad, ..
        } => {
            blurred_reduced((w, h), (factor, pad), sigma, row, emit);
        }
    }
}

/// A blur past [`DIRECT_SIGMA`]: the picture extended by `pad` pixels of its edge on every
/// side, reduced by `factor` (each pixel the mean of the block it covers), blurred there at
/// `sigma` reduced pixels, and enlarged back linearly between the reduced pixels' centres. The
/// work and the bytes held follow the picture's pixels, not the blur's reach.
fn blurred_reduced(
    (w, h): (usize, usize),
    (factor, pad): (usize, usize),
    sigma: f64,
    row: impl Fn(usize, &mut Vec<[f64; 4]>),
    mut emit: impl FnMut(usize, &[[f64; 4]]),
) {
    let (pw, ph) = (w + 2 * pad, h + 2 * pad);
    let (rw, rh) = (pw.div_ceil(factor), ph.div_ceil(factor));
    let mut reduced = vec![[0.0_f32; 4]; rw * rh];
    let mut line = Vec::with_capacity(w);
    let mut sums = vec![[0.0_f64; 4]; rw];
    let mut counts = vec![0u32; rw];
    for ry in 0..rh {
        sums.iter_mut().for_each(|s| *s = [0.0; 4]);
        counts.iter_mut().for_each(|c| *c = 0);
        for py in ry * factor..((ry + 1) * factor).min(ph) {
            line.clear();
            row(py.saturating_sub(pad).min(h - 1), &mut line);
            for px in 0..pw {
                let v = line[px.saturating_sub(pad).min(w - 1)];
                for (s, c) in sums[px / factor].iter_mut().zip(v) {
                    *s += c;
                }
                counts[px / factor] += 1;
            }
        }
        for (rx, (s, n)) in sums.iter().zip(&counts).enumerate() {
            let n = f64::from((*n).max(1));
            // Stored at single precision: a mean of linear values in [0, 1].
            reduced[ry * rw + rx] = s.map(|v| (v / n) as f32);
        }
    }
    let (kernel, radius) = gaussian(sigma);
    let mut blurred = vec![[0.0_f32; 4]; rw * rh];
    blurred_rows(
        (rw, rh),
        (&kernel, radius),
        |y, out| {
            out.extend(
                reduced[y * rw..(y + 1) * rw]
                    .iter()
                    .map(|p| p.map(f64::from)),
            )
        },
        |y, r| {
            for (dst, src) in blurred[y * rw..(y + 1) * rw].iter_mut().zip(r) {
                *dst = src.map(|v| v as f32);
            }
        },
    );
    drop(reduced);
    // Where an output pixel's centre, `pad` into the extended picture, falls among the reduced
    // pixels' centres.
    let place = |i: usize, n: usize| -> (usize, usize, f64) {
        let at = (((i + pad) as f64 + 0.5) / factor as f64 - 0.5).clamp(0.0, (n - 1) as f64);
        let lo = libm::floor(at) as usize;
        (lo, (lo + 1).min(n - 1), at - lo as f64)
    };
    let mut out = vec![[0.0; 4]; w];
    for y in 0..h {
        let (y0, y1, ty) = place(y, rh);
        for (x, px) in out.iter_mut().enumerate() {
            let (x0, x1, tx) = place(x, rw);
            let at = |yy: usize, xx: usize| blurred[yy * rw + xx].map(f64::from);
            let (a, b, c, d) = (at(y0, x0), at(y0, x1), at(y1, x0), at(y1, x1));
            *px = array::from_fn(|i| {
                let top = a[i] + (b[i] - a[i]) * tx;
                let bottom = c[i] + (d[i] - c[i]) * tx;
                top + (bottom - top) * ty
            });
        }
        emit(y, &out);
    }
}

/// The pixels of `source` (straight RGBA bytes, `w` by `h`) under the corrections `c` whose
/// sharpness is not 0, then corrected by the rest of the chain. Softening blurs linear light
/// multiplied by alpha, alpha with it, and divides by the blurred alpha. Sharpening keeps
/// alpha and moves each pixel's straight linear colour away from the blur of its
/// neighbourhood, each neighbour weighed by its alpha (the blur of the colour multiplied by
/// alpha, divided by the blurred alpha), as PowerPoint 16.114 sharpens a partly transparent
/// picture (`pc-alpha`).
///
/// Sharpen's `σ` is `4a` pixels of the picture the corrections were set on, at most 4, times
/// `scale`: its kernel spans at most 25 rows. Soften's `σ` is `0.005 |a|` times the longer
/// side, applied directly up to [`DIRECT_SIGMA`] (at most 49 rows) and on the picture reduced
/// past it, so the work grows with the pixels and the kernel at most 49 wide, never with the
/// side. What is held beside `source` and the output is planned before anything is
/// allocated and is at most [`WORK_BUDGET`].
fn sharpened(
    source: &[u8],
    (w, h): (usize, usize),
    c: &Corrections,
    t: &Tables,
    scale: f64,
) -> Result<Vec<u8>, Refusal> {
    if w == 0 || h == 0 {
        return Ok(Vec::new());
    }
    let amount = f64::from(c.sharpness) / 100_000.0;
    let sigma = if amount > 0.0 {
        4.0 * amount * scale
    } else {
        0.005 * -amount * w.max(h) as f64
    };
    let plan = BlurPlan::new(sigma, (w, h)).ok_or(Refusal::TooLarge)?;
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
    let mut out = Vec::with_capacity(source.len());
    blur(
        plan,
        (w, h),
        |y, line| line.extend(pixels[y * w..(y + 1) * w].iter().map(premultiplied)),
        |y, blurred| {
            for (x, b) in blurred.iter().enumerate() {
                let px = &pixels[y * w + x];
                let (rgb, alpha) = if amount > 0.0 {
                    let straight = [px[0], px[1], px[2]].map(|v| t.linear[usize::from(v)]);
                    let around = if b[3] > 0.0 {
                        [b[0], b[1], b[2]].map(|v| v / b[3])
                    } else {
                        straight
                    };
                    let rgb = array::from_fn(|i| {
                        (straight[i] + amount * (straight[i] - around[i])).clamp(0.0, 1.0)
                    });
                    (rgb, f64::from(px[3]) / 255.0)
                } else {
                    let alpha = b[3].clamp(0.0, 1.0);
                    let rgb = if alpha > 0.0 {
                        [b[0], b[1], b[2]].map(|c| (c / alpha).clamp(0.0, 1.0))
                    } else {
                        [0.0; 3]
                    };
                    (rgb, alpha)
                };
                out.extend_from_slice(&finish(rgb, alpha, c, t));
            }
        },
    );
    Ok(out)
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

/// An RGBA PNG of straight 8-bit samples, at the fast deflate level.
///
/// # Errors
///
/// [`CorrectError::Encode`] when the encoder refuses the size or the samples.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, CorrectError> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of ramps, blocks and single pixels, premultiplied linear, opaque.
    fn picture(w: usize, h: usize) -> Vec<[f64; 4]> {
        let t = Tables::new(&Corrections::NEUTRAL);
        (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let level = |v: usize| t.linear[v % 256];
                let r = if (x / 16 + y / 16) % 2 == 0 { 230 } else { 20 };
                let g = x * 255 / w;
                let b = if x % 37 == 0 && y % 29 == 0 {
                    255
                } else {
                    y * 255 / h
                };
                [level(r), level(g), level(b), 1.0]
            })
            .collect()
    }

    fn blurred(plan: BlurPlan, (w, h): (usize, usize), source: &[[f64; 4]]) -> Vec<u8> {
        let mut out = Vec::new();
        blur(
            plan,
            (w, h),
            |y, line| line.extend_from_slice(&source[y * w..(y + 1) * w]),
            |_, row| {
                for px in row {
                    out.extend(
                        px[..3]
                            .iter()
                            .map(|&v| to_level(encode_srgb(v.clamp(0.0, 1.0)))),
                    );
                }
            },
        );
        out
    }

    /// The most a blur made on the reduced picture differs from the direct one, in levels:
    /// soften -100 % on sides of 1640 to 4096 pixels (σ 8.2 to 20.5), on a picture of hard
    /// edges, single pixels and ramps.
    const REDUCED_LEVELS: u8 = 4;

    #[test]
    fn a_blur_on_the_reduced_picture_stays_near_the_direct_one() {
        let (w, h) = (400, 300);
        let source = picture(w, h);
        let mut worst = (0, 0.0, 0, 0, 0, 0);
        for sigma in [8.2, 10.0, 14.0, 20.5] {
            let reduced = BlurPlan::new(sigma, (w, h)).expect("planned");
            assert!(matches!(reduced, BlurPlan::Reduced { .. }), "{sigma}");
            let direct = BlurPlan::Direct { sigma, bytes: 0 };
            let a = blurred(direct, (w, h), &source);
            let b = blurred(reduced, (w, h), &source);
            let (at, max) = a
                .iter()
                .zip(&b)
                .map(|(x, y)| x.abs_diff(*y))
                .enumerate()
                .max_by_key(|(_, d)| *d)
                .unwrap_or((0, 0));
            if max > worst.0 {
                worst = (max, sigma, (at / 3) % w, at / 3 / w, a[at], b[at]);
            }
        }
        assert!(worst.0 <= REDUCED_LEVELS, "{worst:?}");
    }

    /// The plan holds at most the budget: sharpening a picture just narrower than the widest
    /// its rows fit is planned, one just wider refused, before anything is allocated.
    #[test]
    fn a_blur_past_the_budget_is_refused_before_it_allocates() {
        // Sharpen 100 %: σ 4, a radius of 12, 27 rows of 32 bytes a pixel held.
        let widest = WORK_BUDGET / (27 * 32);
        assert!(BlurPlan::new(4.0, (widest, 30)).is_some());
        assert!(BlurPlan::new(4.0, (widest + 1, 30)).is_none());
        // Soften past σ 8 holds the reduced pictures: a picture at the pixel budget fits.
        let side = 4096;
        assert!(BlurPlan::new(0.005 * side as f64, (side, 3072)).is_some());
    }
}
