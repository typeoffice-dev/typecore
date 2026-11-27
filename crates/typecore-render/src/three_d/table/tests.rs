//! The tables' own invariants.

use typecore_model::schema::{a::LightRigType, a::PresetCameraType, a::PresetMaterialType};

use super::*;

const RIG_TYPES: [LightRigType; 27] = {
    use LightRigType as L;
    [
        L::LegacyFlat1,
        L::LegacyFlat2,
        L::LegacyFlat3,
        L::LegacyFlat4,
        L::LegacyNormal1,
        L::LegacyNormal2,
        L::LegacyNormal3,
        L::LegacyNormal4,
        L::LegacyHarsh1,
        L::LegacyHarsh2,
        L::LegacyHarsh3,
        L::LegacyHarsh4,
        L::ThreePt,
        L::Balanced,
        L::Soft,
        L::Harsh,
        L::Flood,
        L::Contrasting,
        L::Morning,
        L::Sunrise,
        L::Sunset,
        L::Chilly,
        L::Freezing,
        L::Flat,
        L::TwoPt,
        L::Glow,
        L::BrightRoom,
    ]
};

const LIT_MATERIALS: [PresetMaterialType; 14] = {
    use PresetMaterialType as M;
    [
        M::LegacyMatte,
        M::LegacyPlastic,
        M::LegacyMetal,
        M::Matte,
        M::Plastic,
        M::Metal,
        M::WarmMatte,
        M::TranslucentPowder,
        M::Powder,
        M::DkEdge,
        M::SoftEdge,
        M::Clear,
        M::Flat,
        M::Softmetal,
    ]
};

#[test]
fn every_rig_has_its_own_lights() {
    assert_eq!(RIGS.len(), RIG_TYPES.len());
    for rig in &RIG_TYPES {
        let found = rig_of(rig);
        assert_eq!(found.rig, *rig);
        assert!(
            found.lights.iter().any(|l| l.diffuse || l.specular),
            "{rig:?}"
        );
    }
    assert_eq!(
        rig_of(&LightRigType::Unknown("x".into())).rig,
        LightRigType::ThreePt
    );
}

#[test]
fn every_lit_material_has_its_own_row() {
    for material in &LIT_MATERIALS {
        assert_eq!(
            material_of(material).material,
            lit_as(material),
            "{material:?}"
        );
    }
    assert_eq!(
        material_of(&PresetMaterialType::LegacyWireframe).material,
        PresetMaterialType::Matte
    );
}

#[test]
fn a_table_direction_turns_into_the_shapes_space_with_x_and_y_exchanged() {
    // threePt's key light, printed (-0.6515, -0.2693, -0.7093), lights a
    // surface facing up and toward the viewer: x and y exchange, z
    // flips.
    let l = toward_light([-0.6515, -0.2693, -0.7093]);
    let len = (0.6515_f64 * 0.6515 + 0.2693 * 0.2693 + 0.7093 * 0.7093).sqrt();
    for (got, want) in l.iter().zip([-0.2693 / len, -0.6515 / len, 0.7093 / len]) {
        assert!((got - want).abs() < 1e-12, "{l:?}");
    }
}

#[test]
fn every_rig_and_every_lit_material_has_its_own_back_row() {
    for rig in &RIG_TYPES {
        for material in &LIT_MATERIALS {
            let (back, own) = back_light(rig, &lit_as(material));
            assert!(own, "back {rig:?} {material:?}");
            assert_eq!(back.rig, *rig);
        }
    }
}

#[test]
fn a_turned_camera_row_is_close_to_a_rotation() {
    // Rows measured off a picture: unit length and square to each
    // other to within what the reading allows.
    for preset in [
        PresetCameraType::IsometricTopUp,
        PresetCameraType::IsometricLeftUp,
        PresetCameraType::IsometricOffAxis2Right,
        PresetCameraType::IsometricOffAxis3Bottom,
    ] {
        let CameraView::Turned([a, b]) = camera(&preset) else {
            panic!("{preset:?} is not a measured turn");
        };
        let len = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        assert!((len(a) - 1.0).abs() < 0.01, "{preset:?}");
        assert!((len(b) - 1.0).abs() < 0.01, "{preset:?}");
        assert!(dot.abs() < 0.02, "{preset:?}");
    }
}

#[test]
fn an_oblique_camera_shears_depth_toward_the_side_it_names() {
    // A 36 pt extrusion seen through obliqueTopLeft reached 7.75 pt
    // up and left of the face in PowerPoint.
    let CameraView::Oblique(dx, dy) = camera(&PresetCameraType::ObliqueTopLeft) else {
        panic!("not oblique");
    };
    assert!((dx * 36.0 + 7.75).abs() < 0.25 && (dy * 36.0 + 7.75).abs() < 0.25);
    let CameraView::Oblique(dx, dy) = camera(&PresetCameraType::ObliqueBottom) else {
        panic!("not oblique");
    };
    assert!(dx.abs() < f64::EPSILON && (dy * 36.0 - 11.0).abs() < 0.25);
}

#[test]
fn a_legacy_oblique_camera_shears_depth_by_half_of_it() {
    // A 1 in extrusion seen through legacyObliqueTop reached 150 px above
    // the face at 300 ppi, and through legacyObliqueTopLeft 107 px up and
    // left.
    let CameraView::Oblique(dx, dy) = camera(&PresetCameraType::LegacyObliqueTop) else {
        panic!("not oblique");
    };
    assert!(dx.abs() < f64::EPSILON && (dy * 300.0 + 150.0).abs() < 1.0);
    let CameraView::Oblique(dx, dy) = camera(&PresetCameraType::LegacyObliqueTopLeft) else {
        panic!("not oblique");
    };
    assert!((dx * 300.0 + 107.0).abs() < 1.5 && (dy * 300.0 + 107.0).abs() < 1.5);
}

#[test]
fn the_legacy_rigs_are_ms_oi29500_2_1_1324s() {
    // [MS-OI29500] 2.1.1324: key and fill directions per preset number,
    // and per family the key, fill and ambient strengths with the fill's
    // scale and offset; every key lights at scale 1, offset 0, both ways.
    use LightRigType as L;
    let directions = [
        ([0.0, 0.0, -0.2], [0.0, 0.0, -0.2]),
        ([-1.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
        ([0.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
        ([1.0, -1.0, -0.2], [0.0, 1.0, -0.2]),
    ];
    let families = [
        (
            [
                L::LegacyFlat1,
                L::LegacyFlat2,
                L::LegacyFlat3,
                L::LegacyFlat4,
            ],
            (0.305, 0.580, 0.580, 0.5, 0.5),
        ),
        (
            [
                L::LegacyNormal1,
                L::LegacyNormal2,
                L::LegacyNormal3,
                L::LegacyNormal4,
            ],
            (0.153, 0.671, 0.366, 0.5, 0.5),
        ),
        (
            [
                L::LegacyHarsh1,
                L::LegacyHarsh2,
                L::LegacyHarsh3,
                L::LegacyHarsh4,
            ],
            (0.061, 0.793, 0.214, 1.0, 0.0),
        ),
    ];
    for (rigs, (ambient, key, fill, scale, offset)) in families {
        for (rig, (key_dir, fill_dir)) in rigs.iter().zip(directions) {
            let r = rig_of(rig);
            assert_eq!(r.ambient, [ambient; 3], "{rig:?}");
            let [k, f, off1, off2] = &r.lights;
            assert_eq!(
                (
                    k.colour,
                    k.direction,
                    k.scale,
                    k.offset,
                    k.specular,
                    k.diffuse
                ),
                ([key; 3], key_dir, 1.0, 0.0, true, true),
                "{rig:?} key"
            );
            assert_eq!(
                (
                    f.colour,
                    f.direction,
                    f.scale,
                    f.offset,
                    f.specular,
                    f.diffuse
                ),
                ([fill; 3], fill_dir, scale, offset, false, true),
                "{rig:?} fill"
            );
            assert!(!off1.diffuse && !off1.specular && !off2.diffuse && !off2.specular);
        }
    }
}
