//! ECMA-376 §20.1.2.3 color transforms.
//!
//! OOXML stores transform amounts as integer per-mille values (1/100000),
//! e.g. `<lumMod val="50000"/>` means 50%. [`PerMille`] preserves this raw
//! integer, and [`Angle60k`] preserves the 60000ths of a degree that the
//! hue transforms are written in.
//!
//! # Order of application
//!
//! `EG_ColorTransform` is an `xsd:choice` repeated `maxOccurs="unbounded"`,
//! and `PowerPoint` applies the children in the order written: the stages
//! below do not commute (`redMod` then `lumMod` draws `C0504D` as `BC1E1B`,
//! `lumMod` then `redMod` as `A73431`; `tint` then `satMod` draws `9BBB59`
//! as `DAFDA7`, `satMod` then `tint` as `E1FFBC`). A struct of optional
//! fields cannot hold that order, so [`ColorTransform::order`] records it
//! and [`apply_color_transforms`] applies the transforms written next to
//! each other in one stage together, stage by stage in the order written.
//! A transform with no written order (one built in code), and whatever
//! fields a written order leaves out, take the stages in this order:
//!
//! 1. the HSL stage - `hue`, `hueOff`, `hueMod`, `sat`, `satOff`, `satMod`,
//!    `lum`, `lumOff`, `lumMod`
//! 2. the channel stage - `red`, `redOff`, `redMod` and the green and blue
//!    triples, in linear light
//! 3. `comp`, `inv` (in linear light), `gray`
//! 4. `gamma`, `invGamma`
//! 5. `tint`, `shade`
//!
//! `alpha`, `alphaOff` and `alphaMod` act on opacity alone and are applied
//! last. Within a stage, a set value is applied before its offset and its
//! modulation, which is the order the standard's own wording implies: the
//! offset shifts and the modulation scales whatever the component then
//! holds.

mod order;

use order::Stage;
pub use order::{TransformKind, WrittenOrder};

use crate::hsl::Hsl;
use crate::rgb::{ResolvedColor, Rgb};

/// Per-mille fraction (1/100000), the raw OOXML transform amount unit.
///
/// Example: `PerMille(50000)` represents 50%.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PerMille(pub i32);

impl PerMille {
    /// Wraps a raw integer per-mille value.
    #[inline]
    #[must_use]
    pub const fn new(value: i32) -> Self {
        Self(value)
    }

    /// Converts to a fractional `f64` (e.g. `50000` -> `0.5`).
    #[inline]
    #[must_use]
    pub fn as_f64(self) -> f64 {
        f64::from(self.0) / 100_000.0
    }
}

/// Angle in 60000ths of a degree, the unit `ST_Angle` and
/// `ST_PositiveFixedAngle` are written in (`21600000` is a full turn).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Angle60k(pub i32);

impl Angle60k {
    /// Wraps a raw angle value.
    #[inline]
    #[must_use]
    pub const fn new(value: i32) -> Self {
        Self(value)
    }

    /// Converts to degrees.
    #[inline]
    #[must_use]
    pub fn as_degrees(self) -> f64 {
        f64::from(self.0) / 60_000.0
    }

    /// Converts to a turn fraction, the unit [`Hsl::h`] is held in.
    #[inline]
    #[must_use]
    pub fn as_turns(self) -> f64 {
        self.as_degrees() / 360.0
    }
}

/// Set of OOXML color transforms applied to a base color.
///
/// Mirrors the elements found inside an `<a:srgbClr>` / `<a:schemeClr>` /
/// `<a:sysClr>` / `<a:prstClr>` / `<a:hslClr>` / `<a:scrgbClr>` node. Fields
/// are `Option`al because each is independently optional in the source XML,
/// and the five flag transforms are `bool` because their elements are empty.
// The five flag transforms are five separate elements of the schema's own
// choice, so they are five fields. Folding them into one set would lose the
// one-to-one mapping the rest of the struct keeps with `EG_ColorTransform`.
#[allow(clippy::struct_excessive_bools)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ColorTransform {
    /// `<a:lum val="..."/>` - sets HSL luminance.
    pub lum: Option<PerMille>,
    /// `<a:lumMod val="..."/>` - multiplies HSL luminance.
    pub lum_mod: Option<PerMille>,
    /// `<a:lumOff val="..."/>` - adds to HSL luminance.
    pub lum_off: Option<PerMille>,
    /// `<a:sat val="..."/>` - sets HSL saturation.
    pub sat: Option<PerMille>,
    /// `<a:satMod val="..."/>` - multiplies HSL saturation.
    pub sat_mod: Option<PerMille>,
    /// `<a:satOff val="..."/>` - adds to HSL saturation.
    pub sat_off: Option<PerMille>,
    /// `<a:hue val="..."/>` - sets HSL hue.
    pub hue: Option<Angle60k>,
    /// `<a:hueOff val="..."/>` - adds to HSL hue.
    pub hue_off: Option<Angle60k>,
    /// `<a:hueMod val="..."/>` - multiplies HSL hue.
    pub hue_mod: Option<PerMille>,
    /// `<a:red val="..."/>` - sets the red channel to that share of full scale.
    pub red: Option<PerMille>,
    /// `<a:redOff val="..."/>` - shifts the red channel by that share of full scale.
    pub red_off: Option<PerMille>,
    /// `<a:redMod val="..."/>` - multiplies the red channel.
    pub red_mod: Option<PerMille>,
    /// `<a:green val="..."/>` - sets the green channel.
    pub green: Option<PerMille>,
    /// `<a:greenOff val="..."/>` - shifts the green channel.
    pub green_off: Option<PerMille>,
    /// `<a:greenMod val="..."/>` - multiplies the green channel.
    pub green_mod: Option<PerMille>,
    /// `<a:blue val="..."/>` - sets the blue channel.
    pub blue: Option<PerMille>,
    /// `<a:blueOff val="..."/>` - shifts the blue channel.
    pub blue_off: Option<PerMille>,
    /// `<a:blueMod val="..."/>` - multiplies the blue channel.
    pub blue_mod: Option<PerMille>,
    /// `<a:comp/>` - the complement, the colour that averages to grey with
    /// the input.
    pub comp: bool,
    /// `<a:inv/>` - the inverse, each channel subtracted from full scale.
    pub inv: bool,
    /// `<a:gray/>` - the grey of the same relative luminance.
    pub gray: bool,
    /// `<a:gamma/>` - the sRGB gamma shift.
    pub gamma: bool,
    /// `<a:invGamma/>` - the inverse sRGB gamma shift.
    pub inv_gamma: bool,
    /// `<a:tint val="..."/>` - the share of the colour kept, the rest white, in linear light.
    pub tint: Option<PerMille>,
    /// `<a:shade val="..."/>` - RGB blend toward black.
    pub shade: Option<PerMille>,
    /// `<a:alpha val="..."/>` - opacity (overrides any prior alpha).
    pub alpha: Option<PerMille>,
    /// `<a:alphaOff val="..."/>` - shifts opacity.
    pub alpha_off: Option<PerMille>,
    /// `<a:alphaMod val="..."/>` - multiplies opacity.
    pub alpha_mod: Option<PerMille>,
    /// The order the transforms were written in, empty for a transform
    /// built in code (the module documentation).
    #[cfg_attr(feature = "serde", serde(default))]
    pub order: WrittenOrder,
}

/// Applies a [`ColorTransform`] to a [`ResolvedColor`].
///
/// The stages and the reasoning behind their order are in the module
/// documentation. Each transform's definition is ECMA-376 §20.1.2.3 as
/// worded in the Part 3 primer's colour-transform table.
#[must_use]
pub fn apply_color_transforms(input: ResolvedColor, transform: &ColorTransform) -> ResolvedColor {
    let mut alpha = input.alpha;

    // The colour is held in linear light, in whole steps, from the first
    // stage to the last, and stored as a byte only at the end: see
    // `apply_hsl`. The channel transforms and the inverse act on linear
    // light too; the complement, the grey and the gamma shifts are stated
    // on bytes, so the colour passes through a byte there.
    let mut light = LinearRgb::of_rgb(input.rgb);

    // Each run of transforms written next to each other in one stage is
    // carried out of `rest` and applied; what is left takes the staged order.
    let mut rest = *transform;
    let mut run = ColorTransform::default();
    let mut run_stage = None;
    for kind in transform.order.iter() {
        let stage = kind.stage();
        if let Some(previous) = run_stage.filter(|&s| s != stage) {
            light = apply_stage(previous, light, &std::mem::take(&mut run));
        }
        run_stage = Some(stage);
        kind.carry(&mut rest, &mut run);
    }
    if let Some(last) = run_stage {
        light = apply_stage(last, light, &run);
    }
    for stage in Stage::STAGED {
        light = apply_stage(stage, light, &rest);
    }
    let rgb = light.to_rgb();

    if let Some(a) = transform.alpha {
        alpha = a.as_f64();
    }
    if let Some(a) = transform.alpha_off {
        alpha += a.as_f64();
    }
    if let Some(a) = transform.alpha_mod {
        alpha *= a.as_f64();
    }
    alpha = alpha.clamp(0.0, 1.0);

    ResolvedColor { rgb, alpha }
}

/// Applies the transforms of `stage` that `t` sets.
fn apply_stage(stage: Stage, light: LinearRgb, t: &ColorTransform) -> LinearRgb {
    match stage {
        Stage::Hsl if t.touches_hsl() => apply_hsl(light, t),
        Stage::Channels if t.touches_channels() => apply_channels(light, t),
        Stage::Comp if t.comp => LinearRgb::of_rgb(complement(light.to_rgb())),
        Stage::Inv if t.inv => light.map(|c| LINEAR_STEPS - c),
        Stage::Gray if t.gray => LinearRgb::of_rgb(grayscale(light.to_rgb())),
        Stage::Gamma if t.gamma => LinearRgb::of_rgb(map_channels(light.to_rgb(), srgb_encode)),
        Stage::InvGamma if t.inv_gamma => {
            LinearRgb::of_rgb(map_channels(light.to_rgb(), srgb_decode))
        }
        Stage::Tint => t.tint.map_or(light, |a| apply_tint(light, a.as_f64())),
        Stage::Shade => t.shade.map_or(light, |a| apply_shade(light, a.as_f64())),
        _ => light,
    }
}

impl ColorTransform {
    /// Whether any transform in the HSL stage is set.
    fn touches_hsl(&self) -> bool {
        self.hue.is_some()
            || self.hue_off.is_some()
            || self.hue_mod.is_some()
            || self.sat.is_some()
            || self.sat_off.is_some()
            || self.sat_mod.is_some()
            || self.lum.is_some()
            || self.lum_off.is_some()
            || self.lum_mod.is_some()
    }

    /// Whether any transform in the channel stage is set.
    fn touches_channels(&self) -> bool {
        self.red.is_some()
            || self.red_off.is_some()
            || self.red_mod.is_some()
            || self.green.is_some()
            || self.green_off.is_some()
            || self.green_mod.is_some()
            || self.blue.is_some()
            || self.blue_off.is_some()
            || self.blue_mod.is_some()
    }
}

/// The HSL stage: hue, saturation and luminance are set, shifted and scaled
/// in that order.
///
/// `PowerPoint` works the HSL triple out from the colour it holds in linear
/// light, encoded to sRGB without rounding to a byte, and holds the result
/// in linear light again. Measured in `PowerPoint` for Mac 16.113:
/// rectangles of 86 colours under eight `satMod` values from 33.333% to
/// 200%, two `satOff`, two `lumMod`, `lumMod` with `lumOff`, and `shade`
/// followed by `satMod` or `tint` followed by `satMod`, saved as PDF, drew
/// 1375 of the 1376 colours this way. Working from the byte instead left
/// 320 one unit off, among them `4F81BD` shaded by half, shaded 95% and
/// saturated 105% drawn `355B89` where `PowerPoint` drew `345B89`. The one
/// left (`EEF5F7` at `satMod` 200%, blue `FC` for `FB`) encodes to 251.5000004.
///
/// A saturation below zero is kept too, which turns the hue half a turn:
/// `C8CBCC` with `satOff` -25% draws `D5C4BF`, not the grey `CACACA`.
fn apply_hsl(light: LinearRgb, t: &ColorTransform) -> LinearRgb {
    let [r, g, b] = light.0.map(|c| srgb_encode(c / LINEAR_STEPS));
    let Hsl { h, s, l } = Hsl::from_unit_rgb(r, g, b);

    let mut new_h = t.hue.map_or(h, Angle60k::as_turns);
    if let Some(off) = t.hue_off {
        new_h += off.as_turns();
    }
    if let Some(m) = t.hue_mod {
        new_h *= m.as_f64();
    }
    new_h = new_h.rem_euclid(1.0);

    // A set value replaces the component, then the offset and the
    // modulation act on what it holds.
    let mut new_s = t.sat.map_or(s, PerMille::as_f64);
    new_s =
        new_s * t.sat_mod.map_or(1.0, PerMille::as_f64) + t.sat_off.map_or(0.0, PerMille::as_f64);

    let mut new_l = t.lum.map_or(l, PerMille::as_f64);
    new_l =
        new_l * t.lum_mod.map_or(1.0, PerMille::as_f64) + t.lum_off.map_or(0.0, PerMille::as_f64);

    // A saturation past full is kept, and the channels it pushes out of
    // range are clamped instead: PowerPoint draws 4472C4 with satMod 300%
    // as 004EFF and 70AD47 with satMod 250% as 61FA00, which clamping the
    // saturation first would draw as 0961FF and 62F400.
    let unit = Hsl::new(new_h, new_s, new_l.clamp(0.0, 1.0)).to_unit_rgb();
    LinearRgb(unit.map(linear_of_unit))
}

/// The channel stage: each of red, green and blue is set to a share of
/// full light, shifted by a share of full light and scaled, in linear light
/// counted in whole steps.
///
/// Measured in `PowerPoint` for Mac 16.113.4: ten colours under `redMod`
/// 50% and 200%, `greenMod` 150%, `blueMod` 70%, `redOff` 20% and -20%,
/// `red` 50%, `green` 0 and `blue` 100% then `blueOff` -30%, saved as PDF,
/// drew all 90 this way (`testing/powerpoint-probes/vrt-variants`). The
/// standard's wording read on bytes drew `336699` at `redMod` 200% as
/// `666699` where `PowerPoint` drew `496699`.
fn apply_channels(light: LinearRgb, t: &ColorTransform) -> LinearRgb {
    let [r, g, b] = light.0;
    LinearRgb([
        channel(r, t.red, t.red_off, t.red_mod),
        channel(g, t.green, t.green_off, t.green_mod),
        channel(b, t.blue, t.blue_off, t.blue_mod),
    ])
}

fn channel(
    current: f64,
    set: Option<PerMille>,
    off: Option<PerMille>,
    modulate: Option<PerMille>,
) -> f64 {
    let mut v = set.map_or(current, |s| s.as_f64() * LINEAR_STEPS);
    if let Some(o) = off {
        v += o.as_f64() * LINEAR_STEPS;
    }
    if let Some(m) = modulate {
        v *= m.as_f64();
    }
    quantize_linear(v)
}

/// The complement: ECMA-376 §20.1.2.3 defines it as the colour that blends
/// with the input to produce a grey. Subtracting each channel from the sum
/// of the input's brightest and darkest channels satisfies that, because
/// every channel of the midpoint is then half that same sum.
fn complement(rgb: Rgb) -> Rgb {
    let max = rgb.r.max(rgb.g).max(rgb.b);
    let min = rgb.r.min(rgb.g).min(rgb.b);
    let sum = i32::from(max) + i32::from(min);
    let sub = |c: u8| -> u8 {
        let v = sum - i32::from(c);
        u8::try_from(v.clamp(0, 255)).unwrap_or(0)
    };
    Rgb::new(sub(rgb.r), sub(rgb.g), sub(rgb.b))
}

/// The grey: the stored bytes weighted by the Rec. 709 coefficients and
/// rounded, with no trip through linear light.
///
/// Measured in `PowerPoint` for Mac 16.113.4 on ten colours
/// (`testing/powerpoint-probes/vrt-variants`): `FF0000` greys to `363636`,
/// `336699` to `5F5F5F`, all ten as the weighted bytes; the relative
/// luminance in linear light would have drawn `7F7F7F` and `636363`. The
/// inverse, by contrast, acts on linear light (`apply_color_transforms`):
/// `336699` inverts to `FBEFD7`, not `CC9966`.
fn grayscale(rgb: Rgb) -> Rgb {
    let y = 0.2126 * f64::from(rgb.r) + 0.7152 * f64::from(rgb.g) + 0.0722 * f64::from(rgb.b);
    let v = round_clamp_u8(y);
    Rgb::new(v, v, v)
}

/// The sRGB electro-optical transfer function's inverse: a stored value to
/// linear light. IEC 61966-2-1.
#[must_use]
pub fn srgb_decode(v: f64) -> f64 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        libm::pow((v + 0.055) / 1.055, 2.4)
    }
}

/// Linear light to a stored sRGB value. IEC 61966-2-1.
#[must_use]
pub fn srgb_encode(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * libm::pow(v, 1.0 / 2.4) - 0.055
    }
}

fn map_channels(rgb: Rgb, f: fn(f64) -> f64) -> Rgb {
    let one = |c: u8| round_clamp_u8(f(f64::from(c) / 255.0) * 255.0);
    Rgb::new(one(rgb.r), one(rgb.g), one(rgb.b))
}

/// `tint`: the amount is the share of the colour kept, the rest being
/// white, blended in linear light. Measured in `PowerPoint`: `9BBB59`
/// with `tint 50%` draws `D5E0C4`, `tint 0%` draws white, and on
/// table-style fills of accent `5B9BD5` `tint 20000` draws `EAEFF7` and
/// `tint 40000` draws `D2DEEF`.
fn apply_tint(light: LinearRgb, tint: f64) -> LinearRgb {
    light.map(|c| c * tint + (1.0 - tint) * LINEAR_STEPS)
}

/// `shade`: the amount is the share of the colour kept, the rest being
/// black, scaled in linear light. Measured in `PowerPoint`: `C0504D`
/// with `shade 20%` draws `5B2121`, `shade 0%` draws black.
fn apply_shade(light: LinearRgb, shade: f64) -> LinearRgb {
    light.map(|c| c * shade)
}

/// A colour in linear light, each channel counted in whole
/// [`LINEAR_STEPS`] as `PowerPoint` holds it: see [`linear_of_byte`] and
/// [`quantize_linear`].
#[derive(Copy, Clone, Debug, PartialEq)]
struct LinearRgb([f64; 3]);

impl LinearRgb {
    fn of_rgb(rgb: Rgb) -> Self {
        Self([rgb.r, rgb.g, rgb.b].map(linear_of_byte))
    }

    fn to_rgb(self) -> Rgb {
        let [r, g, b] = self.0.map(byte_of_linear);
        Rgb::new(r, g, b)
    }

    /// Applies `f` to each channel's steps and rounds to a whole step.
    fn map(self, f: impl Fn(f64) -> f64) -> Self {
        Self(self.0.map(|c| quantize_linear(f(c))))
    }
}

/// The steps linear light is counted in: `PowerPoint` holds a channel in
/// linear light as a whole number of hundred-thousandths, as scRGB states
/// it (`ST_Percentage`), so full light is this many steps.
pub(crate) const LINEAR_STEPS: f64 = 100_000.0;

/// Linear light, counted in [`LINEAR_STEPS`], rounded to a whole step
/// with halves up and clamped to 0 ..= [`LINEAR_STEPS`].
///
/// Measured in `PowerPoint` for Mac 16.113: rectangles filled with every
/// byte value under `shade` 12.345%, 24%, 35%, 50%, 65%, 76%, 90% and 99%
/// and `tint` 12%, 35%, 45.678%, 50%, 65% and 88%, saved as PDF, drew all
/// 3584 channels as decoding the byte to whole steps, applying the
/// transform to the steps, rounding to whole steps again and encoding
/// gives them. Without the two roundings 8 were one unit off (`4F81BD`
/// shaded 35% drew green `69`, not `6A`); rounding halves to even left 2
/// off, and scaling a fraction of full light rather than the steps left 1.
pub(crate) fn quantize_linear(steps: f64) -> f64 {
    (steps + 0.5).floor().clamp(0.0, LINEAR_STEPS)
}

/// An unrounded sRGB share of full scale in linear light, in whole
/// [`LINEAR_STEPS`]; outside `[0, 1]` it is clamped first.
pub(crate) fn linear_of_unit(c: f64) -> f64 {
    quantize_linear(srgb_decode(c.clamp(0.0, 1.0)) * LINEAR_STEPS)
}

/// A stored byte in linear light, in whole [`LINEAR_STEPS`].
pub(crate) fn linear_of_byte(c: u8) -> f64 {
    quantize_linear(srgb_decode(f64::from(c) / 255.0) * LINEAR_STEPS)
}

/// Linear light in [`LINEAR_STEPS`] stored as a byte, rounded to the
/// nearest.
pub(crate) fn byte_of_linear(steps: f64) -> u8 {
    round_clamp_u8(srgb_encode((steps / LINEAR_STEPS).clamp(0.0, 1.0)) * 255.0)
}

pub(crate) fn round_clamp_u8(v: f64) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}
