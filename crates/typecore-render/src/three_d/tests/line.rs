//! A raised shape with a line, against PowerPoint 16.114's pictures of
//! rectangles 150 by 80 pt under `threePt` from the top, 300 pixels an inch.

use super::super::slope::colour_at;
use super::*;

/// One pixel of the pictures, in px.
const DOT: f64 = 96.0 / 300.0;
const W: f64 = 200.0;
const H: f64 = 320.0 / 3.0;

fn green(points: f64) -> Line {
    line(points, rgb(0x70_AD47))
}

fn line(points: f64, colour: ResolvedColor) -> Line {
    Line {
        width: points * PT,
        outside: points * PT / 2.0,
        colour,
        miter_limit: 8.0,
        filled: true,
    }
}

fn three_pt() -> SceneSpec {
    scene_of(
        a::PresetCameraType::OrthographicFront,
        a::LightRigType::ThreePt,
        a::LightRigDirection::T,
    )
}

fn turned() -> SceneSpec {
    SceneSpec {
        rotation: Some(Rotation {
            lat: 0.0,
            lon: 45.0,
            rev: 0.0,
        }),
        ..three_pt()
    }
}

fn bevelled(points: f64) -> ShapeSpec {
    ShapeSpec {
        bevel_top: Some(bevel(a::BevelPresetType::Circle, points)),
        ..ShapeSpec::default()
    }
}

fn deep(colour: Option<ResolvedColor>) -> ShapeSpec {
    ShapeSpec {
        extrusion: 30.0 * PT,
        extrusion_color: colour,
        ..ShapeSpec::default()
    }
}

/// The colour of the first strip (the top edge's) `dots` pictures' pixels
/// from the solid's edge.
fn top_at(scene: &Scene, dots: f64) -> ResolvedColor {
    for strip in paths(&scene.over) {
        let Some(Paint::Linear(g)) = strip.fill.as_ref().map(|f| &f.paint) else {
            continue;
        };
        let ends: Vec<f64> = points(&strip.path).iter().map(|p| p.1).collect();
        let deep = ends.iter().copied().fold(f64::MIN, f64::max);
        let edge = g.start.y + dots * DOT;
        if edge > deep {
            continue;
        }
        let at = (edge - g.start.y) / (g.end.y - g.start.y);
        return colour_at(&g.stops, at);
    }
    panic!("no strip reaches {dots}");
}

/// The box around the points of `path`.
fn extent(path: &Path) -> (f64, f64, f64, f64) {
    points(path).iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(x0, y0, x1, y1), p| (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1)),
    )
}

#[test]
fn the_bevel_starts_at_the_line_s_outer_side_and_lights_the_line() {
    // A 12 pt line under a bevel as wide as half the solid: green for 50
    // pixels from the outer side, the fill from there.
    let shape = ShapeSpec {
        bevel_top: Some(BevelSpec {
            preset: a::BevelPresetType::Circle,
            width: 60.0 * PT,
            height: 15.0 * PT,
        }),
        ..ShapeSpec::default()
    };
    let path = rect(W, H);
    let out = draw_lined(
        &three_pt(),
        Some(&shape),
        (&blue(), Some(green(12.0))),
        &path,
        (W, H),
    );
    let strips = paths(&out.over);
    let (x0, y0, x1, y1) = extent(&strips[0].path);
    assert!(
        (x0 + 8.0).abs() < 1e-6 && (y0 + 8.0).abs() < 1e-6,
        "{x0} {y0}"
    );
    assert!((x1 - W - 8.0).abs() < 1e-6, "{x1}");
    assert!((y1 - H / 2.0).abs() < 1e-6, "half the solid: {y1}");
    for (dots, want) in [
        (26.5, 0xAE_F082),
        (40.5, 0xB9_FB8D),
        (54.5, 0x85_B6FF),
        (96.5, 0x6F_A1FA),
        (152.5, 0x5B_8DE4),
    ] {
        let got = top_at(&out, dots);
        assert!(near(got, want, 5), "{dots}: {got:?}");
    }
}

#[test]
fn a_bevel_wider_than_the_shape_ends_at_its_ridge() {
    // The same bevel without a line meets the one opposite at two thirds of
    // its width, still sloping there.
    let shape = ShapeSpec {
        bevel_top: Some(BevelSpec {
            preset: a::BevelPresetType::Circle,
            width: 60.0 * PT,
            height: 15.0 * PT,
        }),
        ..ShapeSpec::default()
    };
    let path = rect(W, H);
    let out = draw_lined(&three_pt(), Some(&shape), (&blue(), None), &path, (W, H));
    for (dots, want) in [
        (16.5, 0x69_9BF3),
        (40.5, 0x89_BAFF),
        (100.5, 0x6C_9EF7),
        (160.5, 0x59_8BE2),
    ] {
        let got = top_at(&out, dots);
        assert!(near(got, want, 5), "{dots}: {got:?}");
    }
}

#[test]
fn a_bevel_narrower_than_the_line_is_the_line_alone() {
    let path = rect(W, H);
    let out = draw_lined(
        &three_pt(),
        Some(&bevelled(3.0)),
        (&blue(), Some(green(12.0))),
        &path,
        (W, H),
    );
    for stops in stop_sets(&out) {
        for c in stops {
            assert!(c.rgb.g > c.rgb.b, "{c:?}");
        }
    }
}

#[test]
fn a_half_clear_line_is_clear_up_to_a_point_from_the_edge() {
    // Black, half clear, 12 pt on white: half opaque for 20.8 pixels from
    // the outer side, the line over the fill to 50, the fill from there.
    let path = rect(W, H);
    let black = ResolvedColor::new(Rgb::new(0, 0, 0), 0.5);
    let white = FillSpec::Solid(rgb(0xFF_FFFF));
    let out = draw_lined(
        &three_pt(),
        Some(&bevelled(15.0)),
        (&white, Some(line(12.0, black))),
        &path,
        (W, H),
    );
    assert!((top_at(&out, 10.0).alpha - 0.5).abs() < 1e-9);
    assert!((top_at(&out, 19.0).alpha - 0.5).abs() < 1e-9);
    for (dots, want) in [(25.5, 0x9B_9B9B), (38.5, 0xC8_C8C8), (48.5, 0xB4_B4B4)] {
        let got = top_at(&out, dots);
        assert!((got.alpha - 1.0).abs() < 1e-9, "{dots}: {got:?}");
        assert!(near(got, want, 14), "{dots}: {got:?}");
    }
    assert!(near(top_at(&out, 55.0), 0xFF_FFFF, 2));
    // The clear part lies over the page, not over the flat face, and no
    // side shows through it: seen from the front they stand edge on.
    assert!(out.face_clip.is_some());
    assert!(paths(&out.behind).is_empty());
    // The seam of the part next to it is in that part's own colour.
    let strips = paths(&out.over);
    let Some(Paint::Linear(seam)) = strips[1].stroke.as_ref().map(|s| &s.paint) else {
        panic!("an opaque part closes its seams");
    };
    assert!(seam.stops.as_slice().iter().all(|s| s.color.alpha >= 1.0));
}

#[test]
fn a_shape_without_a_fill_is_a_ring_bevelled_at_both_edges() {
    let path = rect(W, H);
    let open = Line {
        filled: false,
        ..green(6.0)
    };
    let out = draw_lined(
        &three_pt(),
        Some(&bevelled(15.0)),
        (&FillSpec::None, Some(open)),
        &path,
        (W, H),
    );
    let strips = paths(&out.over);
    assert_eq!(strips.len(), 8, "four outside, four around the opening");
    let boxes: Vec<_> = strips.iter().map(|s| extent(&s.path)).collect();
    assert!(
        boxes.iter().all(|b| b.1 < 4.0 + 1e-6
            || b.3 > H - 4.0 - 1e-6
            || b.0 < 4.0 + 1e-6
            || b.2 > W - 4.0 - 1e-6),
        "no strip lies in the opening: {boxes:?}"
    );
    // Each edge's bevel takes half the line.
    assert!((boxes[0].1 + 4.0).abs() < 1e-6 && boxes[0].3.abs() < 1e-6);
}

#[test]
fn a_hole_s_bevel_runs_into_the_solid() {
    // PowerPoint drew the ring of `donut` with its inner edge bevelled on
    // the ring, not in the hole.
    let mut b = PathBuilder::new();
    for (from, to) in [(0.0, 100.0), (30.0, 70.0)] {
        b.move_to(from, from)
            .line_to(to, from)
            .line_to(to, to)
            .line_to(from, to)
            .close();
    }
    let ring = b.finish().expect("a path");
    let out = draw_over(
        &three_pt(),
        Some(&bevelled(6.0)),
        &blue(),
        &ring,
        (100.0, 100.0),
    );
    let strips = paths(&out.over);
    assert_eq!(strips.len(), 8);
    let round_the_hole: Vec<_> = strips[4..].iter().map(|s| extent(&s.path)).collect();
    assert!(
        round_the_hole
            .iter()
            .any(|(_, y0, _, y1)| (y0 - 22.0).abs() < 1e-6 && (y1 - 30.0).abs() < 1e-6),
        "one lies above the hole: {round_the_hole:?}"
    );
}

#[test]
fn an_extrusion_takes_the_line_s_colour_where_it_states_none() {
    let path = rect(W, H);
    let side = |line: Option<Line>| {
        let out = draw_lined(&turned(), Some(&deep(None)), (&blue(), line), &path, (W, H));
        fills(&out.behind)
    };
    let (plain, lined) = (side(None), side(Some(green(6.0))));
    assert!(plain.iter().any(|c| near(*c, 0x08_0E18, 4)), "{plain:?}");
    assert!(lined.iter().any(|c| near(*c, 0x0D_1408, 4)), "{lined:?}");
}

#[test]
fn a_clear_line_shows_the_far_side_lit_from_outside() {
    let path = rect(W, H);
    let orange = Some(rgb(0xED_7D31));
    let sides = |line: Line| {
        let out = draw_lined(
            &turned(),
            Some(&deep(orange)),
            (&blue(), Some(line)),
            &path,
            (W, H),
        );
        out.behind
    };
    let opaque = fills(&sides(green(6.0)));
    assert_eq!(opaque.len(), 1, "an opaque line hides it");
    let clear = Line {
        colour: ResolvedColor::new(rgb(0x70_AD47).rgb, 0.5),
        ..green(6.0)
    };
    let behind = sides(clear);
    // Cut to the front, through which alone it is seen; the sides above and
    // below stand edge on and are not drawn.
    let Some(Item::Group(far)) = behind.first() else {
        panic!("the far side is cut to the front: {behind:?}");
    };
    assert!(far.clip.is_some());
    assert_eq!(far.items.len(), 1);
    let seen = fills(&behind);
    assert!(seen.iter().any(|c| near(*c, 0x8A_491C, 6)), "{seen:?}");
    assert!(seen.iter().any(|c| near(*c, 0x1C_0E06, 4)), "{seen:?}");
}

#[test]
fn a_contour_follows_the_line_s_outer_side() {
    let path = rect(W, H);
    let shape = ShapeSpec {
        contour_width: 3.0 * PT,
        ..ShapeSpec::default()
    };
    let out = draw_lined(
        &three_pt(),
        Some(&shape),
        (&blue(), Some(green(6.0))),
        &path,
        (W, H),
    );
    let (x0, y0, x1, y1) = extent(&paths(&out.over)[0].path);
    for (got, want) in [(x0, -4.0), (y0, -4.0), (x1, W + 4.0), (y1, H + 4.0)] {
        assert!((got - want).abs() < 1e-6, "{got} for {want}");
    }
}
