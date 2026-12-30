//! The light against the colours PowerPoint 16.114 for Mac drew in its pictures of
//! `testing/powerpoint-probes/chart-3d`.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Item, Paint};
use typecore_model::chart::{BarShape, ChartGrouping, ChartType, ChartView3d};

use super::Light;
use crate::chart::rig::{Rig, chart_data, series};
use crate::chart::solid::faces::{Facing, box_faces, faces_viewer};
use crate::chart::solid::shapes::solid;
use crate::chart::solid::space::tests::turned;
use crate::chart::solid::space::{Space, View};
use crate::spec::FillSpec;

/// A box of 100 by 100 by 100 seen under `view`.
fn cube(view: &View) -> Space {
    let solid = ([0.0; 3], [100.0; 3]);
    Space::fit(
        view,
        (0.0, 0.0, 815.0, 396.0),
        (100.0, 100.0, 100.0),
        solid,
        0.0,
    )
}

/// A view of a box of one colour and what the faces it shows are drawn in, RRGGBB.
type Lit<'a> = (View, ResolvedColor, &'a [(Facing, u32)]);

/// The faces PowerPoint 16.114 drew of C80064 columns from every side (`light` slides 1 to 28)
/// and of E04040 ones (`view` slides 1, 2, 5 and 6), each within 1 level: a turned box shows its
/// front or its back lit as a front and either side lit as a right one, right-angle axes leave
/// the left side in the ambient light alone, and a front seen straight on, from below or, under
/// right-angle axes, from its left shines.
#[test]
fn a_box_is_lit_from_the_side_it_is_seen_from() {
    use Facing::{Back, Bottom, Front, Left, Right, Top};
    let fuchsia = ResolvedColor::opaque(Rgb::new(0xC8, 0x00, 0x64));
    let red = ResolvedColor::opaque(Rgb::new(0xE0, 0x40, 0x40));
    let oblique = |rot_x, rot_y| View {
        right_angle: true,
        ..turned(rot_x, rot_y)
    };
    let (front, side, top, bottom) = (0xC90064, 0x800040, 0x97004C, 0x500028);
    let cases: [Lit<'_>; 17] = [
        (turned(0.0, 0.0), fuchsia, &[(Front, 0xD30A6E)]),
        (turned(0.0, 60.0), fuchsia, &[(Front, front), (Right, side)]),
        (turned(0.0, 120.0), fuchsia, &[(Back, front), (Right, side)]),
        (turned(0.0, 180.0), fuchsia, &[(Back, 0xD30A6E)]),
        (turned(0.0, 240.0), fuchsia, &[(Back, front), (Left, side)]),
        (turned(0.0, 300.0), fuchsia, &[(Front, front), (Left, side)]),
        (turned(20.0, 200.0), fuchsia, &[(Back, front), (Top, top)]),
        (turned(-60.0, 20.0), fuchsia, &[(Front, 0xCE0569)]),
        (
            turned(-30.0, 20.0),
            fuchsia,
            &[(Front, 0xD30A6E), (Bottom, bottom)],
        ),
        (
            turned(-10.0, 20.0),
            fuchsia,
            &[(Front, 0xCD0468), (Right, side)],
        ),
        (
            oblique(0.0, 30.0),
            fuchsia,
            &[(Front, front), (Right, side)],
        ),
        (
            oblique(0.0, 210.0),
            fuchsia,
            &[(Front, 0xDB1276), (Left, bottom)],
        ),
        (
            oblique(0.0, 300.0),
            fuchsia,
            &[(Front, 0xD50C70), (Left, bottom)],
        ),
        (
            oblique(15.0, 20.0),
            red,
            &[(Front, 0xE14040), (Top, 0xAB3030)],
        ),
        (oblique(0.0, 0.0), red, &[(Front, 0xEB4A4A)]),
        (
            oblique(15.0, 340.0),
            red,
            &[(Front, 0xE54444), (Left, 0x581818)],
        ),
        (
            oblique(-20.0, 20.0),
            red,
            &[(Front, 0xE84747), (Bottom, 0x581818)],
        ),
    ];
    for (view, color, faces) in cases {
        let space = cube(&view);
        let light = Light::of_box(&space);
        for (facing, corners) in box_faces([0.0; 3], [100.0; 3]) {
            let Some((_, want)) = faces.iter().find(|(f, _)| *f == facing) else {
                continue;
            };
            assert!(faces_viewer(&space, &corners), "{view:?} {facing:?}");
            let drawn = light.fill(&space, &corners, facing.normal(), color);
            let FillSpec::Solid(drawn) = drawn else {
                panic!("{view:?} {facing:?}: {drawn:?}");
            };
            let [_, r, g, b] = want.to_be_bytes();
            assert!(
                [drawn.rgb.r, drawn.rgb.g, drawn.rgb.b]
                    .iter()
                    .zip([r, g, b])
                    .all(|(a, b)| a.abs_diff(b) <= 1),
                "{view:?} {facing:?}: {drawn:?}, not {want:06X}"
            );
        }
    }
}

/// `light` slides 29 and 31: seen from near, the front of a column gets lighter toward its upper
/// right, evenly, and is edged in that same run, so no line of the background shows between it
/// and the next face.
#[test]
fn a_front_seen_from_near_lightens_toward_its_upper_right() {
    let near = View {
        perspective: 100.0,
        ..turned(0.0, 0.0)
    };
    let space = cube(&near);
    let light = Light::of_box(&space);
    let color = ResolvedColor::opaque(Rgb::new(0xC8, 0x00, 0x64));
    let [(facing, corners), ..] = box_faces([0.0; 3], [100.0; 3]);
    assert_eq!(facing, Facing::Front);
    let FillSpec::Gradient(run) = light.fill(&space, &corners, facing.normal(), color) else {
        panic!("one colour");
    };
    assert!((290.0..340.0).contains(&run.angle), "{}", run.angle);
    // The first series' green is the white the light adds.
    let whites: Vec<(f64, u8)> = run
        .stops
        .iter()
        .map(|s| (s.position, s.color.rgb.g))
        .collect();
    // The even run falls below none at the lower left, so it stays at none as far as that.
    let [foot, from, middle, to] = whites[..] else {
        panic!("{whites:?}");
    };
    assert_eq!((foot.1, from.1), (0, 0), "{whites:?}");
    assert!(to.1 >= 20, "{whites:?}");
    assert!((middle.0 - f64::midpoint(from.0, to.0)).abs() < 1e-9);
    assert!(
        middle.1.abs_diff(u8::midpoint(from.1, to.1)) <= 1,
        "{whites:?}"
    );

    let mut c = chart_data(ChartType::Bar, vec![series(&[18.0, 30.0], "C80064")]);
    c.three_d = true;
    c.grouping = Some(ChartGrouping::Clustered);
    c.view_3d = Some(ChartView3d {
        perspective: Some(100),
        right_angle_axes: Some(false),
        ..ChartView3d::default()
    });
    let mut runs = 0;
    for item in Rig::default().draw(&c, 864.0, 444.0) {
        let Item::Path(path) = item else { continue };
        let Some(fill) = path.fill.filter(|f| matches!(f.paint, Paint::Linear(_))) else {
            continue;
        };
        runs += 1;
        assert_eq!(path.stroke.map(|s| s.paint), Some(fill.paint));
    }
    assert_eq!(runs, 2, "the fronts of the two columns");
}

/// `bars` slide 11: the light puts a cylinder's brightest side about 22 degrees right of its
/// front and leaves the side turned from it in the ambient light alone (0.4, 89 of 224;
/// PowerPoint drew 88).
#[test]
fn a_cylinder_is_brightest_right_of_its_front() {
    let light = Light::of_box(&cube(&turned(15.0, 20.0)));
    let red = ResolvedColor::opaque(Rgb::new(224, 64, 64));
    let faces = solid(
        BarShape::Cylinder,
        [-1.0, 0.0, -1.0],
        [1.0, 1.0, 1.0],
        (0.0, 1.0),
    );
    let sides: Vec<(f64, u8)> = faces
        .iter()
        .filter(|(n, _)| n[1].abs() < 1e-9)
        .map(|(n, _)| {
            (
                libm::atan2(n[0], -n[2]).to_degrees(),
                light.lit(*n, &[], red).rgb.r,
            )
        })
        .collect();
    let brightest = sides
        .iter()
        .max_by_key(|(_, r)| *r)
        .map(|(a, _)| *a)
        .unwrap_or(f64::NAN);
    assert!((brightest - 22.0).abs() < 8.0, "{brightest}");
    let darkest = sides.iter().map(|(_, r)| *r).min().unwrap_or(0);
    assert_eq!(darkest, 89);
}
