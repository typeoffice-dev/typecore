//! Cases for the 3D rules, each holding what `PowerPoint` 16.113 drew for
//! the same scene (SlideGlance 1's `three_d/tests.rs`, its assertions on
//! SVG text turned into assertions on items).

mod bevels;
mod budget;
mod extrusion;
mod line;
mod slide;
mod translucent;
mod views;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Clip, DisplayList, EdgeMode, FillRule, Item, Paint, Path, PathBuilder, PathEl, PathItem,
    PlaneOutline, PlanePaint, Point, Rect, Shade, Shades, Solid as Raised, Surface,
};
use typecore_model::schema::a;

use super::camera::Placing;
use super::scene::Scene;
use super::spec::{BevelSpec, Rotation, SceneSpec, ShapeSpec};
use super::*;
use crate::fill::tests::ROUND_JOINS;
use crate::fill::{Notes, Placement};
use crate::geometry::Drawn;
use crate::page_work::PageWork;
use crate::shape::face::{Align, Face};
use crate::spec::{FillSpec, OutlineSpec};

/// 1 pt in px.
const PT: f64 = 4.0 / 3.0;

fn scene_of(
    camera: a::PresetCameraType,
    rig: a::LightRigType,
    direction: a::LightRigDirection,
) -> SceneSpec {
    SceneSpec {
        camera,
        rig,
        direction,
        ..SceneSpec::default()
    }
}

fn rgb(hex: u32) -> ResolvedColor {
    ResolvedColor::opaque(Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8))
}

fn grey() -> FillSpec {
    FillSpec::Solid(rgb(0x80_8080))
}

fn blue() -> FillSpec {
    FillSpec::Solid(rgb(0x44_72C4))
}

fn polygon(points: &[(f64, f64)]) -> Path {
    let mut b = PathBuilder::new();
    for (k, &(x, y)) in points.iter().enumerate() {
        if k == 0 {
            b.move_to(x, y);
        } else {
            b.line_to(x, y);
        }
    }
    b.close();
    b.finish().expect("a path")
}

/// A `w` by `h` rectangle traced from its top-left corner clockwise: top,
/// right, bottom, left.
fn rect(w: f64, h: f64) -> Path {
    polygon(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)])
}

fn draw_over(
    scene: &SceneSpec,
    shape: Option<&ShapeSpec>,
    fill: &FillSpec,
    path: &Path,
    size: (f64, f64),
) -> Scene {
    draw_lined(scene, shape, (fill, None), path, size)
}

/// [`draw_over`] with the shape's fill and its line.
fn draw_lined(
    scene: &SceneSpec,
    shape: Option<&ShapeSpec>,
    paint: (&FillSpec, Option<Line>),
    path: &Path,
    size: (f64, f64),
) -> Scene {
    scene_within(
        scene,
        &shape.cloned().unwrap_or_default(),
        paint,
        path,
        size,
        &mut PageWork::new(PAGE_PLANES),
        &mut Notes::new(),
    )
}

/// The scene of a solid that takes its planes from `work`.
fn scene_within(
    scene: &SceneSpec,
    shape: &ShapeSpec,
    (fill, line): (&FillSpec, Option<Line>),
    path: &Path,
    (w, h): (f64, f64),
    work: &mut PageWork,
    notes: &mut Notes,
) -> Scene {
    let three_d = ThreeD {
        scene: scene.clone(),
        shape: shape.clone(),
        placing: Placing::default(),
    };
    let clip = Clip {
        path: path.clone(),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    };
    super::scene(
        &three_d,
        &Outline {
            paths: &[path],
            strokes: &[path],
            clip: &clip,
            fill,
            line,
            widest: None,
            width: w,
            height: h,
        },
        &mut Solids { work, notes },
    )
    .expect("a scene")
}

fn draw(scene: &SceneSpec, shape: Option<&ShapeSpec>, fill: &FillSpec, w: f64, h: f64) -> Scene {
    draw_over(scene, shape, fill, &rect(w, h), (w, h))
}

/// A shape in `path`, all `fill` and with the line `outline`, as it is drawn in `scene`, its
/// planes taken from `work`.
fn composed_within(
    scene: &SceneSpec,
    shape: &ShapeSpec,
    (fill, outline): (&FillSpec, Option<&OutlineSpec>),
    path: &Path,
    (w, h): (f64, f64),
    (work, notes): (&mut PageWork, &mut Notes),
) -> Vec<Item> {
    let three_d = ThreeD {
        scene: scene.clone(),
        shape: shape.clone(),
        placing: Placing::default(),
    };
    let face = Face {
        fill,
        background: None,
        outline,
        placement: Placement {
            size: Some((w, h)),
            ..Placement::default()
        },
        stroke_scale: 1.0,
        crisp: false,
        outline_edges: EdgeMode::Scene,
        align: Align::Centre,
        drawing_defaults: ROUND_JOINS,
        clip: path.clone(),
        growth: &[],
        sampled_line: false,
    };
    let filled = !matches!(fill, FillSpec::None);
    let body = Solid {
        outline: None,
        fill,
        line: outline.and_then(|line| Line::of(line, 1.0, filled)),
    };
    compose(
        &three_d,
        &face,
        &Drawn::Single(path.clone()),
        &body,
        &mut DisplayList::new(960.0, 540.0).expect("a list"),
        &mut Solids { work, notes },
    )
    .expect("a shape")
}

/// [`composed_within`] all the planes of a page.
fn composed(
    scene: &SceneSpec,
    shape: &ShapeSpec,
    paint: (&FillSpec, Option<&OutlineSpec>),
    path: &Path,
    size: (f64, f64),
) -> Vec<Item> {
    let left = (&mut PageWork::new(PAGE_PLANES), &mut Notes::new());
    composed_within(scene, shape, paint, path, size, left)
}

/// The solid `items` draw; `None` where they draw none.
fn solid_in(items: &[Item]) -> Option<&Raised> {
    items.iter().find_map(|item| match item {
        Item::Group(group) => solid_in(&group.items),
        Item::Warp(warp) => match warp.surface() {
            Surface::Solid(solid) => Some(solid),
            Surface::Sheet(_) => None,
        },
        _ => None,
    })
}

/// One plane of a solid as the page shows it.
#[derive(Debug)]
struct Seen {
    /// Its corners on the page, in order.
    corners: Vec<(f64, f64)>,
    /// What each of its shades makes of the colour it shows, from one end to the other.
    colours: Vec<ResolvedColor>,
    /// Whether the others lie over it.
    beneath: bool,
    /// Whether it is the face, which ends at the outline and not at four corners.
    face: bool,
}

/// The planes of `solid`, over which a drawing all of `colour` lies.
fn seen(solid: &Raised, colour: ResolvedColor) -> Vec<Seen> {
    let plane = |plane: &typecore_draw::Plane| {
        let colour = match plane.paint {
            PlanePaint::Drawing => colour,
            PlanePaint::Colour(own) => own,
        };
        let shades = plane.shading.map(|shading| &solid.shades()[shading.shades]);
        let shades = shades.map_or(&[(0.0, Shade::CLEAR)][..], Shades::all);
        Seen {
            corners: plane
                .outline
                .polygons()
                .flatten()
                .map(|p| (p.x, p.y))
                .collect(),
            colours: shades.iter().map(|(_, s)| s.apply(colour)).collect(),
            beneath: plane.beneath,
            face: matches!(plane.outline, PlaneOutline::Polygons(_)),
        }
    };
    solid.planes().iter().map(plane).collect()
}

/// The planes of the solid a shape in `path`, all `colour`, is drawn as in `scene`.
fn planes_over(
    scene: &SceneSpec,
    shape: &ShapeSpec,
    colour: ResolvedColor,
    path: &Path,
    size: (f64, f64),
) -> Vec<Seen> {
    let items = composed(scene, shape, (&FillSpec::Solid(colour), None), path, size);
    seen(solid_in(&items).expect("a solid"), colour)
}

/// The sides of an extrusion among `planes`, each with its colour.
fn sides(planes: Vec<Seen>) -> Vec<(Seen, ResolvedColor)> {
    planes
        .into_iter()
        .filter(|plane| !plane.face)
        .map(|plane| {
            let colour = plane.colours[0];
            (plane, colour)
        })
        .collect()
}

fn near(got: ResolvedColor, want: u32, tolerance: i32) -> bool {
    let w = rgb(want).rgb;
    let g = got.rgb;
    (i32::from(g.r) - i32::from(w.r)).abs() <= tolerance
        && (i32::from(g.g) - i32::from(w.g)).abs() <= tolerance
        && (i32::from(g.b) - i32::from(w.b)).abs() <= tolerance
}

/// The points a path's moves and lines go to, in order.
fn points(path: &Path) -> Vec<(f64, f64)> {
    path.elements()
        .iter()
        .filter_map(|e| match e {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => Some((p.x, p.y)),
            _ => None,
        })
        .collect()
}

/// The paths among `items`, groups opened.
fn paths(items: &[Item]) -> Vec<&PathItem> {
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Path(p) => out.push(p),
            Item::Group(g) => out.extend(paths(&g.items)),
            _ => {}
        }
    }
    out
}

/// The stop colours of each bevel strip's gradient, strip by strip.
fn stop_sets(scene: &Scene) -> Vec<Vec<ResolvedColor>> {
    paths(&scene.over)
        .into_iter()
        .filter_map(|p| match p.fill.as_ref().map(|f| &f.paint) {
            Some(Paint::Linear(g)) => Some(g.stops.as_slice().iter().map(|s| s.color).collect()),
            _ => None,
        })
        .collect()
}

/// #808080's channel through the face's shade.
fn lit_grey(scene: &Scene) -> f64 {
    let shade = scene.face_shade.expect("a lit face");
    128.0f64.mul_add(shade.gain[0], shade.added[0])
}

fn bevel(preset: a::BevelPresetType, points: f64) -> BevelSpec {
    BevelSpec {
        preset,
        width: points * PT,
        height: points * PT,
    }
}

#[test]
fn a_scene_alone_lights_the_face() {
    // A scene with no a:sp3d drew #808080 as #8A8A8A under threePt.
    let s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    let out = draw(&s, None, &grey(), 100.0, 100.0);
    assert!((lit_grey(&out) - 138.0).abs() < 3.0, "{}", lit_grey(&out));
    assert_eq!(out.face_transform, None);
    assert!(out.over.is_empty());
}

#[test]
fn an_oblique_extrusion_draws_its_lit_left_and_top_sides() {
    // obliqueTopLeft, harsh `t`, a 36 pt extrusion coloured #2F5597 on a
    // 180 x 108 pt face: the left side #4680E5, the top #244478, both
    // reaching 7.75 pt past the face.
    let s = scene_of(
        a::PresetCameraType::ObliqueTopLeft,
        a::LightRigType::Harsh,
        a::LightRigDirection::T,
    );
    let sp = ShapeSpec {
        extrusion: 36.0 * PT,
        extrusion_color: Some(rgb(0x2F_5597)),
        ..ShapeSpec::default()
    };
    let size = (240.0, 144.0);
    let path = rect(size.0, size.1);
    let shown = sides(planes_over(&s, &sp, rgb(0x80_8080), &path, size));
    assert_eq!(shown.len(), 2, "two sides show: {shown:?}");
    let of = |colour| shown.iter().find(|(_, c)| near(*c, colour, 12));
    assert!(of(0x24_4478).is_some(), "{shown:?}");
    // 7.75 pt is 10.33 px.
    let want = [
        (0.0, 144.0),
        (0.0, 0.0),
        (-10.354, -10.354),
        (-10.354, 133.646),
    ];
    let (left, _) = of(0x46_80E5).expect("the left side");
    assert_eq!(left.corners.len(), 4);
    for (got, want) in left.corners.iter().zip(want) {
        assert!(
            (got.0 - want.0).abs() < 1e-3 && (got.1 - want.1).abs() < 1e-3,
            "{left:?}"
        );
    }
    let out = draw(&s, Some(&sp), &grey(), size.0, size.1);
    assert_eq!(out.face_transform, None);
}

#[test]
fn a_turned_camera_turns_the_face_and_shows_the_side_it_turns_toward() {
    // lon 40 showed the right side of a 3 x 2 in shape and narrowed its
    // face to cos 40 of its width.
    let mut s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    s.rotation = Some(Rotation {
        lat: 0.0,
        lon: 40.0,
        rev: 0.0,
    });
    let sp = ShapeSpec {
        extrusion: 18.0 * PT,
        ..ShapeSpec::default()
    };
    let out = draw(&s, Some(&sp), &grey(), 288.0, 192.0);
    let m = out.face_transform.expect("a turn").matrix();
    assert!(
        (m[0] - 0.766).abs() < 1e-3 && m[1].abs() < 1e-9 && m[2].abs() < 1e-9,
        "{m:?}"
    );
    assert!((m[3] - 1.0).abs() < 1e-9, "{m:?}");
    // One side, right of the face: every x in it is past the face's
    // right edge, which lands at 144 + 144 * cos 40.
    let path = rect(288.0, 192.0);
    let shown = sides(planes_over(&s, &sp, rgb(0x80_8080), &path, (288.0, 192.0)));
    assert_eq!(shown.len(), 1, "{shown:?}");
    let first = shown[0].0.corners[0];
    assert!(
        (first.0 - 254.31).abs() < 0.01 && first.1.abs() < 1e-9,
        "{first:?}"
    );
    // The rig turns with the shape: the turned face kept close to its
    // straight-on colour, #808080 drawn about #8A8A8A; the lobes moving
    // with the eye take it 4 levels darker.
    assert!((lit_grey(&out) - 138.0).abs() < 5.0, "{}", lit_grey(&out));
}

fn angle_bevel_out(direction: a::LightRigDirection) -> Scene {
    let s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        direction,
    );
    let sp = ShapeSpec {
        bevel_top: Some(bevel(a::BevelPresetType::Angle, 9.0)),
        ..ShapeSpec::default()
    };
    draw(&s, Some(&sp), &grey(), 288.0, 240.0)
}

#[test]
fn an_angle_bevel_lights_each_edge_as_powerpoint_did() {
    // threePt `t`, warmMatte, #808080 with a 9 pt angle bevel: top
    // #8D8D8D, right #4E4E4E, bottom #4B4B4B, left #6E6E6E.
    let sets = stop_sets(&angle_bevel_out(a::LightRigDirection::T));
    assert_eq!(sets.len(), 4, "one strip per edge: {sets:?}");
    for (set, want) in sets
        .iter()
        .zip([0x8D_8D8D, 0x4E_4E4E, 0x4B_4B4B, 0x6E_6E6E])
    {
        // The rig's row is fitted to the lit disc, where a surface leaning
        // 45 degrees down read #545454; the same lean on a rectangle's
        // flat bevel face read #4B4B4B, so the row answers to within that.
        assert!(near(set[0], want, 14), "{set:?} against {want:06X}");
        assert!(
            set.iter().all(|c| c == &set[0]),
            "a flat face is one colour"
        );
    }
}

#[test]
fn a_circle_bevel_peaks_where_its_surface_leans_toward_the_light() {
    // A 12 pt circle bevel on #808080 under threePt `t`: along the top
    // edge, 0.23 of the way in #8A8A8A, 0.62 in #C5C5C5, 0.93 in #989898.
    let s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    let sp = ShapeSpec {
        bevel_top: Some(bevel(a::BevelPresetType::Circle, 12.0)),
        ..ShapeSpec::default()
    };
    let out = draw(&s, Some(&sp), &grey(), 288.0, 240.0);
    let top = &stop_sets(&out)[0];
    assert!(near(top[4], 0x8A_8A8A, 14), "{top:?}");
    assert!(near(top[12], 0xC5_C5C5, 14), "{top:?}");
    assert!(near(top[18], 0x98_9898, 14), "{top:?}");
}

/// A corner sharper than the mitre limit is cut at four bevel widths.
///
/// A 300 by 60 triangle's far corner is 11 degrees, where an uncut mitre
/// would run ten widths inward and spike across the face; every other
/// shape in this file has right angles, whose mitre is 1.4 widths, so
/// none of them reaches the limit.
#[test]
fn a_sharp_corner_is_cut_short_rather_than_spiking_inward() {
    let s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    let sp = ShapeSpec {
        bevel_top: Some(bevel(a::BevelPresetType::Angle, 12.0)),
        ..ShapeSpec::default()
    };
    let triangle = polygon(&[(0.0, 0.0), (300.0, 0.0), (0.0, 60.0)]);
    let out = draw_over(&s, Some(&sp), &grey(), &triangle, (300.0, 60.0));
    // 12 pt is 16 px.
    let width_px = 16.0;
    let mut longest = 0.0_f64;
    for strip in paths(&out.over) {
        let p = points(&strip.path);
        assert_eq!(p.len(), 4, "a strip is four corners: {p:?}");
        // The strip runs outer i, outer j, inset j, inset i: a corner's
        // mitre is the distance from its outer point to its inset one.
        for (outer, inset) in [(0, 3), (1, 2)] {
            longest = longest.max(libm::hypot(
                p[outer].0 - p[inset].0,
                p[outer].1 - p[inset].1,
            ));
        }
    }
    assert!(
        (longest - 4.0 * width_px).abs() < 0.05,
        "the sharpest corner's mitre is {longest} px, not four widths ({} px)",
        4.0 * width_px
    );
}

#[test]
fn the_light_direction_turns_the_lit_edge() {
    let top = stop_sets(&angle_bevel_out(a::LightRigDirection::T));
    let left = stop_sets(&angle_bevel_out(a::LightRigDirection::L));
    // The left edge (the fourth) is lighter when the light comes from
    // the left.
    assert!(left[3][0].rgb.g > top[3][0].rgb.g, "{top:?} {left:?}");
}

#[test]
fn a_contour_strokes_the_face() {
    let sp = ShapeSpec {
        contour_width: 38_100.0 / 9525.0,
        contour_color: Some(rgb(0x00_00FF)),
        ..ShapeSpec::default()
    };
    let out = draw(&SceneSpec::default(), Some(&sp), &grey(), 100.0, 100.0);
    let stroked = paths(&out.over)
        .into_iter()
        .find_map(|p| p.stroke.as_ref().filter(|_| p.fill.is_none()))
        .expect("a contour");
    assert_eq!(stroked.paint, Paint::Solid(rgb(0x00_00FF)));
    assert_eq!(stroked.width(), 4.0);
}

#[test]
fn an_oblique_camera_lights_the_face_as_seen_down_its_shear() {
    // #808080 under threePt / warmMatte: PowerPoint drew the face
    // (138, 138, 138) straight on, (135, 135, 135) through obliqueTop and
    // (180, 180, 180) through legacyObliqueBottom.
    for (camera, want) in [
        (a::PresetCameraType::OrthographicFront, 138),
        (a::PresetCameraType::ObliqueTop, 135),
        (a::PresetCameraType::LegacyObliqueBottom, 180),
    ] {
        let s = scene_of(
            camera.clone(),
            a::LightRigType::ThreePt,
            a::LightRigDirection::T,
        );
        let out = draw(&s, Some(&ShapeSpec::default()), &grey(), 100.0, 100.0);
        let lit = out
            .face_shade
            .expect("a shade")
            .apply(ResolvedColor::opaque(Rgb::new(0x80, 0x80, 0x80)));
        assert!(
            (i32::from(lit.rgb.r) - want).abs() <= 2,
            "{camera:?}: {lit:?}"
        );
    }
}

#[test]
fn a_legacy_rig_or_material_lights_the_face_as_powerpoint_did() {
    // The centre of a disc PowerPoint drew under each pair, to within the
    // fits' error there.
    for (rig, material, fill, want) in [
        (
            a::LightRigType::LegacyNormal2,
            a::PresetMaterialType::WarmMatte,
            blue(),
            0x1E_345B,
        ),
        (
            a::LightRigType::LegacyHarsh1,
            a::PresetMaterialType::WarmMatte,
            grey(),
            0xC3_C3C3,
        ),
        (
            a::LightRigType::ThreePt,
            a::PresetMaterialType::LegacyMetal,
            blue(),
            0x36_599B,
        ),
    ] {
        let s = scene_of(
            a::PresetCameraType::OrthographicFront,
            rig.clone(),
            a::LightRigDirection::T,
        );
        // The disc's bevel gives it depth, which a legacy metal face
        // with none is lit otherwise for.
        let sp = ShapeSpec {
            material: material.clone(),
            bevel_top: Some(BevelSpec::default()),
            ..ShapeSpec::default()
        };
        let out = draw(&s, Some(&sp), &fill, 100.0, 100.0);
        let FillSpec::Solid(colour) = fill else {
            unreachable!()
        };
        let lit = out.face_shade.expect("a shade").apply(colour);
        assert!(near(lit, want, 8), "{rig:?} {material:?}: {lit:?}");
    }
    // legacyMatte drew byte for byte as matte.
    let s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::Soft,
        a::LightRigDirection::T,
    );
    let shade = |material| {
        let sp = ShapeSpec {
            material,
            ..ShapeSpec::default()
        };
        draw(&s, Some(&sp), &grey(), 100.0, 100.0).face_shade
    };
    assert_eq!(
        shade(a::PresetMaterialType::LegacyMatte),
        shade(a::PresetMaterialType::Matte)
    );
}

#[test]
fn the_same_scene_draws_the_same_items() {
    let sp = ShapeSpec {
        extrusion: 228_600.0 / 9525.0,
        bevel_top: Some(BevelSpec::default()),
        ..ShapeSpec::default()
    };
    let s = scene_of(
        a::PresetCameraType::IsometricTopUp,
        a::LightRigType::Balanced,
        a::LightRigDirection::Tr,
    );
    let drawn = || composed(&s, &sp, (&grey(), None), &rect(120.0, 80.0), (120.0, 80.0));
    assert_eq!(drawn(), drawn());
}

#[test]
fn a_back_face_seen_from_a_turned_camera_takes_powerpoints_colour() {
    // The centre of a #4472C4 face with a 6 pt extrusion under soft /
    // translucentPowder: PowerPoint drew (97, 111, 135) straight from
    // behind and (165, 173, 187) from `lon` 130, the back brightening as
    // the view leaves its axis.
    for (lon, want) in [(180.0, 0x61_6F87), (130.0, 0xA5_ADBB)] {
        let mut s = scene_of(
            a::PresetCameraType::OrthographicFront,
            a::LightRigType::Soft,
            a::LightRigDirection::T,
        );
        s.rotation = Some(Rotation {
            lat: 0.0,
            lon,
            rev: 0.0,
        });
        let sp = ShapeSpec {
            material: a::PresetMaterialType::TranslucentPowder,
            extrusion: 6.0 * PT,
            ..ShapeSpec::default()
        };
        let out = draw(&s, Some(&sp), &blue(), 192.0, 192.0);
        let lit = out
            .face_shade
            .expect("a shade")
            .apply(ResolvedColor::opaque(Rgb::new(0x44, 0x72, 0xC4)));
        // The colour as it shows over the white page.
        let shown = |c: u8| (f64::from(c) * lit.alpha + 255.0 * (1.0 - lit.alpha)).round() as u8;
        let lit = ResolvedColor::opaque(Rgb::new(
            shown(lit.rgb.r),
            shown(lit.rgb.g),
            shown(lit.rgb.b),
        ));
        assert!(near(lit, want, 8), "lon {lon}: {lit:?}");
    }
}
