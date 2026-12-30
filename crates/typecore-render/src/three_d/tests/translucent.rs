//! Translucent materials: what PowerPoint 16.114 drew through `clear` and
//! `translucentPowder` (probe three-d-scenes, documents `translucent` and
//! `tdiscs`).

use super::*;
use crate::three_d::light::Lighting;

/// 1 in in px.
const INCH: f64 = 96.0;

/// A square seen from above with an extrusion as deep as an inch.
fn deep_square(material: a::PresetMaterialType) -> (SceneSpec, ShapeSpec) {
    let mut s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    s.rotation = Some(Rotation {
        lat: 40.0,
        lon: 0.0,
        rev: 0.0,
    });
    let sp = ShapeSpec {
        material,
        extrusion: INCH,
        extrusion_color: Some(rgb(0xFF_0000)),
        ..ShapeSpec::default()
    };
    (s, sp)
}

fn face_of(material: a::PresetMaterialType) -> Shade {
    let (s, sp) = deep_square(material);
    let out = draw(&s, Some(&sp), &grey(), 2.5 * INCH, 2.5 * INCH);
    out.face_shade.expect("a shade")
}

fn walls_of(material: a::PresetMaterialType) -> Vec<(Seen, ResolvedColor)> {
    let (s, sp) = deep_square(material);
    let size = (2.5 * INCH, 2.5 * INCH);
    let path = rect(size.0, size.1);
    sides(planes_over(&s, &sp, rgb(0x80_8080), &path, size))
}

#[test]
fn a_clear_face_covers_as_much_as_its_turn_from_the_eye_gives() {
    // PowerPoint's picture of a `clear` face seen from `lat` 40 had an
    // opacity of 79 / 255 at its centre and of a straight-on one 25 / 255,
    // a `translucentPowder` one 136 / 255 and 178 / 255, under every rig.
    let alpha = face_of(a::PresetMaterialType::Clear).alpha;
    assert!((alpha * 255.0 - 79.0).abs() < 1.5, "{alpha}");
    let alpha = face_of(a::PresetMaterialType::TranslucentPowder).alpha;
    assert!((alpha * 255.0 - 136.0).abs() < 1.5, "{alpha}");
    let alpha = face_of(a::PresetMaterialType::Matte).alpha;
    assert!((alpha - 1.0).abs() < f64::EPSILON);
    for (material, want) in [
        (a::PresetMaterialType::Clear, 25.0),
        (a::PresetMaterialType::TranslucentPowder, 178.0),
    ] {
        let lighting = Lighting::new(&a::LightRigType::Flood, &a::LightRigDirection::T, &material);
        let alpha = lighting.shade_seen([0.0, 0.0, 1.0], [0.0, 0.0, 1.0]).alpha;
        assert!((alpha * 255.0 - want).abs() < 1.5, "{material:?} {alpha}");
    }
}

#[test]
fn a_clear_extrusion_shows_its_far_walls_through_the_face() {
    // From `lat` 40 a `clear` cylinder's far inner wall showed red through
    // the lower part of its #808080 face, at an opacity of 0.42 (the
    // wall's own turn from the eye), and a matte one drew only the walls
    // facing the eye.
    let matte = walls_of(a::PresetMaterialType::Matte);
    assert_eq!(matte.len(), 1, "{matte:?}");
    assert!((matte[0].1.alpha - 1.0).abs() < f64::EPSILON);
    // The walls above and below the face, one seen from outside and one
    // from inside, both at `|n . v|` = sin 40; the walls left and right
    // are seen edge on.
    let clear = walls_of(a::PresetMaterialType::Clear);
    assert_eq!(clear.len(), 2, "{clear:?}");
    assert!(
        clear
            .iter()
            .all(|(_, c)| c.rgb.r > c.rgb.g && (c.alpha - 0.42).abs() < 0.02),
        "{clear:?}"
    );
    // The far one lies beneath the face.
    let beneath = clear.iter().filter(|(wall, _)| wall.beneath).count();
    assert_eq!(beneath, 1, "{clear:?}");
}

#[test]
fn a_translucent_disc_takes_powerpoints_colour_under_its_opacity() {
    // The centre of a #4472C4 disc carrying a circle bevel, straight on
    // (document `tdiscs`): `clear` under threePt (60, 102, 204) at 25 / 255,
    // `translucentPowder` (136, 185, 254) at 178 / 255. What shows over a
    // page is the colour times the opacity.
    for (material, want, coverage) in [
        (
            a::PresetMaterialType::Clear,
            [60.0, 102.0, 204.0],
            25.0 / 255.0,
        ),
        (
            a::PresetMaterialType::TranslucentPowder,
            [136.0, 185.0, 254.0],
            178.0 / 255.0,
        ),
    ] {
        let lighting = Lighting::new(
            &a::LightRigType::ThreePt,
            &a::LightRigDirection::T,
            &material,
        );
        let got = lighting
            .shade_seen([0.0, 0.0, 1.0], [0.0, 0.0, 1.0])
            .apply(rgb(0x44_72C4));
        let shown = [got.rgb.r, got.rgb.g, got.rgb.b].map(|c| f64::from(c) * got.alpha);
        for (s, w) in shown.iter().zip(want) {
            assert!((s - w * coverage).abs() < 2.0, "{material:?} {shown:?}");
        }
    }
}

#[test]
fn a_circle_bevel_stands_upright_at_the_edge() {
    // PowerPoint's domed disc darkened over its last 2 percent of radius
    // to the colour of a side facing the same way: the circle bevel's
    // first stop is at the edge, lit as that side.
    let s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    let sp = ShapeSpec {
        bevel_top: Some(BevelSpec {
            preset: a::BevelPresetType::Circle,
            width: 40.0,
            height: 40.0,
        }),
        ..ShapeSpec::default()
    };
    let out = draw(&s, Some(&sp), &grey(), 120.0, 80.0);
    let lighting = Lighting::new(
        &a::LightRigType::ThreePt,
        &a::LightRigDirection::T,
        &a::PresetMaterialType::WarmMatte,
    );
    let side = lighting
        .shade_seen([0.0, 1.0, 0.0], [0.0, 0.0, 1.0])
        .apply(rgb(0x80_8080));
    let mut seen = false;
    for item in &out.over {
        let Item::Group(g) = item else { continue };
        for strip in &g.items {
            let Item::Path(p) = strip else { continue };
            let Some(Paint::Linear(l)) = p.fill.as_ref().map(|f| &f.paint) else {
                continue;
            };
            let first = &l.stops.as_slice()[0];
            assert!(first.offset.abs() < 1e-9, "{}", first.offset);
            // The bottom edge's strip runs upward from the edge.
            if (l.end.y - l.start.y) < -1.0 && (l.end.x - l.start.x).abs() < 1e-6 {
                assert_eq!(first.color, side);
                seen = true;
            }
        }
    }
    assert!(seen);
}

#[test]
fn a_translucent_face_is_drawn_at_its_opacity_and_shows_none_of_itself_under_its_bevel() {
    // A `clear` face over white drew 25 / 255 of itself straight on; its
    // bevel lies over the page, not over the face (document `tdiscs`: the
    // opacity follows the bevel's own normal alone).
    let s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    let sp = ShapeSpec {
        material: a::PresetMaterialType::Clear,
        bevel_top: Some(BevelSpec::default()),
        ..ShapeSpec::default()
    };
    let out = draw(&s, Some(&sp), &grey(), 120.0, 80.0);
    assert!(out.face_clip.is_some());
    let face = PathItem::filled(
        rect(120.0, 80.0),
        typecore_draw::Fill {
            paint: Paint::Solid(rgb(0x80_8080)),
            rule: FillRule::NonZero,
        },
    );
    let items = lit(vec![Item::Path(face)], out.face_shade).expect("lit");
    let Item::Group(g) = &items[0] else {
        panic!("a group")
    };
    let filter = g.filter.as_ref().expect("a filter");
    let alpha = filter.primitives().iter().find_map(|p| match p {
        typecore_draw::Primitive::ComponentTransfer { a, .. } => Some(a.clone()),
        _ => None,
    });
    match alpha {
        Some(typecore_draw::Transfer::Linear { slope, intercept }) => {
            assert!(
                (slope * 255.0 - 25.0).abs() < 1.5 && intercept.abs() < 1e-9,
                "{slope}"
            );
        }
        other => panic!("{other:?}"),
    }
    let opaque = draw(
        &s,
        Some(&ShapeSpec {
            material: a::PresetMaterialType::Matte,
            ..sp.clone()
        }),
        &grey(),
        120.0,
        80.0,
    );
    assert!(opaque.face_clip.is_none());
}

/// The face of a #808080 2 in square in `material` under `rig` seen from
/// (`lat`, `lon`), with an extrusion of `depth` px: its colour as it shows
/// over a white page.
fn square_face(
    material: &a::PresetMaterialType,
    rig: &a::LightRigType,
    (lat, lon): (f64, f64),
    depth: f64,
) -> [f64; 3] {
    let mut s = scene_of(
        a::PresetCameraType::OrthographicFront,
        rig.clone(),
        a::LightRigDirection::T,
    );
    s.rotation = Some(Rotation { lat, lon, rev: 0.0 });
    let sp = ShapeSpec {
        material: material.clone(),
        extrusion: depth,
        ..ShapeSpec::default()
    };
    let out = draw(&s, Some(&sp), &grey(), 2.0 * INCH, 2.0 * INCH);
    let lit = out.face_shade.expect("a shade").apply(rgb(0x80_8080));
    [lit.rgb.r, lit.rgb.g, lit.rgb.b]
        .map(|c| f64::from(c).mul_add(lit.alpha, 255.0 * (1.0 - lit.alpha)))
}

#[test]
fn a_face_with_nothing_behind_it_takes_powerpoints_colour() {
    // PowerPoint 16.114 lit a #808080 square of no depth otherwise than
    // any depth for these materials (documents `zdepth` and `zdepth2`, shown
    // over white): powder straight on 180 against 246, translucentPowder
    // from (0, 60) 160 at 89 / 255 against 189, metal from (60, 0) 198
    // against 241, softEdge from (0, 60) 133 against 140, legacyMetal from
    // (-45, 0) 209 against 167; matte 133 alike.
    let six = 6.0 * PT;
    let three = a::LightRigType::ThreePt;
    let tp = |c: f64| c.mul_add(89.0 / 255.0, 255.0 * (1.0 - 89.0 / 255.0));
    for (material, view, flat, deep) in [
        (a::PresetMaterialType::Powder, (0.0, 0.0), 180.0, 246.0),
        (
            a::PresetMaterialType::TranslucentPowder,
            (0.0, 60.0),
            tp(160.0),
            tp(189.0),
        ),
        (a::PresetMaterialType::Metal, (60.0, 0.0), 198.0, 241.0),
        (a::PresetMaterialType::SoftEdge, (0.0, 60.0), 133.0, 140.0),
        (
            a::PresetMaterialType::LegacyMetal,
            (-45.0, 0.0),
            209.0,
            167.0,
        ),
        (a::PresetMaterialType::Matte, (20.0, 30.0), 133.0, 133.0),
    ] {
        let got = square_face(&material, &three, view, 0.0)[0];
        assert!(
            (got - flat).abs() < 6.0,
            "{material:?} no depth: {got} for {flat}"
        );
        // The extruded face keeps the depth's row, within its own fit.
        let got = square_face(&material, &three, view, six)[0];
        assert!(
            (got - deep).abs() < 6.0,
            "{material:?} 6 pt: {got} for {deep}"
        );
    }
}

#[test]
fn a_translucent_back_face_shows_the_slide_through_it() {
    // A `clear` square seen from behind under `threePt` (document `tback`):
    // its picture's opacity follows the face's own law, 25 / 255 straight
    // from behind and 107 / 255 from `lon` 130, `translucentPowder` 178
    // and 114, so the page shows through the back face as it does
    // through the front.
    for (material, lon, want) in [
        (a::PresetMaterialType::Clear, 180.0, 25.0),
        (a::PresetMaterialType::Clear, 130.0, 107.0),
        (a::PresetMaterialType::TranslucentPowder, 180.0, 178.0),
        (a::PresetMaterialType::TranslucentPowder, 130.0, 114.0),
    ] {
        let mut s = scene_of(
            a::PresetCameraType::OrthographicFront,
            a::LightRigType::ThreePt,
            a::LightRigDirection::T,
        );
        s.rotation = Some(Rotation {
            lat: 0.0,
            lon,
            rev: 0.0,
        });
        let sp = ShapeSpec {
            material: material.clone(),
            extrusion: 6.0 * PT,
            ..ShapeSpec::default()
        };
        let out = draw(&s, Some(&sp), &blue(), 2.0 * INCH, 2.0 * INCH);
        let alpha = out.face_shade.expect("a shade").alpha * 255.0;
        assert!(
            (alpha - want).abs() < 1.5,
            "{material:?} lon {lon}: {alpha}"
        );
    }
}

#[test]
fn a_clear_back_face_under_flat_takes_powerpoints_colour_from_every_side() {
    // A #4472C4 `clear` square with a 6 pt extrusion seen from behind under
    // `flat` (document `tbackall`), over white: its back row refitted under the
    // opacity law with its glance row draws these views 1.1 levels off on
    // average where the rows read off SlideGlance 1 drew them 3.0 off.
    let seen = [
        ((0.0, 130.0), [176.0, 196.0, 230.0]),
        ((0.0, 180.0), [236.0, 240.0, 248.0]),
        ((0.0, 205.0), [226.0, 236.0, 253.0]),
        ((45.0, 180.0), [187.0, 203.0, 233.0]),
        ((-45.0, 230.0), [143.0, 171.0, 219.0]),
        ((20.0, 155.0), [210.0, 222.0, 240.0]),
    ];
    let mut off = 0.0;
    for ((lat, lon), want) in seen {
        let mut s = scene_of(
            a::PresetCameraType::OrthographicFront,
            a::LightRigType::Flat,
            a::LightRigDirection::T,
        );
        s.rotation = Some(Rotation { lat, lon, rev: 0.0 });
        let sp = ShapeSpec {
            material: a::PresetMaterialType::Clear,
            extrusion: 6.0 * PT,
            ..ShapeSpec::default()
        };
        let out = draw(&s, Some(&sp), &blue(), 2.0 * INCH, 2.0 * INCH);
        let lit = out.face_shade.expect("a shade").apply(rgb(0x44_72C4));
        let shown = [lit.rgb.r, lit.rgb.g, lit.rgb.b]
            .map(|c| f64::from(c).mul_add(lit.alpha, 255.0 * (1.0 - lit.alpha)));
        off += shown
            .iter()
            .zip(want)
            .map(|(g, w)| (g - w).abs())
            .sum::<f64>()
            / 3.0;
    }
    let mean = off / seen.len() as f64;
    assert!(mean < 2.0, "{mean}");
}

/// The box of the solid a grey 2 in square is raised to.
fn square_solid(scene: &SceneSpec, shape: &ShapeSpec) -> Rect {
    let size = (2.0 * INCH, 2.0 * INCH);
    let path = rect(size.0, size.1);
    let items = composed(scene, shape, (&grey(), None), &path, size);
    let solid = solid_in(&items).expect("a solid");
    solid.bounds().expect("planes")
}

#[test]
fn a_bevel_alone_seen_turned_draws_no_side() {
    // A matte 2 in square with a 20 pt bevel and no extrusion seen from
    // (0, 45) (probe document `tbevdepth`): PowerPoint drew no side. Its top
    // bevel rises from the outline 20 pt behind the face, which reaches
    // 18.9 px past the flat face's right edge (PowerPoint 19), to the face,
    // and its left edge is where the circle profile bulges, 10 px inside
    // the flat face's (PowerPoint 11), where sides as deep as the bevel
    // drew the solid out to the flat face's edge.
    let mut s = scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    s.rotation = Some(Rotation {
        lat: 0.0,
        lon: 45.0,
        rev: 0.0,
    });
    let sp = ShapeSpec {
        material: a::PresetMaterialType::Matte,
        bevel_top: Some(BevelSpec {
            preset: a::BevelPresetType::Circle,
            width: 20.0 * PT,
            height: 20.0 * PT,
        }),
        ..ShapeSpec::default()
    };
    let solid = square_solid(&s, &sp);
    // The flat face spans the centre plus or minus 96 cos 45 px.
    let half = 96.0 * libm::cos(45f64.to_radians());
    let (flat_left, flat_right) = (96.0 - half, 96.0 + half);
    let right = solid.x + solid.width - flat_right;
    assert!((right - 18.9).abs() < 1.5, "{right}");
    let left = solid.x - flat_left;
    assert!((left - 10.0).abs() < 2.0, "{left}");
}

#[test]
fn a_translucent_powder_back_under_flat_takes_powerpoints_colour_far_off_its_axis() {
    // A #4472C4 `translucentPowder` square with a 6 pt extrusion seen from
    // behind under `flat` (document `tbackflat`, 81 views on two fills), over
    // white: its glance row refitted on every view draws these 7.2 levels
    // off on average where the row fitted on the 25 views nearer the axis
    // drew them 11.1 off, (177, 206, 255) for (242, 244, 250) at `lat` -60.
    let seen = [
        ((-60.0, 240.0), [242.0, 244.0, 250.0]),
        ((60.0, 120.0), [241.0, 243.0, 249.0]),
        ((15.0, 120.0), [208.0, 220.0, 240.0]),
        ((0.0, 195.0), [203.0, 250.0, 255.0]),
        ((60.0, 135.0), [228.0, 234.0, 246.0]),
        ((-60.0, 180.0), [214.0, 227.0, 247.0]),
    ];
    let mut off = 0.0;
    for ((lat, lon), want) in seen {
        let mut s = scene_of(
            a::PresetCameraType::OrthographicFront,
            a::LightRigType::Flat,
            a::LightRigDirection::T,
        );
        s.rotation = Some(Rotation { lat, lon, rev: 0.0 });
        let sp = ShapeSpec {
            material: a::PresetMaterialType::TranslucentPowder,
            extrusion: 6.0 * PT,
            ..ShapeSpec::default()
        };
        let out = draw(&s, Some(&sp), &blue(), 2.0 * INCH, 2.0 * INCH);
        let lit = out.face_shade.expect("a shade").apply(rgb(0x44_72C4));
        let shown = [lit.rgb.r, lit.rgb.g, lit.rgb.b]
            .map(|c| f64::from(c).mul_add(lit.alpha, 255.0 * (1.0 - lit.alpha)));
        off += shown
            .iter()
            .zip(want)
            .map(|(g, w)| (g - w).abs())
            .sum::<f64>()
            / 3.0;
    }
    let mean = off / seen.len() as f64;
    assert!(mean < 8.0, "{mean}");
}

#[test]
fn an_oblique_camera_draws_a_bevel_in_depth() {
    // A matte 2 in square with a 20 pt bevel and no extrusion through
    // `obliqueTopLeft` (probe document `tbevcams`): PowerPoint drew the outline
    // 20 pt behind the face, sheared 5 px up and left, so its lower right
    // edge stood 4 to 5 px inside the flat square's, where the bevel lay
    // flat on the face out to the square's edge.
    let s = scene_of(
        a::PresetCameraType::ObliqueTopLeft,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    let sp = ShapeSpec {
        material: a::PresetMaterialType::Matte,
        bevel_top: Some(BevelSpec {
            preset: a::BevelPresetType::Circle,
            width: 20.0 * PT,
            height: 20.0 * PT,
        }),
        ..ShapeSpec::default()
    };
    let solid = square_solid(&s, &sp);
    assert!((solid.x + 5.0).abs() < 1.5, "{solid:?}");
    let right = solid.x + solid.width;
    assert!((right - (2.0 * INCH - 5.0)).abs() < 1.5, "{solid:?}");
}

#[test]
fn a_contour_follows_the_outline_where_it_lies_in_depth() {
    // Through `obliqueTopLeft` a bevelled shape's contour goes round the
    // outline 20 pt behind the face, sheared 5.8 px up and left as the
    // bevel's edge is: the feature document's contoured oblique shape drew
    // 2212 pixels past 64 levels from PowerPoint's with the contour on the
    // face and 589 with it there.
    let s = scene_of(
        a::PresetCameraType::ObliqueTopLeft,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    );
    let sp = ShapeSpec {
        material: a::PresetMaterialType::Matte,
        bevel_top: Some(BevelSpec {
            preset: a::BevelPresetType::Angle,
            width: 20.0 * PT,
            height: 20.0 * PT,
        }),
        contour_width: 2.0,
        ..ShapeSpec::default()
    };
    let size = (2.0 * INCH, 2.0 * INCH);
    let items = composed(&s, &sp, (&grey(), None), &rect(size.0, size.1), size);
    let stroked: Vec<_> = paths(&items)
        .into_iter()
        .filter(|p| p.fill.is_none() && p.stroke.is_some())
        .map(|p| p.path.control_bounds())
        .collect();
    assert_eq!(stroked.len(), 1, "{stroked:?}");
    assert!((stroked[0].x + 5.75).abs() < 0.1, "{:?}", stroked[0]);
}
