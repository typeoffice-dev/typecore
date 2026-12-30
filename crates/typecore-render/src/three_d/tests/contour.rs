//! The contour of a solid: tubes along its edges, as `PowerPoint` 16.114 drew them in the documents
//! `contours` and `edges` (`testing/powerpoint-probes/three-d-kinds`).

use super::*;

/// The size of the box, how deep it is and how wide its contour, in px.
const SIZE: (f64, f64) = (200.0, 100.0);
const DEPTH: f64 = 40.0;
const WIDTH: f64 = 8.0;

/// The facets of a tube the viewer sees, and those of a ball.
const OF_TUBE: usize = 3;
const OF_BALL: usize = 9;

const RED: u32 = 0xFF_0000;

fn contoured(extrusion: f64) -> ShapeSpec {
    ShapeSpec {
        extrusion,
        contour_width: WIDTH,
        contour_color: Some(rgb(RED)),
        ..ShapeSpec::default()
    }
}

fn seen_by(camera: a::PresetCameraType) -> SceneSpec {
    scene_of(camera, a::LightRigType::ThreePt, a::LightRigDirection::T)
}

/// A box, or what else `path` bounds, seen by a camera that shows its front and two of its sides.
fn drawn(shape: &ShapeSpec, path: &Path) -> Vec<Seen> {
    let scene = seen_by(a::PresetCameraType::IsometricOffAxis1Right);
    planes_over(&scene, shape, rgb(0x80_8080), path, SIZE)
}

/// The facets of the contour among `planes`.
fn facets(planes: Vec<Seen>) -> Vec<Seen> {
    let red = [rgb(RED)];
    planes.into_iter().filter(|p| p.colours == red).collect()
}

/// The box around the corners of `planes`.
fn extent(planes: &[Seen]) -> [f64; 4] {
    let corners = planes.iter().flat_map(|plane| &plane.corners);
    corners.fold(
        [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
        |[x0, y0, x1, y1], &(x, y)| [x0.min(x), y0.min(y), x1.max(x), y1.max(y)],
    )
}

#[test]
fn a_box_has_a_tube_along_each_edge_and_a_ball_at_each_corner() {
    let path = rect(SIZE.0, SIZE.1);
    let deep = facets(drawn(&contoured(DEPTH), &path));
    assert_eq!(deep.len(), 12 * OF_TUBE + 8 * OF_BALL);
    // What hides a part of the box hides its contour there.
    assert!(deep.iter().all(|facet| facet.beneath));
    // One without a depth has one outline.
    let flat = facets(drawn(&contoured(0.0), &path));
    assert_eq!(flat.len(), 4 * OF_TUBE + 4 * OF_BALL);
}

#[test]
fn a_contour_lies_half_outside_the_edge_and_half_over_the_face() {
    let scene = seen_by(a::PresetCameraType::OrthographicFront);
    let path = rect(SIZE.0, SIZE.1);
    let planes = planes_over(&scene, &contoured(0.0), rgb(0x80_8080), &path, SIZE);
    let half = WIDTH / 2.0;
    let want = [-half, -half, SIZE.0 + half, SIZE.1 + half];
    let facets = facets(planes);
    for (got, want) in extent(&facets).iter().zip(want) {
        assert!((got - want).abs() < 1e-9, "{got} for {want}");
    }
    // The tube along the top reaches as far into the face: its lower side runs along it there.
    let inside = facets.iter().flat_map(|facet| &facet.corners);
    let over =
        inside.filter(|(x, y)| (*x - SIZE.0 / 2.0).abs() <= SIZE.0 / 2.0 && *y < SIZE.1 / 2.0);
    let deepest = over.map(|(_, y)| *y).fold(f64::MIN, f64::max);
    assert!((deepest - half).abs() < 1e-9, "{deepest}");
}

/// PowerPoint 16.114 drew an edge through the depth where the outline turned by 15 degrees and none
/// where it turned by 10.
#[test]
fn an_edge_runs_through_the_depth_where_the_outline_bends() {
    // A box whose lower side bends by `angle` in its middle.
    let bent = |angle: f64| {
        let half = SIZE.0 / 2.0;
        let down = half * libm::tan((angle / 2.0).to_radians());
        let path = polygon(&[
            (0.0, 0.0),
            (SIZE.0, 0.0),
            (SIZE.0, SIZE.1 - down),
            (half, SIZE.1),
            (0.0, SIZE.1 - down),
        ]);
        facets(drawn(&contoured(DEPTH), &path)).len()
    };
    let without = 4 * OF_BALL * 2 + (5 * 2 + 4) * OF_TUBE;
    assert_eq!(bent(10.0), without);
    assert_eq!(bent(15.0), without + OF_TUBE + 2 * OF_BALL);
}

#[test]
fn a_curve_has_an_edge_through_the_depth_where_it_turns_away() {
    let mut disc = PathBuilder::new();
    let (w, h) = SIZE;
    disc.move_to(w, h / 2.0)
        .arc_to(
            (w / 2.0, h / 2.0),
            0.0,
            false,
            true,
            Point::new(0.0, h / 2.0),
        )
        .arc_to((w / 2.0, h / 2.0), 0.0, false, true, Point::new(w, h / 2.0))
        .close();
    let disc = disc.finish().expect("a disc");
    let planes = drawn(&contoured(DEPTH), &disc);
    let face = planes.iter().find(|plane| plane.face).expect("a face");
    let around = face.corners.len();
    let facets = facets(planes);
    assert_eq!(facets.len(), (2 * around + 2) * OF_TUBE);
}

/// PowerPoint 16.114 moved a box back by half the width of its contour, and not one whose bevel
/// stands as high.
#[test]
fn a_contour_past_the_front_moves_the_solid_back() {
    let scene = seen_by(a::PresetCameraType::ObliqueTopLeft);
    let path = rect(SIZE.0, SIZE.1);
    let face = |shape: &ShapeSpec| {
        let planes = planes_over(&scene, shape, rgb(0x80_8080), &path, SIZE);
        let face = planes.into_iter().find(|plane| plane.face);
        extent(&[face.expect("a face")])
    };
    let plain = ShapeSpec {
        extrusion: DEPTH,
        ..ShapeSpec::default()
    };
    let (at, moved) = (face(&plain), face(&contoured(DEPTH)));
    // The camera draws what lies one px behind the page as far up and left as it draws the far end
    // of a side its depth away.
    let sides = sides(planes_over(&scene, &plain, rgb(0x80_8080), &path, SIZE));
    let [x, y, ..] = extent(&sides.into_iter().map(|(side, _)| side).collect::<Vec<_>>());
    let back = WIDTH / 2.0 / DEPTH;
    assert!(x < 0.0 && y < 0.0);
    assert!((moved[0] - at[0] - x * back).abs() < 1e-9, "{moved:?}");
    assert!((moved[1] - at[1] - y * back).abs() < 1e-9, "{moved:?}");
    let bevelled = |shape: ShapeSpec| ShapeSpec {
        bevel_top: Some(BevelSpec {
            preset: a::BevelPresetType::Angle,
            width: 10.0,
            height: WIDTH / 2.0,
        }),
        ..shape
    };
    assert_eq!(face(&bevelled(plain)), face(&bevelled(contoured(DEPTH))));
}

#[test]
fn a_contour_is_opaque_and_black_where_it_names_no_colour() {
    let path = rect(SIZE.0, SIZE.1);
    let colours = |colour: Option<ResolvedColor>| {
        let shape = ShapeSpec {
            contour_color: colour,
            ..contoured(0.0)
        };
        let planes = drawn(&shape, &path).into_iter();
        let tubes: Vec<_> = planes.filter(|p| p.beneath).map(|p| p.colours).collect();
        assert_eq!(tubes.len(), 4 * OF_TUBE + 4 * OF_BALL);
        tubes
    };
    assert!(colours(None).iter().all(|c| *c == [rgb(0)]));
    let clear = ResolvedColor::new(rgb(RED).rgb, 0.5);
    assert!(colours(Some(clear)).iter().all(|c| *c == [rgb(RED)]));
}

/// Nothing of a wireframe hides the far side of its contour.
#[test]
fn a_wireframe_has_its_contour_by_itself() {
    let shape = ShapeSpec {
        material: a::PresetMaterialType::LegacyWireframe,
        ..contoured(DEPTH)
    };
    let scene = seen_by(a::PresetCameraType::IsometricOffAxis1Right);
    let path = rect(SIZE.0, SIZE.1);
    let items = composed(&scene, &shape, (&grey(), None), &path, SIZE);
    assert_eq!(paths(&items).len(), 1, "its wires");
    let planes = seen(solid_in(&items).expect("a contour"), rgb(0x80_8080));
    let whole = 12 * OF_TUBE + 8 * OF_BALL;
    assert_eq!(planes.len(), whole);
    assert_eq!(facets(planes).len(), whole);
}
