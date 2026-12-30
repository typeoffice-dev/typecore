//! The planes a page's solids are made of are counted before they are made.

use typecore_draw::{Clip, EdgeMode, FillRule, Item, Path, PathBuilder, Point};
use typecore_model::schema::a;

use super::{PT, blue, composed_within, paths, rect, scene_of, scene_within, solid_in};
use crate::fill::Notes;
use crate::page_work::PageWork;
use crate::three_d::budget::{PAGE_PLANES, SOLID_TOO_LARGE};
use crate::three_d::camera::Placing;
use crate::three_d::outline::Outline;
use crate::three_d::scene::scene;
use crate::three_d::spec::{BevelSpec, SceneSpec, ShapeSpec};
use crate::three_d::{Solids, ThreeD};

/// A box with both bevels and an extrusion.
fn solid() -> ShapeSpec {
    let bevel = BevelSpec {
        preset: a::BevelPresetType::Circle,
        width: 6.0 * PT,
        height: 6.0 * PT,
    };
    ShapeSpec {
        extrusion: 20.0 * PT,
        bevel_top: Some(bevel.clone()),
        bevel_bottom: Some(bevel),
        ..ShapeSpec::default()
    }
}

fn seen_by(camera: a::PresetCameraType) -> SceneSpec {
    scene_of(camera, a::LightRigType::ThreePt, a::LightRigDirection::T)
}

/// `count` squares apart from one another in a box 1000 px wide.
fn squares(count: usize) -> Path {
    let mut b = PathBuilder::new();
    for i in 0..count {
        let (x, y) = ((i % 100) as f64 * 10.0, (i / 100) as f64 * 10.0);
        b.move_to(x, y)
            .line_to(x + 5.0, y)
            .line_to(x + 5.0, y + 5.0)
            .line_to(x, y + 5.0)
            .close();
    }
    b.finish().expect("a path")
}

/// [`solid`] over `path` in a box of `size` as `camera` sees it, its planes taken from `work`.
fn raised(
    camera: a::PresetCameraType,
    path: &Path,
    size: (f64, f64),
    left: (&mut PageWork, &mut Notes),
) -> Vec<Item> {
    composed_within(
        &seen_by(camera),
        &solid(),
        (&blue(), None),
        path,
        size,
        left,
    )
}

/// The planes `items` draw: those of a solid, or a strip of a bevel each over the lit face.
fn planes_drawn(items: &[Item]) -> u64 {
    match solid_in(items) {
        Some(solid) => solid.planes().len() as u64,
        None => paths(items).len() as u64 - 1,
    }
}

#[test]
fn a_solid_past_the_planes_of_the_page_is_its_lit_face_alone() {
    for camera in [
        a::PresetCameraType::IsometricTopUp,
        a::PresetCameraType::OrthographicFront,
    ] {
        let draw = |planes: u64| {
            let (mut work, mut notes) = (PageWork::new(planes), Notes::new());
            let (path, size) = (rect(200.0, 100.0), (200.0, 100.0));
            let drawn: Vec<_> = (0..2)
                .map(|_| raised(camera.clone(), &path, size, (&mut work, &mut notes)))
                .collect();
            (drawn, notes)
        };
        let (whole, notes) = draw(PAGE_PLANES);
        assert!(notes.is_empty());
        assert!(whole.iter().all(|items| planes_drawn(items) > 3));
        let (alone, notes) = draw(3);
        assert_eq!(notes, [SOLID_TOO_LARGE], "said once");
        for items in alone {
            assert!(solid_in(&items).is_none());
            assert_eq!(paths(&items).len(), 1);
            assert!(items.iter().any(is_lit), "the face stays lit");
        }
    }
}

fn is_lit(item: &Item) -> bool {
    match item {
        Item::Group(group) => group.filter.is_some() || group.items.iter().any(is_lit),
        _ => false,
    }
}

#[test]
fn a_solid_is_counted_with_no_fewer_planes_than_it_draws() {
    let mut disc = PathBuilder::new();
    disc.move_to(200.0, 100.0)
        .arc_to((100.0, 100.0), 0.0, false, true, Point::new(0.0, 100.0))
        .arc_to((100.0, 100.0), 0.0, false, true, Point::new(200.0, 100.0))
        .close();
    let disc = disc.finish().expect("a disc");
    for path in [rect(200.0, 100.0), disc, squares(40)] {
        for camera in [
            a::PresetCameraType::IsometricTopUp,
            a::PresetCameraType::PerspectiveFront,
            a::PresetCameraType::OrthographicFront,
        ] {
            let (mut work, mut notes) = (PageWork::new(PAGE_PLANES), Notes::new());
            let left = (&mut work, &mut notes);
            let drawn = planes_drawn(&raised(camera.clone(), &path, (200.0, 200.0), left));
            assert!(drawn > 0);
            assert!(
                !work.holds(PAGE_PLANES + 1 - drawn),
                "{camera:?}: {drawn} drawn"
            );
        }
    }
}

#[test]
fn outlines_beside_one_another_are_counted_by_the_steps_of_comparing_them() {
    let scene = seen_by(a::PresetCameraType::IsometricTopUp);
    let shape = ShapeSpec {
        extrusion: 20.0 * PT,
        ..ShapeSpec::default()
    };
    let taken = |count: usize| {
        let (mut work, mut notes) = (PageWork::new(PAGE_PLANES), Notes::new());
        let (path, size) = (squares(count), (1000.0, 1000.0));
        let left = (&mut work, &mut notes);
        composed_within(&scene, &shape, (&blue(), None), &path, size, left);
        (0..=PAGE_PLANES)
            .rev()
            .find(|&left| work.holds(left))
            .map(|left| PAGE_PLANES - left)
    };
    // Four sides each, the points of all the others looked at for each, the outline cut for the
    // face, for the sides and for the contour, and the face and its light.
    assert_eq!(taken(64), Some(256 + 16 + 3 * 4 + 2));
    assert_eq!(taken(1024), Some(4096 + 4096 + 3 * 64 + 2));
}

/// A circle a million kilometres across, whose curves are cut into as many lines as a curve may.
fn immense() -> Path {
    let r = 1e14;
    let mut b = PathBuilder::new();
    b.move_to(2.0 * r, r);
    for _ in 0..200 {
        b.arc_to((r, r), 0.0, false, true, Point::new(0.0, r))
            .arc_to((r, r), 0.0, false, true, Point::new(2.0 * r, r));
    }
    b.close();
    b.finish().expect("a path")
}

/// The lines of all the paths of a shape are counted before its solid is, and what they were
/// worth is taken though the solid is refused.
#[test]
fn a_shape_of_many_immense_paths_takes_what_the_page_has_left() {
    let path = immense();
    let paths = vec![&path; 100];
    let clip = Clip {
        path: path.clone(),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    };
    let three_d = ThreeD {
        scene: seen_by(a::PresetCameraType::IsometricTopUp),
        shape: solid(),
        placing: Placing::default(),
    };
    let fill = blue();
    let outline = Outline {
        paths: &paths,
        strokes: &[],
        clip: &clip,
        fill: &fill,
        line: None,
        widest: None,
        width: 200.0,
        height: 100.0,
    };
    let (mut work, mut notes) = (PageWork::new(PAGE_PLANES), Notes::new());
    let mut solids = Solids {
        work: &mut work,
        notes: &mut notes,
    };
    let out = scene(&three_d, &outline, &mut solids).expect("a scene");
    assert!(out.over.is_empty());
    assert!(out.face_shade.is_some(), "the face stays lit");
    assert_eq!(work.left(), 0);
    assert_eq!(notes, [SOLID_TOO_LARGE]);
}

/// A shape that needs no plane of its own is not cut either once the page has none left.
#[test]
fn no_outline_is_cut_once_the_planes_of_the_page_are_spent() {
    let draw = |planes: u64| {
        let (mut work, mut notes) = (PageWork::new(planes), Notes::new());
        let cut = Solids {
            work: &mut work,
            notes: &mut notes,
        }
        .cutting()
        .is_some();
        let scene = scene_within(
            &seen_by(a::PresetCameraType::PerspectiveFront),
            &ShapeSpec::default(),
            (&blue(), None),
            &rect(200.0, 100.0),
            (200.0, 100.0),
            &mut work,
            &mut notes,
        );
        (cut, scene.face_path.is_some(), notes)
    };
    assert_eq!(draw(1), (true, true, Notes::new()));
    assert_eq!(draw(0), (false, false, vec![SOLID_TOO_LARGE]));
}
