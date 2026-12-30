//! Lit colours against what PowerPoint drew.

use std::f64::consts::FRAC_1_SQRT_2;

use typecore_color::{ResolvedColor, Rgb};

use super::*;

fn lit(lighting: &Lighting, hex: u32, normal: Vec3) -> Rgb {
    #[allow(clippy::cast_possible_truncation)]
    let colour = ResolvedColor::opaque(Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8));
    lighting.shade_seen(normal, FRONT).apply(colour).rgb
}

fn close(a: Rgb, b: Rgb, tolerance: i32) -> bool {
    (i32::from(a.r) - i32::from(b.r)).abs() <= tolerance
        && (i32::from(a.g) - i32::from(b.g)).abs() <= tolerance
        && (i32::from(a.b) - i32::from(b.b)).abs() <= tolerance
}

/// The lit #4472C4 face seen from `view` as the page shows it: a
/// translucent material over white.
fn blue_seen(lighting: &Lighting, view: Vec3, back: bool) -> Rgb {
    let blue = ResolvedColor::opaque(Rgb::new(0x44, 0x72, 0xC4));
    let shade = if back {
        lighting.shade_back(FRONT, view)
    } else {
        lighting.shade_seen(FRONT, view)
    };
    over_white(shade.apply(blue))
}

fn over_white(c: ResolvedColor) -> Rgb {
    let mix = |v: u8| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            f64::from(v)
                .mul_add(c.alpha, 255.0 * (1.0 - c.alpha))
                .round() as u8
        }
    };
    Rgb::new(mix(c.rgb.r), mix(c.rgb.g), mix(c.rgb.b))
}

#[test]
fn faces_seen_from_turned_cameras_take_powerpoints_colour() {
    // The centre of a #4472C4 face with a 6 pt extrusion; a back
    // face's view is mirrored through the face's plane.
    use LightRigType::{Flat, ThreePt};
    use PresetMaterialType::{Clear, Metal, WarmMatte};
    let cases = [
        (
            Flat,
            Metal,
            [0.8365, -0.2588, 0.483],
            false,
            (255, 255, 255),
        ),
        (Flat, Metal, [0.25, 0.2588, 0.933], false, (68, 114, 195)),
        (
            ThreePt,
            Metal,
            [0.25, 0.2588, 0.933],
            false,
            (169, 211, 255),
        ),
        (
            ThreePt,
            WarmMatte,
            [0.183, FRAC_1_SQRT_2, 0.683],
            false,
            (153, 201, 255),
        ),
        (
            Flat,
            WarmMatte,
            [-FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2],
            true,
            (190, 255, 255),
        ),
        (
            Flat,
            WarmMatte,
            [-0.6124, -0.5, 0.6124],
            true,
            (106, 160, 248),
        ),
        (Flat, Clear, FRONT, true, (236, 240, 248)),
    ];
    for (rig, material, view, back, (r, g, b)) in cases {
        let lighting = Lighting::new(&rig, &LightRigDirection::T, &material);
        let got = blue_seen(&lighting, view, back);
        // The rows hold these grids within 2 to 8 per channel on
        // average and 24 at most.
        assert!(
            close(got, Rgb::new(r, g, b), 16),
            "{rig:?} {material:?} {view:?} back {back}: {got:?}"
        );
    }
}

/// A turned view darkens a `clear` face toward its fill, which an
/// equal change to every channel cannot draw: PowerPoint drew the
/// #4472C4 face (236, 240, 248) straight on and (183, 199, 231) from
/// `lat` 45 `lon` 15 under `flat`. The `clear` row is 3.9 levels off on
/// average over the 75 squares of document `fronts`, 7 in blue straight on.
#[test]
fn a_turned_view_darkens_a_clear_face_toward_its_fill() {
    let lighting = Lighting::new(
        &LightRigType::Flat,
        &LightRigDirection::T,
        &PresetMaterialType::Clear,
    );
    let straight = blue_seen(&lighting, FRONT, false);
    let turned = blue_seen(&lighting, [0.183, -FRAC_1_SQRT_2, 0.683], false);
    assert!(close(straight, Rgb::new(236, 240, 248), 8), "{straight:?}");
    assert!(close(turned, Rgb::new(183, 199, 231), 8), "{turned:?}");
}

/// Under `flat` a #4472C4 face seen straight on drew its own colour
/// in `plastic`, `metal` and `softmetal` as in the matte materials.
#[test]
fn under_flat_the_shiny_materials_keep_a_straight_face_its_colour() {
    for material in [
        PresetMaterialType::Plastic,
        PresetMaterialType::Metal,
        PresetMaterialType::Softmetal,
    ] {
        let lighting = Lighting::new(&LightRigType::Flat, &LightRigDirection::T, &material);
        let got = blue_seen(&lighting, FRONT, false);
        assert!(
            close(got, Rgb::new(68, 114, 195), 2),
            "{material:?}: {got:?}"
        );
    }
}

#[test]
fn under_flat_a_face_seen_straight_on_keeps_its_colour() {
    // #4472C4 drew (68, 114, 195) under flat / warmMatte.
    for material in [PresetMaterialType::WarmMatte, PresetMaterialType::Matte] {
        let lighting = Lighting::new(&LightRigType::Flat, &LightRigDirection::T, &material);
        let got = blue_seen(&lighting, FRONT, false);
        assert!(
            close(got, Rgb::new(68, 114, 195), 1),
            "{material:?}: {got:?}"
        );
    }
}

#[test]
fn a_glance_adds_nothing_to_a_surface_seen_straight_on() {
    let normals = [FRONT, [0.5, -0.4, 0.768], [-0.6, 0.0, 0.8]];
    for row in table::BACK_GLANCES {
        let lighting = Lighting::new(&row.rig, &LightRigDirection::T, &row.material);
        for normal in normals {
            assert_eq!(
                Lighting::glanced(
                    &lighting.frame,
                    lighting.back,
                    lighting.back_tint,
                    Some(row),
                    normal,
                    FRONT
                ),
                Lighting::shade_by(
                    &lighting.frame,
                    lighting.back,
                    lighting.back_tint,
                    normal,
                    FRONT
                ),
                "{:?} {:?}",
                row.rig,
                row.material
            );
        }
    }
}

#[test]
fn a_coloured_rig_tints_the_back_it_lights() {
    // The centre of a #808080 disc seen straight from behind drew
    // (32, 28, 19) under sunrise and (21, 26, 30) under freezing,
    // warmMatte: warm and cold, where one gain would draw grey.
    let grey = ResolvedColor::opaque(Rgb::new(0x80, 0x80, 0x80));
    for (rig, want) in [
        (LightRigType::Sunrise, Rgb::new(32, 28, 19)),
        (LightRigType::Freezing, Rgb::new(21, 26, 30)),
    ] {
        let lighting = Lighting::new(&rig, &LightRigDirection::T, &PresetMaterialType::WarmMatte);
        let got = lighting
            .shade_back([0.0, 0.0, 1.0], [0.0, 0.0, 1.0])
            .apply(grey)
            .rgb;
        assert!(close(got, want, 3), "{rig:?}: {got:?}");
    }
}

#[test]
fn a_face_seen_straight_on_takes_the_colour_powerpoint_gives_it() {
    // threePt `t`, warmMatte: #808080 was drawn #8A8A8A and #4472C4
    // #4B7BD0 at the centre of a bevelled disc.
    let lighting = Lighting::new(
        &LightRigType::ThreePt,
        &LightRigDirection::T,
        &PresetMaterialType::WarmMatte,
    );
    let got = lit(&lighting, 0x0080_8080, [0.0, 0.0, 1.0]);
    assert!(close(got, Rgb::new(0x8A, 0x8A, 0x8A), 3), "{got:?}");
    let got = lit(&lighting, 0x0044_72C4, [0.0, 0.0, 1.0]);
    assert!(close(got, Rgb::new(0x4B, 0x7B, 0xD0), 4), "{got:?}");
    // harsh `t`: the same grey face drew #6A6A6A.
    let harsh = Lighting::new(
        &LightRigType::Harsh,
        &LightRigDirection::T,
        &PresetMaterialType::WarmMatte,
    );
    let got = lit(&harsh, 0x0080_8080, [0.0, 0.0, 1.0]);
    assert!(close(got, Rgb::new(0x6A, 0x6A, 0x6A), 4), "{got:?}");
}

#[test]
fn the_sides_of_an_oblique_extrusion_take_their_measured_colours() {
    // obliqueTopLeft under harsh `t`: a #2F5597 extrusion drew its
    // left side #4680E5 and its top side #244478.
    let harsh = Lighting::new(
        &LightRigType::Harsh,
        &LightRigDirection::T,
        &PresetMaterialType::WarmMatte,
    );
    let left = lit(&harsh, 0x002F_5597, [-1.0, 0.0, 0.0]);
    assert!(close(left, Rgb::new(0x46, 0x80, 0xE5), 12), "{left:?}");
    let top = lit(&harsh, 0x002F_5597, [0.0, -1.0, 0.0]);
    assert!(close(top, Rgb::new(0x24, 0x44, 0x78), 12), "{top:?}");
}

#[test]
fn a_top_light_brightens_the_top_of_a_bevel_and_darkens_the_bottom() {
    // A #808080 disc carrying a 43.2 pt circle bevel under threePt /
    // warmMatte (probe three-d-scenes, document `discs`): 198 where the
    // surface leans 24 degrees up, 128 where it leans 24 degrees down, 68
    // at 50 degrees down and 151 at 70 degrees, where the third light's
    // reflection reaches the eye.
    let lighting = Lighting::new(
        &LightRigType::ThreePt,
        &LightRigDirection::T,
        &PresetMaterialType::WarmMatte,
    );
    // Within 2 degrees of 70 the reflection's lobe moves the colour by
    // 6 levels.
    for (degrees, seen, tolerance) in [
        (-24.0_f64, 198, 3),
        (24.0, 128, 3),
        (50.0, 68, 3),
        (70.0, 151, 6),
    ] {
        let lean = degrees.to_radians();
        let got = lit(
            &lighting,
            0x0080_8080,
            [0.0, libm::sin(lean), libm::cos(lean)],
        )
        .r;
        assert!(
            got.abs_diff(seen) <= tolerance,
            "{degrees}: {got} where PowerPoint drew {seen}"
        );
    }
}

#[test]
fn a_face_under_the_rigs_measured_across_the_grid_takes_powerpoints_colour() {
    // The centre of a #808080 disc: glow / powder drew #C3C3C3, and
    // sunrise / plastic drew (108, 100, 87), a tint whose brightness
    // is what a row can carry.
    let glow = Lighting::new(
        &LightRigType::Glow,
        &LightRigDirection::T,
        &PresetMaterialType::Powder,
    );
    let got = lit(&glow, 0x0080_8080, [0.0, 0.0, 1.0]);
    assert!(close(got, Rgb::new(0xC3, 0xC3, 0xC3), 6), "{got:?}");
    let sunrise = Lighting::new(
        &LightRigType::Sunrise,
        &LightRigDirection::T,
        &PresetMaterialType::Plastic,
    );
    let got = lit(&sunrise, 0x0080_8080, [0.0, 0.0, 1.0]);
    assert!(close(got, Rgb::new(108, 100, 87), 8), "{got:?}");
    assert!(got.r > got.g && got.g > got.b, "{got:?}");
}

#[test]
fn a_powder_face_with_a_depth_is_lit_as_a_paler_one_without() {
    // Squares seen straight on (probe three-d-scenes, document
    // `lit-faces`), each with no depth and with any depth or bevel.
    for (rig, hex, sheet, solid) in [
        (LightRigType::ThreePt, 0x0080_8080, [179; 3], [245; 3]),
        (
            LightRigType::ThreePt,
            0x0044_72C4,
            [117, 164, 250],
            [213, 237, 254],
        ),
        (
            LightRigType::ThreePt,
            0x0096_4305,
            [202, 116, 51],
            [254, 213, 181],
        ),
        (
            LightRigType::Contrasting,
            0x0044_72C4,
            [71, 117, 199],
            [164, 186, 228],
        ),
        (
            LightRigType::Contrasting,
            0x0096_4305,
            [153, 70, 8],
            [204, 162, 132],
        ),
        (
            LightRigType::Sunset,
            0x0044_72C4,
            [60, 78, 105],
            [141, 127, 121],
        ),
        (
            LightRigType::Sunset,
            0x0096_4305,
            [131, 46, 2],
            [175, 111, 69],
        ),
        (
            LightRigType::Harsh,
            0x0096_4305,
            [140, 71, 19],
            [184, 148, 123],
        ),
        (
            LightRigType::Soft,
            0x0044_72C4,
            [90, 134, 214],
            [179, 203, 243],
        ),
        (
            LightRigType::Flat,
            0x0096_4305,
            [176, 93, 31],
            [227, 185, 155],
        ),
    ] {
        let deep = Lighting::new(&rig, &LightRigDirection::T, &PresetMaterialType::Powder);
        for (lighting, [r, g, b]) in [(deep, solid), (deep.without_depth(), sheet)] {
            let got = lit(&lighting, hex, FRONT);
            let want = Rgb::new(r, g, b);
            assert!(
                close(got, want, 5),
                "{rig:?} {hex:06X}: {got:?} for {want:?}"
            );
        }
    }
}

#[test]
fn a_coloured_rig_tints_a_grey_face_as_powerpoint_does() {
    // The centre of a #808080 disc: sunset / warmMatte drew
    // (110, 88, 67) and chilly / warmMatte (129, 128, 134).
    let face = |rig| {
        lit(
            &Lighting::new(&rig, &LightRigDirection::T, &PresetMaterialType::WarmMatte),
            0x0080_8080,
            [0.0, 0.0, 1.0],
        )
    };
    let sunset = face(LightRigType::Sunset);
    assert!(close(sunset, Rgb::new(110, 88, 67), 8), "{sunset:?}");
    assert!(
        sunset.r > sunset.g + 10 && sunset.g > sunset.b + 10,
        "{sunset:?}"
    );
    let chilly = face(LightRigType::Chilly);
    assert!(close(chilly, Rgb::new(129, 128, 134), 3), "{chilly:?}");
    assert!(chilly.b > chilly.r, "{chilly:?}");
    let neutral = face(LightRigType::ThreePt);
    assert_eq!((neutral.r, neutral.g), (neutral.g, neutral.b));
}

#[test]
fn a_flat_face_seen_from_a_turned_camera_takes_powerpoints_glance() {
    // flat / warmMatte, a #4472C4 face with a 6 pt extrusion:
    // `isometricOffAxis1Left` drew (198, 244, 255), `isometricOffAxis4Bottom`
    // (222, 255, 255), and `lat` 315 `lon` 300 (70, 116, 197); the
    // `warmMatte` row draws the second 8 levels low in red.
    let flat = Lighting::new(
        &LightRigType::Flat,
        &LightRigDirection::T,
        &PresetMaterialType::WarmMatte,
    );
    let seen = |view: Vec3| {
        flat.shade_seen(FRONT, view)
            .apply(ResolvedColor::opaque(Rgb::new(0x44, 0x72, 0xC4)))
            .rgb
    };
    let got = seen([0.8567, -0.3074, 0.4142]);
    assert!(close(got, Rgb::new(198, 244, 255), 6), "{got:?}");
    let got = seen([0.4068, -0.859, 0.311]);
    assert!(close(got, Rgb::new(222, 255, 255), 10), "{got:?}");
    let got = seen([-0.6124, FRAC_1_SQRT_2, 0.3536]);
    assert!(close(got, Rgb::new(70, 116, 197), 6), "{got:?}");
}

#[test]
fn a_rig_turned_to_the_left_lights_the_left_edge() {
    let top = Lighting::new(
        &LightRigType::ThreePt,
        &LightRigDirection::T,
        &PresetMaterialType::WarmMatte,
    );
    let left = Lighting::new(
        &LightRigType::ThreePt,
        &LightRigDirection::L,
        &PresetMaterialType::WarmMatte,
    );
    let n = [-0.6, 0.0, 0.8];
    assert!(lit(&left, 0x0080_8080, n).r > lit(&top, 0x0080_8080, n).r);
}

#[test]
fn a_rig_turned_in_space_lights_the_face_as_powerpoint_did() {
    // harsh / warmMatte on #808080: the face drew 106 unturned and 180
    // with the rig turned by `lon` 30; `rev` 90 drew as the direction `r`
    // and the direction no longer counted.
    let harsh = |direction| {
        Lighting::new(
            &LightRigType::Harsh,
            &direction,
            &PresetMaterialType::WarmMatte,
        )
    };
    let turned = |lat, lon, rev| Rotation { lat, lon, rev };
    let face = |lighting: &Lighting| lit(lighting, 0x0080_8080, FRONT).r;
    assert!(face(&harsh(LightRigDirection::T)).abs_diff(106) <= 3);
    let lon = harsh(LightRigDirection::T).turned(Some(&turned(0.0, 30.0, 0.0)));
    assert!(face(&lon).abs_diff(180) <= 4, "{}", face(&lon));
    let n = [-0.6, 0.3, 0.74];
    let rev = harsh(LightRigDirection::B).turned(Some(&turned(0.0, 0.0, 90.0)));
    assert!(close(
        lit(&rev, 0x0080_8080, n),
        lit(&harsh(LightRigDirection::R), 0x0080_8080, n),
        1
    ));
}

#[test]
fn a_back_face_under_a_turned_rig_takes_powerpoints_colour() {
    // The centre of a #4472C4 square with a 6 pt extrusion seen from
    // behind (probe three-d-scenes, document `turned`): under `threePt`
    // turned by `lat` 30 it drew (26, 44, 76) from `lon` 180 and
    // (33, 51, 83) from `lat` 20 `lon` 155; under `soft` turned by
    // (20, 40, 60) (48, 80, 137) from `lon` 180. The turn applied to the
    // back lights as it stands drew (121, 165, 243) and (22, 36, 62).
    let turned = |rig, rot: [f64; 3]| {
        Lighting::new(&rig, &LightRigDirection::T, &PresetMaterialType::WarmMatte).turned(Some(
            &Rotation {
                lat: rot[0],
                lon: rot[1],
                rev: rot[2],
            },
        ))
    };
    let three = turned(LightRigType::ThreePt, [30.0, 0.0, 0.0]);
    let seen = blue_seen(&three, FRONT, true);
    assert!(close(seen, Rgb::new(26, 44, 76), 6), "{seen:?}");
    let seen = blue_seen(&three, [0.3971, -0.342, 0.8517], true);
    assert!(close(seen, Rgb::new(33, 51, 83), 6), "{seen:?}");
    let soft = turned(LightRigType::Soft, [20.0, 40.0, 60.0]);
    let seen = blue_seen(&soft, FRONT, true);
    assert!(close(seen, Rgb::new(48, 80, 137), 6), "{seen:?}");
}

#[test]
fn a_legacy_harsh_metal_back_face_takes_powerpoints_colour() {
    // legacyHarsh1 / metal, the centre of a #4472C4 square with a 6 pt
    // extrusion seen from behind (probe three-d-scenes, document `harsh1`):
    // (4, 6, 12) from `lon` 180 and 155, (26, 28, 32) from `lat` 45
    // `lon` 130. The back row fitted to the bevelled disc alone drew
    // black from every view; these draw (2, 4, 7) on the axis.
    let lighting = Lighting::new(
        &LightRigType::LegacyHarsh1,
        &LightRigDirection::T,
        &PresetMaterialType::Metal,
    );
    let seen = blue_seen(&lighting, FRONT, true);
    assert!(close(seen, Rgb::new(4, 6, 12), 6), "{seen:?}");
    let seen = blue_seen(&lighting, [0.4226, 0.0, 0.9063], true);
    assert!(close(seen, Rgb::new(4, 6, 12), 6), "{seen:?}");
    let seen = blue_seen(&lighting, [0.5417, -FRAC_1_SQRT_2, 0.4545], true);
    assert!(close(seen, Rgb::new(26, 28, 32), 4), "{seen:?}");
}

#[test]
fn a_flat_or_three_point_rig_turned_in_space_lights_the_face_as_powerpoint_did() {
    // #808080 discs under a turned rig (probe three-d-scenes, document
    // `rigrot3`): flat / warmMatte turned by (30, 30, 0) drew 170 at the
    // centre and 153 and 184 where the surface leans 30 degrees left and
    // down, where light rows fitted unturned drew 201, 186 and 233;
    // threePt / plastic turned by (20, 40, 60) drew 90 at the centre where
    // they drew 107.
    let turned = |rig, material, rot: [f64; 3]| {
        Lighting::new(&rig, &LightRigDirection::T, &material).turned(Some(&Rotation {
            lat: rot[0],
            lon: rot[1],
            rev: rot[2],
        }))
    };
    let flat = turned(
        LightRigType::Flat,
        PresetMaterialType::WarmMatte,
        [30.0, 30.0, 0.0],
    );
    for (normal, seen) in [
        (FRONT, 170),
        ([-0.5, 0.0, 0.866], 153),
        ([0.0, 0.5, 0.866], 184),
    ] {
        let got = lit(&flat, 0x0080_8080, normal).r;
        assert!(
            got.abs_diff(seen) <= 8,
            "{normal:?}: {got} where PowerPoint drew {seen}"
        );
    }
    let three = turned(
        LightRigType::ThreePt,
        PresetMaterialType::Plastic,
        [20.0, 40.0, 60.0],
    );
    let got = lit(&three, 0x0080_8080, FRONT).r;
    assert!(got.abs_diff(90) <= 4, "{got}");
}

#[test]
fn a_sunset_face_seen_from_a_turned_camera_takes_powerpoints_glance() {
    // sunset / translucentPowder, the centre of a #4472C4 face with a 6 pt
    // extrusion (probe three-d-scenes, document `fronts`) over white: (159,
    // 156, 172) from `lat` 20 `lon` 25 and (210, 214, 220) from `lat` -45
    // `lon` 50, at an opacity of 0.60 and 0.32. With the opacity the row
    // gives these within 1.
    let lighting = Lighting::new(
        &LightRigType::Sunset,
        &LightRigDirection::T,
        &PresetMaterialType::TranslucentPowder,
    );
    let seen = blue_seen(&lighting, [0.3971, -0.342, 0.8517], false);
    assert!(close(seen, Rgb::new(159, 156, 172), 2), "{seen:?}");
    let seen = blue_seen(&lighting, [0.5417, FRAC_1_SQRT_2, 0.4545], false);
    assert!(close(seen, Rgb::new(210, 214, 220), 2), "{seen:?}");
}

fn side_seen(lighting: &Lighting, hex: u32, normal: Vec3, view: Vec3) -> Rgb {
    #[allow(clippy::cast_possible_truncation)]
    let colour = ResolvedColor::opaque(Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8));
    lighting.shade_side(normal, view).apply(colour).rgb
}

const LEFT: Vec3 = [-1.0, 0.0, 0.0];
const RIGHT: Vec3 = [1.0, 0.0, 0.0];
const TOP: Vec3 = [0.0, -1.0, 0.0];
const BOTTOM: Vec3 = [0.0, 1.0, 0.0];

#[test]
fn a_legacy_rigs_planar_fill_wraps_round_the_sides() {
    // #808080 discs extruded 1 in, matte (probe three-d-scenes, document
    // `cylinder`): under legacyNormal3 the left side drew 104 and the top
    // 42 through `obliqueTopLeft`, under legacyFlat2 the bottom 76 and the
    // right side 112 through `obliqueBottomRight`. A directional fill
    // draws them 103, 19, 38 and 111.
    let at = |rig, normal, view| {
        side_seen(
            &Lighting::new(&rig, &LightRigDirection::T, &PresetMaterialType::Matte),
            0x0080_8080,
            normal,
            view,
        )
        .r
    };
    let top_left = [-0.2063, -0.2063, 0.9565];
    let bottom_right = [0.2063, 0.2063, 0.9565];
    for (rig, normal, view, seen) in [
        (LightRigType::LegacyNormal3, LEFT, top_left, 104),
        (LightRigType::LegacyNormal3, TOP, top_left, 42),
        (LightRigType::LegacyFlat2, BOTTOM, bottom_right, 76),
        (LightRigType::LegacyFlat2, RIGHT, bottom_right, 112),
    ] {
        let got = at(rig.clone(), normal, view);
        assert!(
            got.abs_diff(seen) <= 2,
            "{rig:?} {normal:?}: {got} where PowerPoint drew {seen}"
        );
    }
}

#[test]
fn a_metal_side_whitens_toward_a_grazing_view() {
    // legacyHarsh1 / metal, #808080 discs extruded 1 in (document `cylinder`):
    // the top drew 10 from `lat` 40, where it faces the eye at 0.64, and
    // the left side 106 through `obliqueTopLeft`, where it faces it at
    // 0.21; the rig's light alone gives 7 on both.
    let lighting = Lighting::new(
        &LightRigType::LegacyHarsh1,
        &LightRigDirection::T,
        &PresetMaterialType::Metal,
    );
    let top = side_seen(&lighting, 0x0080_8080, TOP, [0.0, -0.6428, 0.766]).r;
    assert!(top.abs_diff(10) <= 3, "{top}");
    let left = side_seen(&lighting, 0x0080_8080, LEFT, [-0.2063, -0.2063, 0.9565]).r;
    assert!(left.abs_diff(106) <= 4, "{left}");
}

#[test]
fn a_legacy_materials_lobe_peaks_halfway_between_the_light_and_the_eye() {
    // flat / legacyPlastic, #808080 discs extruded 1 in (document `cylinder`):
    // the right side drew (151, 157, 161) through `obliqueBottomRight` and
    // the bottom 128; a lobe on the light's reflection draws the right
    // side 127.
    let lighting = Lighting::new(
        &LightRigType::Flat,
        &LightRigDirection::T,
        &PresetMaterialType::LegacyPlastic,
    );
    let view = [0.2063, 0.2063, 0.9565];
    let right = side_seen(&lighting, 0x0080_8080, RIGHT, view);
    assert!(close(right, Rgb::new(151, 157, 161), 3), "{right:?}");
    let bottom = side_seen(&lighting, 0x0080_8080, BOTTOM, view);
    assert!(close(bottom, Rgb::new(128, 128, 128), 3), "{bottom:?}");
}

#[test]
fn a_turned_rig_seen_from_a_turned_camera_lights_the_face_as_powerpoint_did() {
    // threePt / warmMatte turned by (20, 40, 60), the centre of a #4472C4
    // square with a 6 pt extrusion (document `turned`): (83, 109, 155) from
    // `lat` -45 `lon` -50 and (47, 73, 119) from `lat` -20 `lon` -50, where
    // the light rows drew (140, 171, 226) and (103, 134, 189). A #808080
    // disc under the same turn (document `rigrot3`) drew 86 at its centre and
    // 101 where it leans 30 degrees left.
    let lighting = Lighting::new(
        &LightRigType::ThreePt,
        &LightRigDirection::T,
        &PresetMaterialType::WarmMatte,
    )
    .turned(Some(&Rotation {
        lat: 20.0,
        lon: 40.0,
        rev: 60.0,
    }));
    let seen = blue_seen(&lighting, [-0.5417, FRAC_1_SQRT_2, 0.4545], false);
    assert!(close(seen, Rgb::new(83, 109, 155), 3), "{seen:?}");
    let seen = blue_seen(&lighting, [-0.7198, 0.342, 0.604], false);
    assert!(close(seen, Rgb::new(47, 73, 119), 3), "{seen:?}");
    let centre = lit(&lighting, 0x0080_8080, FRONT).r;
    assert!(centre.abs_diff(86) <= 2, "{centre}");
    let left = lit(&lighting, 0x0080_8080, [-0.5, 0.0, 0.866]).r;
    assert!(left.abs_diff(101) <= 2, "{left}");
}
