//! Perspective, isometric, legacy and back views.

use super::*;
use crate::three_d::camera::{Placing, Projection};

/// `PowerPoint`'s corners, in points from the shape's centre, as pixels
/// in the shape's own space for a shape `w` by `h` pixels.
fn from_centre(points: &[(f64, f64)], w: f64, h: f64) -> Vec<(f64, f64)> {
    points
        .iter()
        .map(|&(x, y)| (w / 2.0 + x * PT, h / 2.0 + y * PT))
        .collect()
}

fn each_near(got: &[(f64, f64)], want: &[(f64, f64)], tolerance: f64) -> bool {
    want.iter().all(|w| {
        got.iter()
            .any(|g| (g.0 - w.0).abs() <= tolerance && (g.1 - w.1).abs() <= tolerance)
    })
}

fn extruded(points: f64) -> ShapeSpec {
    ShapeSpec {
        extrusion: points * PT,
        ..ShapeSpec::default()
    }
}

fn flat(camera: a::PresetCameraType) -> SceneSpec {
    scene_of(camera, a::LightRigType::Flat, a::LightRigDirection::T)
}

/// The planes of a grey 3 by 2 inch rectangle extruded by `depth` points.
fn box_planes(scene: &SceneSpec, depth: f64) -> Vec<Seen> {
    let (path, size) = (rect(288.0, 192.0), (288.0, 192.0));
    planes_over(scene, &extruded(depth), rgb(0x80_8080), &path, size)
}

/// The face of the same.
fn face_seen(scene: &SceneSpec, depth: f64) -> Seen {
    let mut planes = box_planes(scene, depth).into_iter();
    planes.find(|plane| plane.face).expect("a face")
}

#[test]
fn a_perspective_camera_draws_the_near_side_of_the_face_larger() {
    // perspectiveLeft on a 3 by 2 inch shape: PowerPoint drew the right
    // edge, turned toward the viewer, 149.6 pt tall at x 104.2 and the
    // left edge 139.6 pt tall at x -98.2 (points from the centre).
    let (w, h) = (288.0, 192.0);
    let sc = flat(a::PresetCameraType::PerspectiveLeft);
    let face = face_seen(&sc, 36.0).corners;
    let want = from_centre(
        &[(104.2, 74.8), (104.2, -74.8), (-98.2, 69.8), (-98.2, -69.8)],
        w,
        h,
    );
    // 1.5 px: the corners were read at 144 dpi, half a pixel either way.
    assert!(each_near(&face, &want, 1.5), "{face:?}");
}

#[test]
fn a_wider_field_of_view_stands_the_camera_nearer() {
    // The same camera with fov="5400000" (90 degrees): the right edge
    // reached 78.8 pt below the centre at x 109.8, the left edge 66.8 pt
    // above it at x -93.8.
    let (w, h) = (288.0, 192.0);
    let mut sc = flat(a::PresetCameraType::PerspectiveLeft);
    sc.fov = Some(90.0);
    let face = face_seen(&sc, 36.0).corners;
    let want = from_centre(&[(109.8, 78.8), (-93.8, -66.8)], w, h);
    assert!(each_near(&face, &want, 1.0), "{face:?}");
}

#[test]
fn an_orthographic_camera_ignores_a_field_of_view() {
    // orthographicFront with lon 30 and fov 45 drew no foreshortening.
    let mut sc = flat(a::PresetCameraType::OrthographicFront);
    sc.fov = Some(45.0);
    sc.rotation = Some(Rotation {
        lat: 0.0,
        lon: 30.0,
        rev: 0.0,
    });
    let out = draw(&sc, None, &grey(), 288.0, 192.0);
    assert!(out.face_path.is_none());
    assert!(out.face_transform.is_some());
}

#[test]
fn the_isometric_cameras_once_drawn_from_the_front_turn_the_face_as_measured() {
    // isometricBottomUp on a 3 by 2 inch right triangle: PowerPoint drew
    // the face's corners at these points from the centre.
    let (w, h) = (288.0, 192.0);
    let p = Projection::of(
        &flat(a::PresetCameraType::IsometricBottomUp),
        Placing::default(),
        w,
        h,
    );
    assert!(p.shows_front());
    let corners: Vec<(f64, f64)> = [(0.0, 0.0), (0.0, h), (w, h)]
        .iter()
        .map(|&(x, y)| {
            let (px, py) = p.project([x - w / 2.0, y - h / 2.0, 0.0]);
            (px + w / 2.0, py + h / 2.0)
        })
        .collect();
    let want = from_centre(&[(-125.8, 14.8), (126.2, -14.2), (-24.8, 72.8)], w, h);
    assert!(each_near(&corners, &want, 2.0), "{corners:?}");
    for preset in [
        a::PresetCameraType::IsometricLeftDown,
        a::PresetCameraType::IsometricOffAxis1Left,
        a::PresetCameraType::IsometricOffAxis4Bottom,
    ] {
        let p = Projection::of(&flat(preset.clone()), Placing::default(), w, h);
        assert!(p.face_matrix(w, h).is_some(), "{preset:?}");
    }
}

#[test]
fn a_legacy_perspective_camera_keeps_the_face_and_draws_the_depth_toward_its_eye() {
    // legacyPerspectiveTop on a 3 by 2 in rectangle 1 in deep: PowerPoint
    // drew the face as it is and the back 36.9 px above it at 300 ppi
    // (11.8 px here) and 41 px in from each side (13.1 px), narrowed
    // toward an eye 10 in in front and 34.7 mm above the top edge.
    let sc = flat(a::PresetCameraType::LegacyPerspectiveTop);
    let out = draw(&sc, Some(&extruded(72.0)), &grey(), 288.0, 192.0);
    assert!(out.face_transform.is_none());
    let planes = box_planes(&sc, 72.0);
    let corners: Vec<(f64, f64)> = planes.into_iter().flat_map(|p| p.corners).collect();
    let top = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    assert!((top + 11.8).abs() < 0.3, "{top}");
    let left = corners
        .iter()
        .filter(|p| (p.1 - top).abs() < 1e-6)
        .map(|p| p.0)
        .fold(f64::INFINITY, f64::min);
    assert!((left - 13.1).abs() < 0.3, "{left}");
    // legacyPerspectiveBottom: the face, seen from below it, drew 171 near
    // its top left corner and 144 near its bottom right (#808080 under
    // threePt).
    let sc = scene_of(
        a::PresetCameraType::LegacyPerspectiveBottom,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    let colours = face_seen(&sc, 72.0).colours;
    let reds: Vec<u8> = colours.iter().map(|c| c.rgb.r).collect();
    let (lo, hi) = (reds.iter().min().unwrap(), reds.iter().max().unwrap());
    assert!(*hi >= 165 && *lo <= 147, "{reds:?}");
}

#[test]
fn a_bottom_bevel_is_drawn_only_when_the_camera_sees_the_back() {
    let sp = ShapeSpec {
        extrusion: 18.0 * PT,
        bevel_top: None,
        bevel_bottom: Some(bevel(a::BevelPresetType::Circle, 12.0)),
        ..ShapeSpec::default()
    };
    let mut sc = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    let drawn = |scene: &SceneSpec| {
        let (path, size) = (rect(288.0, 192.0), (288.0, 192.0));
        composed(scene, &sp, (&grey(), None), &path, size)
    };
    let front = drawn(&sc);
    assert!(solid_in(&front).is_none() && paths(&front).len() == 1);
    sc.rotation = Some(Rotation {
        lat: 0.0,
        lon: 180.0,
        rev: 0.0,
    });
    let back = drawn(&sc);
    let solid = solid_in(&back).expect("a bevel round the back");
    assert!(seen(solid, rgb(0x80_8080)).len() > 4);
}

/// #4472C4 through the face's shade, channel by channel, as the face is
/// drawn.
fn lit_face(out: &Scene) -> (i32, i32, i32) {
    let shade = out.face_shade.expect("a lit face");
    let channel = |k: usize, v: f64| {
        v.mul_add(shade.gain[k], shade.added[k])
            .round()
            .clamp(0.0, 255.0) as i32
    };
    (channel(0, 68.0), channel(1, 114.0), channel(2, 196.0))
}

fn seen_from(rig: a::LightRigType, lon: f64) -> Scene {
    let mut sc = scene_of(
        a::PresetCameraType::OrthographicFront,
        rig,
        a::LightRigDirection::T,
    );
    sc.rotation = Some(Rotation {
        lat: 0.0,
        lon,
        rev: 0.0,
    });
    draw(&sc, Some(&extruded(6.0)), &blue(), 288.0, 192.0)
}

#[test]
fn a_back_face_is_lit_by_the_rigs_back_lights() {
    // A #4472C4 rectangle with a 6 pt extrusion seen from lon 180: soft
    // drew its back (28, 48, 84), flood (8, 14, 24) and brightRoom
    // (102, 169, 255), where their fronts drew (68, 112, 191),
    // (58, 98, 167) and (68, 114, 195).
    let close = |got: (i32, i32, i32), want: (i32, i32, i32)| {
        (got.0 - want.0).abs() <= 4 && (got.1 - want.1).abs() <= 4 && (got.2 - want.2).abs() <= 4
    };
    let soft = lit_face(&seen_from(a::LightRigType::Soft, 180.0));
    assert!(close(soft, (28, 48, 84)), "{soft:?}");
    let flood = lit_face(&seen_from(a::LightRigType::Flood, 180.0));
    assert!(close(flood, (8, 14, 24)), "{flood:?}");
    let bright = lit_face(&seen_from(a::LightRigType::BrightRoom, 180.0));
    assert!(close(bright, (102, 169, 255)), "{bright:?}");
}

#[test]
fn a_back_faces_lobes_move_with_the_eye() {
    // balanced drew the same back (31, 51, 89) from lon 180 and
    // (52, 72, 110) from lon 210.
    let straight = lit_face(&seen_from(a::LightRigType::Balanced, 180.0));
    let turned = lit_face(&seen_from(a::LightRigType::Balanced, 210.0));
    assert!((straight.0 - 31).abs() <= 3, "{straight:?}");
    assert!((turned.0 - 52).abs() <= 5, "{turned:?}");
}

#[test]
fn a_face_under_a_steep_perspective_is_shaded_across_it() {
    // perspectiveContrastingLeftFacing under flat: PowerPoint shaded a
    // #4472C4 right triangle from (110, 156, 238) at its near corner to
    // (92, 138, 220); seen straight on the same face is one colour.
    let triangle = polygon(&[(0.0, 0.0), (0.0, 192.0), (288.0, 192.0)]);
    let reds = |camera| -> Vec<i32> {
        let size = (288.0, 192.0);
        let planes = planes_over(
            &flat(camera),
            &extruded(36.0),
            rgb(0x44_72C4),
            &triangle,
            size,
        );
        let face = planes.into_iter().find(|p| p.face).expect("a face");
        face.colours.iter().map(|c| i32::from(c.rgb.r)).collect()
    };
    let steep = reds(a::PresetCameraType::PerspectiveContrastingLeftFacing);
    let spread = steep.iter().max().expect("shades") - steep.iter().min().expect("shades");
    assert!(spread >= 10, "{steep:?}");
    assert_eq!(reds(a::PresetCameraType::IsometricTopUp).len(), 1);
}

/// The extrusion's side colours, one per side the camera shows.
fn side_fills(camera: a::PresetCameraType, material: a::PresetMaterialType) -> Vec<ResolvedColor> {
    let shape = ShapeSpec {
        material,
        ..extruded(36.0)
    };
    let scene = scene_of(camera, a::LightRigType::ThreePt, a::LightRigDirection::T);
    let (path, size) = (rect(288.0, 192.0), (288.0, 192.0));
    let planes = planes_over(&scene, &shape, rgb(0x80_8080), &path, size);
    sides(planes)
        .into_iter()
        .map(|(_, colour)| colour)
        .collect()
}

/// PowerPoint lit an extrusion's sides alike under every camera where
/// the material holds no lobe, and by lights behind the face where it
/// does (probe three-d-scenes, documents `sides` and `cylinder`): a #808080
/// rectangle 3 by 2 in extruded 0.5 in under `threePt` drew its left
/// side 74 in `matte` through `obliqueLeft` and `isometricTopUp` alike
/// (the face's row gives 40), and in `warmMatte` 90 through
/// `obliqueLeft`, 74 through `isometricTopUp`, whose bottom drew 127, and
/// a bottom of 175 through `legacyObliqueBottom` (the face's row gives 39
/// and 55).
#[test]
fn an_extrusions_sides_take_the_light_powerpoint_gave_them() {
    use a::PresetCameraType as C;
    use a::PresetMaterialType as M;
    let cases: [(C, M, &[u32]); 4] = [
        (C::ObliqueLeft, M::Matte, &[0x4A_4A4A]),
        (C::ObliqueLeft, M::WarmMatte, &[0x5A_5A5A]),
        (C::LegacyObliqueBottom, M::WarmMatte, &[0xAF_AFAF]),
        (C::IsometricTopUp, M::WarmMatte, &[0x4A_4A4A, 0x7F_7F7F]),
    ];
    for (camera, material, want) in cases {
        let got = side_fills(camera.clone(), material.clone());
        assert_eq!(got.len(), want.len(), "{camera:?} {material:?}: {got:?}");
        for w in want {
            assert!(
                got.iter().any(|g| near(*g, *w, 4)),
                "{camera:?} {material:?}: {got:?} has no {w:06X}"
            );
        }
    }
}

/// A level line and an upright one have boxes of no height or no width, and the camera turns what
/// they paint as it does the plane they lie in.
#[test]
fn a_box_without_area_turns_with_its_plane() {
    let turned = flat(a::PresetCameraType::IsometricOffAxis1Right);
    let looking = Placing {
        xy: [1.0, 0.0, 0.0, 1.0, -4.0, -3.0],
        ..Placing::default()
    };
    let of = |w: f64, h: f64| Projection::of(&turned, looking, w, h).face_matrix(w, h);
    let whole = of(200.0, 140.0).expect("a turned plane");
    for (w, h) in [(200.0, 0.0), (0.0, 140.0)] {
        let thin = of(w, h).expect("a turned plane");
        for k in 0..4 {
            assert!((thin[k] - whole[k]).abs() < 1e-9, "{w} by {h}: {thin:?}");
        }
        // The point the camera looks at stays where it is.
        let (x, y) = (w / 2.0 + 4.0, h / 2.0 + 3.0);
        let seen = (
            thin[0] * x + thin[2] * y + thin[4],
            thin[1] * x + thin[3] * y + thin[5],
        );
        assert!(
            (seen.0 - x).abs() < 1e-9 && (seen.1 - y).abs() < 1e-9,
            "{seen:?}"
        );
    }
}
