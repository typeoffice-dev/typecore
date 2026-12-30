//! A raised shape with a line, against PowerPoint 16.114's pictures of
//! rectangles 150 by 80 pt under `threePt` from the top, 300 pixels an inch.

use std::slice;

use super::super::slope::colour_at;
use super::*;
use crate::effects::items_bbox;
use crate::spec::line::{Compound, DashStyle, LineFill};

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

/// `line` as a file states it.
fn stated(line: Line) -> OutlineSpec {
    OutlineSpec {
        width: line.width,
        fill: LineFill::Solid(line.colour),
        dash: DashStyle::Solid,
        custom_dash: None,
        cap: None,
        join: None,
        miter_limit: Some(line.miter_limit),
        compound: Compound::Single,
        inset: false,
        head: None,
        tail: None,
    }
}

/// The sides of the turned rectangle as deep as [`deep`] of `colour`, with `line`.
fn turned_sides(colour: Option<ResolvedColor>, line: Option<Line>) -> Vec<(Seen, ResolvedColor)> {
    let line = line.map(stated);
    let paint = (&blue(), line.as_ref());
    let items = composed(&turned(), &deep(colour), paint, &rect(W, H), (W, H));
    sides(seen(solid_in(&items).expect("a solid"), rgb(0x44_72C4)))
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
fn a_half_clear_line_shows_the_fill_up_to_a_point_past_the_edge() {
    // Black, half clear, 12 pt on white: PowerPoint drew it half opaque for 20.8 pixels from its
    // outer side, over the fill to 50, and the fill from there.
    let black = ResolvedColor::new(Rgb::new(0, 0, 0), 0.5);
    let white = FillSpec::Solid(rgb(0xFF_FFFF));
    let stated = stated(line(12.0, black));
    let paint = (&white, Some(&stated));
    let items = composed(&three_pt(), &bevelled(15.0), paint, &rect(W, H), (W, H));
    let [Item::Warp(warp)] = &items[..] else {
        panic!("one drawing over its solid: {items:?}");
    };
    let [fill, line] = &warp.source().items[..] else {
        panic!("the fill and the line over it: {:?}", warp.source().items);
    };
    let fill = items_bbox(slice::from_ref(fill)).expect("a fill");
    let past = 8.0 - 20.8 * DOT;
    for got in [-fill.x, -fill.y, fill.right() - W, fill.bottom() - H] {
        assert!((got - past).abs() < DOT / 10.0, "{got} for {past}");
    }
    let line = paths(slice::from_ref(line));
    let stroke = line[0].stroke.as_ref().expect("a line");
    assert!((stroke.width() - 50.0 * DOT).abs() < 1e-9);
    let Paint::Solid(colour) = stroke.paint else {
        panic!("one colour: {:?}", stroke.paint);
    };
    assert!((colour.alpha - 0.5).abs() < 1e-9);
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
    let plain = turned_sides(None, None);
    let lined = turned_sides(None, Some(green(6.0)));
    for (sides, want) in [(plain, 0x08_0E18), (lined, 0x0D_1408)] {
        assert_eq!(sides.len(), 1, "{sides:?}");
        assert!(near(sides[0].1, want, 4), "{sides:?}");
    }
}

#[test]
fn a_clear_line_shows_the_far_side_lit_from_outside() {
    let orange = Some(rgb(0xED_7D31));
    let opaque = turned_sides(orange, Some(green(6.0)));
    assert_eq!(opaque.len(), 1, "an opaque line hides it: {opaque:?}");
    let clear = Line {
        colour: ResolvedColor::new(rgb(0x70_AD47).rgb, 0.5),
        ..green(6.0)
    };
    // The sides above and below stand edge on and are not drawn.
    let sides = turned_sides(orange, Some(clear));
    assert_eq!(sides.len(), 2, "{sides:?}");
    for want in [0x8A_491C, 0x1C_0E06] {
        assert!(
            sides
                .iter()
                .any(|(side, c)| side.beneath && near(*c, want, 6)),
            "{sides:?}"
        );
    }
}

#[test]
fn a_contour_follows_the_line_s_outer_side() {
    let shape = ShapeSpec {
        contour_width: 3.0 * PT,
        ..ShapeSpec::default()
    };
    let line = stated(green(6.0));
    let items = composed(
        &three_pt(),
        &shape,
        (&blue(), Some(&line)),
        &rect(W, H),
        (W, H),
    );
    let solid = solid_in(&items).and_then(Raised::bounds).expect("a solid");
    // Half the line past the edge, and half the contour past that.
    let past = 4.0 + 2.0;
    for (got, want) in [
        (solid.x, -past),
        (solid.y, -past),
        (solid.right(), W + past),
        (solid.bottom(), H + past),
    ] {
        assert!((got - want).abs() < 1e-6, "{got} for {want}");
    }
}
