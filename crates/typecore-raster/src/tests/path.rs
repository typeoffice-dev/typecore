//! Paths and glyph runs: fills, rules, strokes, order and edges.

use typecore_draw::{
    Dash, EdgeMode, FaceId, FaceRef, Glyph, GlyphRun, LineCap, PathBuilder, Point, Stroke,
};

use super::*;

#[test]
fn a_filled_rectangle_paints_its_pixels_and_no_others() {
    let raster = drawn(&list(vec![filled(rect(10.0, 5.0, 10.0, 5.0), "FF0000")]));
    assert_eq!(px(&raster, 10, 5), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 19, 9), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 20, 5), [0; 4]);
    assert_eq!(px(&raster, 9, 5), [0; 4]);
    assert_eq!(px(&raster, 10, 10), [0; 4]);
}

/// A 20 by 20 square with a 10 by 10 square inside it, both clockwise.
fn ring(rule: FillRule) -> Item {
    let mut b = PathBuilder::new();
    b.move_to(0.0, 0.0)
        .line_to(20.0, 0.0)
        .line_to(20.0, 20.0)
        .line_to(0.0, 20.0)
        .close()
        .move_to(5.0, 5.0)
        .line_to(15.0, 5.0)
        .line_to(15.0, 15.0)
        .line_to(5.0, 15.0)
        .close();
    Item::Path(PathItem::filled(
        b.finish().expect("a path"),
        Fill {
            paint: Paint::Solid(color("000000", 1.0)),
            rule,
        },
    ))
}

#[test]
fn the_even_odd_rule_leaves_the_inner_square_empty() {
    let even_odd = drawn(&list(vec![ring(FillRule::EvenOdd)]));
    assert_eq!(px(&even_odd, 10, 10)[3], 0);
    assert_eq!(px(&even_odd, 2, 2)[3], 255);
    let non_zero = drawn(&list(vec![ring(FillRule::NonZero)]));
    assert_eq!(px(&non_zero, 10, 10)[3], 255);
}

#[test]
fn a_stroke_covers_half_its_width_each_side_of_the_outline() {
    let stroke = Stroke::new(Paint::Solid(color("0000FF", 1.0)), 4.0).expect("a stroke");
    let raster = drawn(&list(vec![Item::Path(PathItem::stroked(
        rect(10.0, 5.0, 20.0, 10.0),
        stroke,
    ))]));
    assert_eq!(px(&raster, 8, 10), [0, 0, 255, 255]);
    assert_eq!(px(&raster, 11, 10), [0, 0, 255, 255]);
    assert_eq!(px(&raster, 7, 10), [0; 4]);
    assert_eq!(px(&raster, 15, 10), [0; 4], "the inside is unfilled");
}

#[test]
fn a_dash_leaves_gaps_along_the_stroke() {
    let mut stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), 2.0).expect("a stroke");
    // An odd list repeats: dash 4, gap 4.
    stroke.dash = Some(Dash::new(vec![4.0], 0.0).expect("a dash"));
    let mut b = PathBuilder::new();
    b.move_to(0.0, 10.0).line_to(40.0, 10.0);
    let raster = drawn(&list(vec![Item::Path(PathItem::stroked(
        b.finish().expect("a line"),
        stroke,
    ))]));
    assert_eq!(px(&raster, 1, 10)[3], 255);
    assert_eq!(px(&raster, 5, 10)[3], 0);
    assert_eq!(px(&raster, 9, 10)[3], 255);
}

/// A dash of no length under round caps is a dot as wide as the stroke, at each of its places
/// along the outline.
#[test]
fn round_caps_draw_a_dash_of_no_length_as_a_dot() {
    let mut stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), 4.0).expect("a stroke");
    stroke.cap = LineCap::Round;
    stroke.dash = Some(Dash::new(vec![0.0, 10.0], 0.0).expect("a dash"));
    let raster = drawn(&list(vec![Item::Path(PathItem::stroked(
        rect(5.0, 5.0, 30.0, 10.0),
        stroke,
    ))]));
    for x in [5, 15, 25, 35] {
        assert_eq!(px(&raster, x, 5)[3], 255, "the dot at {x}, 5");
        assert_eq!(px(&raster, x, 15)[3], 255, "the dot at {x}, 15");
    }
    for (x, y) in [(10, 5), (30, 5), (35, 10), (20, 15), (5, 10)] {
        assert_eq!(px(&raster, x, y)[3], 0, "the gap at {x}, {y}");
    }
}

#[test]
fn a_stroke_drawn_first_is_covered_by_the_fill_inside() {
    let item = |stroke_first| {
        Item::Path(PathItem {
            stroke: Some(Stroke::new(Paint::Solid(color("0000FF", 1.0)), 4.0).expect("a stroke")),
            stroke_first,
            ..PathItem::filled(rect(10.0, 5.0, 20.0, 10.0), solid("FF0000"))
        })
    };
    // One pixel inside the outline: the stroke's inner half.
    assert_eq!(
        px(&drawn(&list(vec![item(false)])), 11, 10),
        [0, 0, 255, 255]
    );
    assert_eq!(
        px(&drawn(&list(vec![item(true)])), 11, 10),
        [255, 0, 0, 255]
    );
}

#[test]
fn a_crisp_edge_paints_a_pixel_whole_or_not_at_all() {
    let half_pixel = |edges| {
        Item::Path(PathItem {
            edges,
            ..PathItem::filled(rect(10.5, 5.0, 10.0, 5.0), solid("000000"))
        })
    };
    let smooth = drawn(&list(vec![half_pixel(EdgeMode::Smooth)]));
    let partial = px(&smooth, 10, 6)[3];
    assert!(partial > 0 && partial < 255, "{partial}");
    let crisp = drawn(&list(vec![half_pixel(EdgeMode::Crisp)]));
    for x in 8..23 {
        let a = px(&crisp, x, 6)[3];
        assert!(a == 0 || a == 255, "x {x}: {a}");
    }
}

pub(super) fn run(face: FaceId, text: &str, glyph_ids: &[u16]) -> Item {
    let glyphs = glyph_ids
        .iter()
        .enumerate()
        .map(|(i, &id)| Glyph {
            id,
            cluster: i,
            x: i as f64 * 12.0,
            y: 0.0,
            advance: 12.0,
            rotate: 0.0,
        })
        .collect();
    let mut run =
        GlyphRun::new(face, 16.0, Point::new(4.0, 16.0), text.to_owned(), glyphs).expect("a run");
    run.fill = Some(solid("000000"));
    Item::Glyphs(run)
}

#[test]
fn a_glyph_run_is_drawn_as_its_outlines_from_the_face_given() {
    let faces = faces();
    let mut l = list(Vec::new());
    let id = l
        .add_face(FaceRef {
            family: "DejaVu Sans".to_owned(),
            weight: 400,
            italic: false,
        })
        .expect("a face");
    let ids: Vec<u16> = "HI"
        .chars()
        .map(|c| faces[0].glyph_index(c).map_or(0, |g| g.0))
        .collect();
    l.items = vec![run(id, "HI", &ids)];
    let raster = render(&l, &faces, 1.0).expect("drawn");
    let inked = raster
        .premultiplied()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 0)
        .count();
    assert!(inked > 40, "{inked} pixels inked");
    // The H's left stem at its baseline's start, nothing above the cap.
    assert_eq!(px(&raster, 6, 12)[3], 255);
    assert_eq!(px(&raster, 6, 1)[3], 0);
    assert!(matches!(render(&l, &[], 1.0), Err(RasterError::NoFace(0))));
}

#[test]
fn crisp_cells_cut_through_a_pixels_corner_paint_by_the_pixels_centre() {
    // A column of one-unit cells at 4/3 px a unit: the column runs from
    // 21.33 to 22.67 px, so each of its pixels is two-thirds covered across
    // and, at a cell's seam, two-thirds down. Every pixel's centre is inside
    // a cell, so every pixel of the column is painted.
    let cells: Vec<Item> = (0..8)
        .map(|i| {
            Item::Path(PathItem {
                edges: EdgeMode::Crisp,
                ..PathItem::filled(rect(16.0, f64::from(i), 1.0, 1.0), solid("000000"))
            })
        })
        .collect();
    let l = list(cells.clone());
    let raster = render_items(
        &l,
        &[],
        &cells,
        typecore_draw::Affine::scale(4.0 / 3.0, 4.0 / 3.0),
        32,
        12,
    )
    .expect("drawn");
    for y in 0..10 {
        assert_eq!(px(&raster, 21, y)[3], 255, "row {y}");
        assert_eq!(px(&raster, 22, y)[3], 255, "row {y}");
        assert_eq!(px(&raster, 23, y)[3], 0, "row {y}");
    }
}

#[test]
fn a_crisp_edge_on_a_pixels_centre_keeps_the_pixel_on_its_right_and_bottom_side() {
    // 2.5 to 6.5 px on both axes: the centres of pixels 2 and 6 lie on the
    // edges. PowerPoint paints pixels 3 to 6, leaving the pixel whose centre
    // is on the left or top edge and painting the one on the right or bottom
    // edge (testing/powerpoint-probes/axis-edges).
    let raster = drawn(&list(vec![Item::Path(PathItem {
        edges: EdgeMode::Crisp,
        ..PathItem::filled(rect(2.5, 2.5, 4.0, 4.0), solid("000000"))
    })]));
    for i in 0..9 {
        let expected = if (3..=6).contains(&i) { 255 } else { 0 };
        assert_eq!(px(&raster, i, 4)[3], expected, "column {i}");
        assert_eq!(px(&raster, 4, i)[3], expected, "row {i}");
    }
}

#[test]
fn a_crisp_stroke_keeps_whole_pixels() {
    let stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), 1.0).expect("a stroke");
    let mut b = PathBuilder::new();
    b.move_to(0.0, 10.3).line_to(40.0, 10.3);
    let raster = drawn(&list(vec![Item::Path(PathItem {
        edges: EdgeMode::Crisp,
        ..PathItem::stroked(b.finish().expect("a line"), stroke)
    })]));
    // 9.8 to 10.8: pixel 10's centre alone is inside.
    for y in 8..13 {
        let expected = if y == 10 { 255 } else { 0 };
        assert_eq!(px(&raster, 20, y)[3], expected, "row {y}");
    }
}

/// `path` stroked black `width` wide with crisp edges, drawn on a 40 by
/// 40 target.
fn crisp_outline(path: Path, width: f64) -> Raster {
    let stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), width).expect("a stroke");
    let mut l = DisplayList::new(40.0, 40.0).expect("a list");
    l.items = vec![Item::Path(PathItem {
        edges: EdgeMode::Crisp,
        ..PathItem::stroked(path, stroke)
    })];
    drawn(&l)
}

#[test]
fn a_crisp_outline_is_whole_pixels_wide_at_every_phase() {
    // PowerPoint draws an outline max(1, round(w)) pixels wide, its band
    // starting at floor(c + 0.5) - floor(n / 2) for a side centred on c,
    // at every phase (testing/powerpoint-probes/axis-edges).
    for (width, n) in [
        (0.333, 1),
        (1.146, 1),
        (1.45, 1),
        (1.55, 2),
        (2.45, 2),
        (2.55, 3),
        (4.583, 5),
    ] {
        for tenth in 0..10 {
            let at = 10.0 + f64::from(tenth) / 10.0;
            let raster = crisp_outline(rect(at, at, 16.0, 16.0), width);
            for (side, centre) in [("left", at), ("right", at + 16.0)] {
                let start = (centre + 0.5).floor() as i32 - n / 2;
                for x in start - 3..start + n + 3 {
                    let a = px(&raster, x as u32, 18)[3];
                    let expected = if (start..start + n).contains(&x) {
                        255
                    } else {
                        0
                    };
                    assert_eq!(
                        a, expected,
                        "width {width} at {at}, {side} side, column {x}"
                    );
                    let a = px(&raster, 18, x as u32)[3];
                    assert_eq!(a, expected, "width {width} at {at}, {side} side, row {x}");
                }
            }
        }
    }
}

#[test]
fn a_crisp_outline_keeps_its_curves_anti_aliased() {
    // A rounded rectangle's sides are crisp and its arcs smooth, as
    // PowerPoint draws them.
    let mut b = PathBuilder::new();
    b.move_to(14.3, 10.3)
        .line_to(26.3, 10.3)
        .quad_to(Point::new(30.3, 10.3), Point::new(30.3, 14.3))
        .line_to(30.3, 26.3)
        .quad_to(Point::new(30.3, 30.3), Point::new(26.3, 30.3))
        .line_to(14.3, 30.3)
        .quad_to(Point::new(10.3, 30.3), Point::new(10.3, 26.3))
        .line_to(10.3, 14.3)
        .quad_to(Point::new(10.3, 10.3), Point::new(14.3, 10.3))
        .close();
    let raster = crisp_outline(b.finish().expect("a path"), 1.146);
    for i in 8..13 {
        let expected = if i == 10 { 255 } else { 0 };
        assert_eq!(px(&raster, 20, i)[3], expected, "row {i} of the top side");
        assert_eq!(
            px(&raster, i, 20)[3],
            expected,
            "column {i} of the left side"
        );
    }
    let partial = (0..40)
        .flat_map(|x| (0..40).map(move |y| (x, y)))
        .filter(|&(x, y)| (1..255).contains(&px(&raster, x, y)[3]))
        .count();
    assert!(partial > 8, "{partial} partly painted pixels on the arcs");
}
