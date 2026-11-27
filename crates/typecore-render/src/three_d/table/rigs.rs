//! The preset light rigs: Office's own values, which PowerPoint for Mac
//! 16.114 draws a matte surface by to within about a level.

use typecore_model::schema::a::LightRigType as L;

use super::{Rig, RigLight};

const WHITE: [f64; 3] = [1.0, 1.0, 1.0];

/// One light of [`RIGS`], as the table prints it.
const fn light(colour: [f64; 3], direction: [f64; 3], specular: bool, diffuse: bool) -> RigLight {
    RigLight {
        colour,
        direction,
        scale: 1.0,
        offset: 0.0,
        specular,
        diffuse,
    }
}

/// A light wrapping round as ODRAW's planar light does: scale and offset
/// 0.5, lighting diffusely.
const fn soft(colour: [f64; 3], direction: [f64; 3], specular: bool) -> RigLight {
    RigLight {
        colour,
        direction,
        scale: 0.5,
        offset: 0.5,
        specular,
        diffuse: true,
    }
}

/// No light: what fills a rig's four places past its last light.
const OFF: RigLight = RigLight {
    colour: [0.0; 3],
    direction: [0.0, 0.0, -1.0],
    scale: 1.0,
    offset: 0.0,
    specular: false,
    diffuse: false,
};

const fn rig(rig: L, ambient: [f64; 3], lights: [RigLight; 4]) -> Rig {
    Rig {
        rig,
        ambient,
        lights,
    }
}

/// An uncoloured light of a given strength.
const fn grey(strength: f64) -> [f64; 3] {
    [strength, strength, strength]
}

/// The current rigs as [MS-OI29500] 2.1.1274 (Part 1 Section 20.1.5.9,
/// `lightRig`, page updated 2024-04-16, read 2026-10-18) lists them:
/// each light's colour, its direction in the table's own axes, scale,
/// offset and whether it lights diffusely and specularly. A surface
/// facing `n` takes `ambient + sum colour * max(0, scale (n . l) +
/// offset)` from the diffuse lights, `l` the direction toward the light
/// as [`super::toward_light`] turns the printed one. Read against
/// PowerPoint 16.114's matte extrusion sides (probe `three-d-scenes`,
/// document `cylinder`, eight cameras) every current rig is 0.17 to 1.05
/// levels off on average and its matte discs (document `discs`) 0.17 to 1.24.
///
/// The legacy rigs are [MS-OI29500] 2.1.1324 (Part 1 Section 20.1.10.30,
/// ST_LightRigType; learn.microsoft.com page
/// d1735889-ad9d-47ff-a697-563a1668319f, updated 2026-08-18, read
/// 2026-10-19), every number as printed: a key light lighting
/// diffusely and specularly at scale 1 and offset 0, a fill lighting
/// diffusely alone, the key along the view for the `1` presets and toward
/// the corner or edge the others name, the fill along the view for the
/// `1` presets and from below for the others, and the strengths ambient /
/// key / fill 0.305 / 0.580 / 0.580 for `legacyFlat`, 0.153 / 0.671 /
/// 0.366 for `legacyNormal` and 0.061 / 0.793 / 0.214 for `legacyHarsh`.
/// The fill of `legacyFlat` and `legacyNormal` has scale and offset 0.5,
/// wrapping round as `soft`'s light does, `legacyHarsh`'s 1 and 0: their
/// matte sides are 0.29 to 0.93 levels off with it and 15.2 to 36.6 with
/// the scale of 0.5 and no offset LibreOffice's `scene3dhelper.cxx`
/// transcribes.
/// `legacyHarsh`'s directional fill draws its sides 0.91 to 1.09 off.
#[rustfmt::skip]
pub(crate) static RIGS: &[Rig] = &[
    rig(L::ThreePt, grey(0.0), [
        light(grey(1.141), [-0.6515, -0.2693, -0.7093], true, true),
        light(grey(0.5), [0.8482, 0.2469, -0.4686], true, true),
        light(WHITE, [0.5634, -0.2812, 0.7769], true, true),
        OFF,
    ]),
    rig(L::Balanced, grey(0.13), [
        light(grey(1.05), [0.5263, -0.4092, -0.7453], true, true),
        light(WHITE, [-0.9386, 0.3426, -0.0410], true, true),
        light(grey(0.5), [0.0934, 0.7630, 0.6396], true, true),
        OFF,
    ]),
    rig(L::Soft, grey(0.3), [
        soft(grey(0.8), [-0.6897, 0.2484, -0.6802], true),
        OFF,
        OFF,
        OFF,
    ]),
    rig(L::Harsh, grey(0.28), [
        light(grey(0.88), [0.6689, -0.6755, -0.3104], true, true),
        light(grey(0.88), [-0.5920, -0.7371, -0.3260], true, true),
        OFF,
        OFF,
    ]),
    rig(L::Flood, grey(0.13), [
        light(grey(1.1), [0.5685, -0.7651, -0.3022], true, true),
        light(grey(1.1), [-0.2366, -0.9595, -0.1531], true, true),
        light(grey(0.55), [-0.8982, 0.1386, -0.4171], true, true),
        OFF,
    ]),
    rig(L::Contrasting, grey(1.0), [
        light(WHITE, [0.0, -1.0, 0.0], true, false),
        light(WHITE, [0.0, 1.0, 0.0], true, false),
        OFF,
        OFF,
    ]),
    rig(L::Morning, grey(0.0), [
        light([0.669, 0.648, 0.596], [0.6574, -0.7316, -0.1806], true, true),
        light([0.459, 0.454, 0.385], [-0.2781, -0.4509, -0.8482], false, true),
        light([0.900, 0.860, 0.830], [0.6720, -0.6185, -0.4073], false, true),
        light([0.911, 0.846, 0.728], [-0.1825, 0.9680, 0.1722], true, true),
    ]),
    rig(L::Sunrise, grey(0.0), [
        light([0.667, 0.630, 0.527], [0.6574, -0.7316, -0.1806], true, true),
        light([0.459, 0.459, 0.371], [-0.2781, -0.4509, -0.8482], false, true),
        light([0.826, 0.712, 0.638], [0.6720, -0.6185, -0.4073], false, true),
        light([1.511, 1.319, 0.994], [-0.1825, 0.9680, 0.1722], false, true),
    ]),
    rig(L::Sunset, grey(0.0), [
        light([0.672, 0.169, 0.169], [0.6574, -0.7316, -0.1806], true, true),
        light([0.459, 0.448, 0.327], [0.0922, -0.3551, -0.9303], false, true),
        light([0.775, 0.612, 0.502], [0.6720, -0.6185, -0.4073], false, true),
        light([0.761, 0.690, 0.397], [-0.4240, 0.8891, 0.1722], false, true),
    ]),
    rig(L::Chilly, grey(0.11), [
        light([0.310, 0.320, 0.320], [0.6574, -0.7316, -0.1806], true, true),
        light([0.450, 0.450, 0.450], [-0.3539, -0.1505, -0.9231], false, true),
        light([1.030, 1.020, 1.150], [0.6720, -0.6185, -0.4073], false, true),
        light([0.410, 0.450, 0.480], [-0.5781, 0.7976, 0.1722], true, true),
    ]),
    rig(L::Freezing, grey(0.0), [
        light([0.530, 0.567, 0.661], [0.6574, -0.7316, -0.1806], true, true),
        light([0.370, 0.461, 0.461], [-0.2781, -0.4509, -0.8482], false, true),
        light([0.649, 0.638, 0.904], [0.6720, -0.6185, -0.4073], false, true),
        light([0.971, 1.190, 1.363], [-0.1825, 0.9680, 0.1722], true, true),
    ]),
    rig(L::Flat, grey(1.0), [
        light(grey(0.821), [-0.9546, -0.1619, -0.2502], true, false),
        light([2.072, 2.540, 2.910], [0.0009, 0.8605, 0.5095], true, false),
        light(grey(3.843), [0.6574, -0.7316, -0.1806], true, false),
        OFF,
    ]),
    rig(L::TwoPt, grey(0.25), [
        light(grey(0.84), [0.5266, -0.4089, -0.7454], true, true),
        light(grey(0.3), [-0.8983, 0.2365, -0.3704], true, true),
        OFF,
        OFF,
    ]),
    rig(L::Glow, grey(1.0), [
        light(WHITE, [0.0, -1.0, 0.0], true, true),
        light(grey(0.7), [0.0, 1.0, 0.0], true, true),
        OFF,
        OFF,
    ]),
    rig(L::BrightRoom, grey(1.5), [
        light(WHITE, [0.0, -1.0, 0.0], false, true),
        light(WHITE, [0.8227, -0.1882, -0.5364], true, false),
        light(grey(-0.5), [0.0, 0.0, -1.0], false, true),
        light(grey(0.5), [0.0, 1.0, 0.0], false, true),
    ]),
    legacy(L::LegacyFlat1, FLAT, [0.0, 0.0, -0.2], [0.0, 0.0, -0.2]),
    legacy(L::LegacyFlat2, FLAT, [-1.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
    legacy(L::LegacyFlat3, FLAT, [0.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
    legacy(L::LegacyFlat4, FLAT, [1.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
    legacy(L::LegacyNormal1, NORMAL, [0.0, 0.0, -0.2], [0.0, 0.0, -0.2]),
    legacy(L::LegacyNormal2, NORMAL, [-1.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
    legacy(L::LegacyNormal3, NORMAL, [0.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
    legacy(L::LegacyNormal4, NORMAL, [1.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
    legacy(L::LegacyHarsh1, HARSH, [0.0, 0.0, -0.2], [0.0, 0.0, -0.2]),
    legacy(L::LegacyHarsh2, HARSH, [-1.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
    legacy(L::LegacyHarsh3, HARSH, [0.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
    legacy(L::LegacyHarsh4, HARSH, [1.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
];

/// A legacy family's strengths: ambient, key, fill, and whether the fill
/// is the planar (soft) one.
struct Family {
    ambient: f64,
    key: f64,
    fill: f64,
    soft_fill: bool,
}

const FLAT: Family = Family {
    ambient: 0.305,
    key: 0.58,
    fill: 0.58,
    soft_fill: true,
};
const NORMAL: Family = Family {
    ambient: 0.153,
    key: 0.671,
    fill: 0.366,
    soft_fill: true,
};
const HARSH: Family = Family {
    ambient: 0.061,
    key: 0.793,
    fill: 0.214,
    soft_fill: false,
};

const fn legacy(rig: L, family: Family, key: [f64; 3], fill: [f64; 3]) -> Rig {
    let fill = if family.soft_fill {
        soft(grey(family.fill), fill, false)
    } else {
        light(grey(family.fill), fill, false, true)
    };
    Rig {
        rig,
        ambient: grey(family.ambient),
        lights: [light(grey(family.key), key, true, true), fill, OFF, OFF],
    }
}
