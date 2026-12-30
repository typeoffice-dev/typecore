//! The bevels of a solid its camera turns: how high they stand and how their planes join. The heights
//! are those `PowerPoint` 16.114 drew in the document `profiles`
//! (`testing/powerpoint-probes/three-d-kinds`).

use super::*;

/// The size of the shape, and how wide and how high its bevel is, in px.
const SIZE: (f64, f64) = (200.0, 140.0);
const WIDE: f64 = 40.0;
const HIGH: f64 = 10.0;

const BLUE: u32 = 0x44_72C4;

/// The planes of a shape in `path` with the bevel `preset`, and nothing else in depth.
fn bevelled(scene: &SceneSpec, preset: a::BevelPresetType, path: &Path) -> Vec<Seen> {
    let shape = ShapeSpec {
        bevel_top: Some(BevelSpec {
            preset,
            width: WIDE,
            height: HIGH,
        }),
        ..ShapeSpec::default()
    };
    planes_over(scene, &shape, rgb(BLUE), path, SIZE)
}

fn seen_by(camera: a::PresetCameraType) -> SceneSpec {
    scene_of(camera, a::LightRigType::ThreePt, a::LightRigDirection::T)
}

/// Whether `a` and `b` are one point.
fn same(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

/// The least column and row of the corners of `planes`.
fn upper_left<'s>(planes: impl IntoIterator<Item = &'s Seen>) -> (f64, f64) {
    let corners = planes.into_iter().flat_map(|plane| &plane.corners);
    corners.fold((f64::MAX, f64::MAX), |(x0, y0), &(x, y)| {
        (x0.min(x), y0.min(y))
    })
}

#[test]
fn the_planes_of_a_bevel_join_edge_to_edge() {
    let (w, h) = SIZE;
    let mut disc = PathBuilder::new();
    let radii = (w / 2.0, h / 2.0);
    disc.move_to(w, h / 2.0)
        .arc_to(radii, 0.0, false, true, Point::new(0.0, h / 2.0))
        .arc_to(radii, 0.0, false, true, Point::new(w, h / 2.0))
        .close();
    let disc = disc.finish().expect("a disc");
    // Turned so little that no plane of the bevel faces away.
    let scene = SceneSpec {
        rotation: Some(Rotation {
            lat: 5.0,
            lon: 10.0,
            rev: 0.0,
        }),
        ..seen_by(a::PresetCameraType::OrthographicFront)
    };
    for (preset, path) in [
        (a::BevelPresetType::Circle, rect(w, h)),
        (a::BevelPresetType::Angle, disc),
    ] {
        let planes = bevelled(&scene, preset, &path);
        let edges: Vec<_> = planes
            .iter()
            .flat_map(|plane| {
                let next = plane.corners.iter().cycle().skip(1);
                plane.corners.iter().copied().zip(next.copied())
            })
            .collect();
        let joined = |&&(a, b): &&_| edges.iter().any(|&(c, d)| same(a, d) && same(b, c));
        let alone = edges.iter().filter(|edge| !joined(edge)).count();
        let face = planes.iter().find(|plane| plane.face).expect("a face");
        assert_eq!(
            alone,
            face.corners.len(),
            "the edges along its outline alone"
        );
    }
}

#[test]
fn a_face_stands_where_its_bevel_ends() {
    // This camera draws what lies behind the page up and to the left.
    let scene = seen_by(a::PresetCameraType::ObliqueTopLeft);
    for (preset, below) in [
        (a::BevelPresetType::Circle, 0.0),
        (a::BevelPresetType::Cross, 0.0),
        (a::BevelPresetType::HardEdge, 0.175),
        (a::BevelPresetType::RelaxedInset, 0.358),
        (a::BevelPresetType::SoftRound, 0.666),
        (a::BevelPresetType::Slope, 0.989),
    ] {
        let planes = bevelled(&scene, preset.clone(), &rect(SIZE.0, SIZE.1));
        // The outline of the shape stands as deep as the bevel is high.
        let (x, y) = upper_left(&planes);
        assert!(x < -1.0 && y < -1.0, "{preset:?}: {x} {y}");
        let face = upper_left(planes.iter().filter(|plane| plane.face));
        let want = (WIDE + x * below, WIDE + y * below);
        assert!(
            (face.0 - want.0).abs() < 1e-9 && (face.1 - want.1).abs() < 1e-9,
            "{preset:?}: {face:?} for {want:?}"
        );
    }
}

#[test]
fn an_upright_wall_of_a_bevel_faces_out_where_it_rises_and_in_where_it_falls() {
    let scene = seen_by(a::PresetCameraType::ObliqueTopLeft);
    // How tall the upright walls seen are, as shares of the bevel's height.
    let walls = |preset| {
        let planes = bevelled(&scene, preset, &rect(SIZE.0, SIZE.1));
        let (x, y) = upper_left(&planes);
        let up = |from: (f64, f64), to: (f64, f64)| ((to.0 - from.0) / x, (to.1 - from.1) / y);
        let upright = |plane: &Seen| {
            let [a, b, c, d] = plane.corners[..] else {
                return None;
            };
            // Both its ends run straight through the depth.
            let (one, other) = (up(a, d), up(b, c));
            same(one, other).then_some(one.0.abs())
        };
        let strips = planes.iter().filter(|plane| !plane.face);
        strips.filter_map(upright).collect::<Vec<_>>()
    };
    let near = |walls: &[f64], want: f64| walls.iter().all(|wall| (wall - want).abs() < 0.03);
    assert!(walls(a::BevelPresetType::Angle).is_empty());
    // Along the left and the top edge the camera sees what rises, along the others what falls.
    let cross = walls(a::BevelPresetType::Cross);
    assert!(cross.len() == 2 && near(&cross, 0.746), "{cross:?}");
    let divot = walls(a::BevelPresetType::Divot);
    assert!(divot.len() == 4 && near(&divot, 0.53), "{divot:?}");
}
