//! The numbers a 3D shape is drawn with: Office's own light rigs, and one
//! row per preset read off what `PowerPoint` draws.
//!
//! ECMA-376 names the cameras, light rigs, materials and bevels and
//! leaves their rendering to the consumer. [MS-OI29500] publishes the
//! rigs' lights ([`RIGS`]); everything else here is a measurement.
//!
//! * A material row ([`MATERIALS`]) is how a material takes a rig's
//!   light, the same under every rig: a scale on the rig's diffuse light,
//!   two lobes on its specular lights and a mix toward a grey as the
//!   surface turns from the eye. It lights the face, its bevel and the
//!   extrusion's sides alike, fitted on PowerPoint for Mac 16.114 (probe
//!   `three-d-scenes`).
//! * A back light row is a fit of `colour = fill * D(n) + S(n)` over the
//!   lit colours of a disc carrying a 0.6 in circle bevel seen from
//!   behind, whose profile gives a known normal at every point: `D` is an
//!   ambient term plus three diffuse lights, `S` two specular lobes. Grey
//!   and blue discs were both measured where the row says so, which is
//!   what separates the multiplied part from the added one. PowerPoint
//!   lights the back with lights of its own, which the rig's do not
//!   reach.
//! * A bevel row is the slope of the preset's profile across its width,
//!   recovered from the lit colour of the four edges of a 12 pt bevel
//!   under `threePt` / `warmMatte`, and how high the profile stands there,
//!   read from its silhouette under a turned camera.
//! * A camera row is the projection of a rectangle's four shaded
//!   quadrants, and the side its extrusion shows.
//!
//! The rows of [`BACK_LIGHTS`], [`BACK_TINTS`] and [`BACK_GLANCES`] are
//! generated from SlideGlance 1's table (PowerPoint for Mac 16.113.2, read
//! back at 288 dpi) and compared with it field by field.

mod back_glances;
mod back_lights;
mod bevel;
mod camera;
mod glances;
mod legacy_back;
mod materials;
mod rigs;
mod tints;

#[cfg(test)]
mod tests;

use typecore_model::schema::{a::LightRigDirection, a::LightRigType, a::PresetMaterialType};

pub(crate) use back_glances::VIEWED_BACK_GLANCES;
pub(crate) use back_lights::BACK_LIGHTS;
pub(crate) use bevel::{BEVEL_SAMPLES, bevel_heights, bevel_slopes};
pub(crate) use camera::{
    CameraView, LEGACY_EYE_DISTANCE, LEGACY_EYE_OFFSET, PERSPECTIVE_REACH, camera,
};
pub(crate) use glances::BACK_GLANCES;
pub(crate) use legacy_back::{LEGACY_BACK_LIGHTS, LEGACY_BACK_TINTS};
pub(crate) use materials::{MATERIALS, PAINTED, SHEETS};
pub(crate) use rigs::RIGS;
pub(crate) use tints::BACK_TINTS;

/// One light of a preset rig, as Office's table prints it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RigLight {
    /// Red, green and blue strength; above 1 lights past the fill.
    pub colour: [f64; 3],
    /// The direction in the table's own axes; [`toward_light`] turns it
    /// into the shape's space.
    pub direction: [f64; 3],
    /// What `n . l` is multiplied by before the offset is added.
    pub scale: f64,
    /// What is added to the scaled `n . l` before it is clipped at zero.
    pub offset: f64,
    /// Whether the light makes the material's lobes.
    pub specular: bool,
    /// Whether the light lights the surface diffusely.
    pub diffuse: bool,
}

/// A preset light rig: an ambient term and up to four lights, the places
/// past the last light holding none.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Rig {
    pub rig: LightRigType,
    /// What every surface takes whatever it faces, per channel.
    pub ambient: [f64; 3],
    pub lights: [RigLight; 4],
}

/// The unit direction toward a light printed as `d` in Office's table, in
/// the shape's space (`x` right, `y` down, `z` toward the viewer):
/// `(dy, dx, -dz)` of `d` normalised. The table's `x` and `y` are
/// exchanged against the shape's (Microsoft Q&A 1551836), and its `z`
/// points the way the light travels. Of the 48 permutations and signs of
/// the axes, the exchange of `x` and `y` draws the current rigs' matte
/// sides 0.82 levels off on average and the next best 14.9; the matte
/// discs settle `z`'s sign, 0.86 off as written and 51.1 with it flipped.
#[must_use]
pub(crate) fn toward_light(d: [f64; 3]) -> [f64; 3] {
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len <= f64::EPSILON {
        return [0.0, 0.0, 1.0];
    }
    [d[1] / len, d[0] / len, -d[2] / len]
}

/// The rig a preset names, one the schema does not name read as
/// `threePt`.
#[must_use]
pub(crate) fn rig_of(rig: &LightRigType) -> &'static Rig {
    RIGS.iter().find(|r| r.rig == *rig).unwrap_or(&RIGS[0])
}

/// A lobe of a material: what each specular light of the rig adds,
/// `strength * colour * t^exponent`, `t` how squarely the light reflects
/// toward the eye.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lobe {
    /// The light added at the peak by a light of strength 1, in 8-bit
    /// channel units.
    pub strength: f64,
    pub exponent: f64,
}

/// How a material's colour leaves the lit colour as the surface turns
/// from the eye: the lit colour is mixed toward `toward` by
/// `clamp(base + rise * (1 - n . v)^power, 0, 1)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Edge {
    /// The mix where the surface faces the eye.
    pub base: f64,
    pub rise: f64,
    pub power: f64,
    /// The grey every channel is mixed toward, in 8-bit channel units.
    pub toward: f64,
}

/// How much of what lies behind a translucent material it covers: an
/// opacity of `clamp(base + slope * |n . v|, 0, 1)`, the page showing
/// through the rest. Its specular light is added over that opacity, not
/// under it, so a lobe brightens the surface as a reflection on glass
/// does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Coverage {
    pub base: f64,
    pub slope: f64,
}

impl Coverage {
    /// The opacity of a surface whose normal meets the direction toward
    /// the eye at `facing` (`n . v`, either sign).
    #[must_use]
    pub(crate) fn at(self, facing: f64) -> f64 {
        self.slope
            .mul_add(facing.abs(), self.base)
            .clamp(1.0 / 255.0, 1.0)
    }
}

/// How a material takes a rig's light, the same under every rig: `(1 -
/// F) (surface (diffuse D + ambient) + S) + F toward`, with `surface` the
/// fill mixed with `white`, `D` the rig's diffuse light, `S` its specular
/// lights through the material's lobes and `F` the [`Edge`] mix.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MaterialRow {
    pub material: PresetMaterialType,
    /// How much white the fill is mixed with before any light falls on it.
    pub white: f64,
    /// What the rig's diffuse light is multiplied by.
    pub diffuse: f64,
    /// What the fill is multiplied by whatever light falls on it.
    pub ambient: f64,
    pub lobes: [Lobe; 2],
    /// How much of the lobes' light is added once more, times the colour it falls on (1 for
    /// white).
    pub tint: f64,
    /// Whether a lobe peaks where the surface faces halfway between the
    /// light and the eye (`n . h`) rather than where the light's
    /// reflection meets the eye (`r . v`).
    pub half_vector: bool,
    pub edge: Edge,
    /// The opacity of a translucent material; `None` for an opaque one.
    pub coverage: Option<Coverage>,
}

/// The material row a material is drawn with (`legacyMatte` read as
/// `matte`); the unlit `legacyWireframe` takes `matte`'s.
#[must_use]
pub(crate) fn material_of(material: &PresetMaterialType) -> &'static MaterialRow {
    let material = lit_as(material);
    MATERIALS
        .iter()
        .find(|row| row.material == material)
        .or_else(|| {
            MATERIALS
                .iter()
                .find(|row| row.material == PresetMaterialType::Matte)
        })
        .unwrap_or(&MATERIALS[0])
}

/// The row a material is drawn with on a shape with no depth at all (no
/// extrusion and no bevel), where PowerPoint lights it otherwise than any
/// depth does; `None` where it draws it the same.
#[must_use]
pub(crate) fn sheet_of(material: &PresetMaterialType) -> Option<&'static MaterialRow> {
    let material = lit_as(material);
    SHEETS.iter().find(|row| row.material == material)
}

/// The row a material is drawn with on a solid painted with more than one colour, where
/// PowerPoint lights it otherwise than one colour; `None` where it draws it the same.
///
/// Such a solid is lit as a shape of no depth is: a picture raised by a bevel showed `softEdge`
/// with the lobes of its row in [`SHEETS`] and without the whitening toward the rim that one
/// colour has, and `clear`, `dkEdge`, `flat` and `plastic`, which have no row there, as they draw
/// one colour. `metal`, measured on every colour of that picture, has a row of its own.
#[must_use]
pub(crate) fn painted_of(material: &PresetMaterialType) -> Option<&'static MaterialRow> {
    let own = lit_as(material);
    let row = PAINTED.iter().find(|row| row.material == own);
    row.or_else(|| sheet_of(material))
}

/// A diffuse light: where it comes from and how strongly it lights a
/// surface facing it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DiffuseLight {
    /// Azimuth in degrees, in page coordinates (`0` to the right, `90`
    /// down), for the rig's `t` direction.
    pub azimuth: f64,
    /// Elevation above the page's plane, in degrees.
    pub elevation: f64,
    /// What a surface facing the light straight on multiplies its colour
    /// by.
    pub strength: f64,
}

/// A specular lobe: added light, the same for every colour, peaking
/// where the surface faces `azimuth` / `elevation`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpecularLobe {
    /// Azimuth in degrees, as [`DiffuseLight::azimuth`].
    pub azimuth: f64,
    /// Elevation above the page's plane, in degrees.
    pub elevation: f64,
    /// The light added at the peak, in 8-bit channel units.
    pub strength: f64,
    /// How narrow the lobe is: the cosine to the lobe's direction is
    /// raised to this power.
    pub exponent: f64,
}

/// How a light rig lights a material.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LightRow {
    pub rig: LightRigType,
    pub material: PresetMaterialType,
    /// What every surface multiplies its colour by whatever it faces.
    pub ambient: f64,
    pub diffuse: [DiffuseLight; 3],
    pub specular: [SpecularLobe; 2],
}

const fn d(azimuth: f64, elevation: f64, strength: f64) -> DiffuseLight {
    DiffuseLight {
        azimuth,
        elevation,
        strength,
    }
}

const fn s(azimuth: f64, elevation: f64, strength: f64, exponent: f64) -> SpecularLobe {
    SpecularLobe {
        azimuth,
        elevation,
        strength,
        exponent,
    }
}

const fn row(
    rig: LightRigType,
    material: PresetMaterialType,
    ambient: f64,
    diffuse: [DiffuseLight; 3],
    specular: [SpecularLobe; 2],
) -> LightRow {
    LightRow {
        rig,
        material,
        ambient,
        diffuse,
        specular,
    }
}

/// One channel of a tinted rig: `[ambient, d1, d2, d3, s1, s2]`, the
/// strengths of the light row's ambient term, its three diffuse lights
/// and its two specular lobes for that channel alone. The directions and
/// exponents stay the row's.
pub(crate) type Channel = [f64; 6];

/// A coloured rig's lights, channel by channel, for one material.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TintRow {
    pub rig: LightRigType,
    pub material: PresetMaterialType,
    /// Red, green and blue.
    pub channels: [Channel; 3],
}

const fn c(ambient: f64, d1: f64, d2: f64, d3: f64, s1: f64, s2: f64) -> Channel {
    [ambient, d1, d2, d3, s1, s2]
}

const fn tint(rig: LightRigType, material: PresetMaterialType, channels: [Channel; 3]) -> TintRow {
    TintRow {
        rig,
        material,
        channels,
    }
}

/// A glance lobe: a change to a back surface's colour only when the camera
/// is turned off the face's axis. Its shape is
/// `(1 - view_z)^bend * max(0, n . h)^exponent` with `h` halfway between the
/// lobe's light and the view; `strength` times the shape is added to every
/// channel and `gain` times it to what each channel is multiplied by. It is
/// zero for a face seen straight on, whatever the surface's normal.
///
/// The gain is what lets a view darken a face toward its own colour,
/// which an equal change to the three channels cannot reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GlanceLobe {
    /// Azimuth of the lobe's light, as [`DiffuseLight::azimuth`].
    pub azimuth: f64,
    /// Elevation of the lobe's light above the page's plane, in degrees.
    pub elevation: f64,
    /// The light added at the peak for a fully turned view, in 8-bit
    /// channel units.
    pub strength: f64,
    /// How narrow the lobe is.
    pub exponent: f64,
    /// How fast the lobe grows as the view leaves the face's axis.
    pub bend: f64,
    /// What the lobe adds at its peak to the multiplier of every channel.
    pub gain: f64,
}

/// How a rig and a material light a back face seen from a turned camera.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GlanceRow {
    pub rig: LightRigType,
    pub material: PresetMaterialType,
    /// Whether the light row's own lobes follow the eye under this glance
    /// (`true`), or stay at their straight-on peaks and leave the change
    /// with the view to the glance lobes (`false`).
    pub follow: bool,
    pub lobes: [GlanceLobe; 2],
}

const fn g(
    azimuth: f64,
    elevation: f64,
    strength: f64,
    exponent: f64,
    bend: f64,
    gain: f64,
) -> GlanceLobe {
    GlanceLobe {
        azimuth,
        elevation,
        strength,
        exponent,
        bend,
        gain,
    }
}

const fn glance_row(
    rig: LightRigType,
    material: PresetMaterialType,
    follow: bool,
    lobes: [GlanceLobe; 2],
) -> GlanceRow {
    GlanceRow {
        rig,
        material,
        follow,
        lobes,
    }
}

/// The material whose rows a material is drawn with: `legacyMatte` drew
/// byte for byte as `matte` under `threePt` and `legacyNormal1`.
#[must_use]
pub(crate) fn lit_as(material: &PresetMaterialType) -> PresetMaterialType {
    match material {
        PresetMaterialType::LegacyMatte => PresetMaterialType::Matte,
        other => other.clone(),
    }
}

/// The back tint for a back row's own rig and material, where its lights
/// are coloured.
pub(crate) fn back_tint_of(
    rig: &LightRigType,
    material: &PresetMaterialType,
) -> Option<&'static TintRow> {
    BACK_TINTS
        .iter()
        .chain(LEGACY_BACK_TINTS)
        .find(|row| row.rig == *rig && row.material == *material)
}

/// The back row for a rig and a material, and whether it is the pair's
/// own measurement. Every rig has a back row with every lit material
/// (`legacyMatte` read as `matte`); a material no row holds, which only
/// the unlit `legacyWireframe` is, takes the rig's `warmMatte` back row.
pub(crate) fn back_light(
    rig: &LightRigType,
    material: &PresetMaterialType,
) -> (&'static LightRow, bool) {
    let find = |r: &LightRigType, m: &PresetMaterialType| {
        BACK_LIGHTS
            .iter()
            .chain(LEGACY_BACK_LIGHTS)
            .find(|row| row.rig == *r && row.material == *m)
    };
    if let Some(row) = find(rig, material) {
        return (row, true);
    }
    let row = find(rig, &PresetMaterialType::WarmMatte).unwrap_or(&BACK_LIGHTS[0]);
    (row, false)
}

/// The back glance row for a rig and a material, where it was measured.
pub(crate) fn back_glance_of(
    rig: &LightRigType,
    material: &PresetMaterialType,
) -> Option<&'static GlanceRow> {
    BACK_GLANCES
        .iter()
        .chain(VIEWED_BACK_GLANCES)
        .find(|row| row.rig == *rig && row.material == *material)
}

/// How far a rig direction turns the rig from `t`, in degrees: `tl` was
/// measured as `t` turned by -45. A direction the schema does not name
/// reads as `t`.
pub(crate) fn direction_turn(direction: &LightRigDirection) -> f64 {
    match direction {
        LightRigDirection::T | LightRigDirection::Unknown(_) => 0.0,
        LightRigDirection::Tr => 45.0,
        LightRigDirection::R => 90.0,
        LightRigDirection::Br => 135.0,
        LightRigDirection::B => 180.0,
        LightRigDirection::Bl => 225.0,
        LightRigDirection::L => 270.0,
        LightRigDirection::Tl => 315.0,
    }
}
