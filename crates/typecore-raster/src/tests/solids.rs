//! Solids: the planes nearest the viewer, lit, over one drawing.

use std::f64::consts::TAU;

use typecore_draw::{
    Affine, Corner, Group, PathBuilder, Plane, PlaneOutline, PlanePaint, Point, Shade, Shades,
    Shading, Sight, Solid, Warp,
};

use super::*;

fn polygon(corners: &[(f64, f64)]) -> PlaneOutline {
    PlaneOutline::Polygons(vec![
        corners.iter().map(|&(x, y)| Point::new(x, y)).collect(),
    ])
}

/// `corners` as a plane lying on the page, `near` the viewer.
fn flat(corners: &[(f64, f64)], near: f64, paint: PlanePaint) -> Plane {
    Plane {
        outline: polygon(corners),
        sight: Sight::flat(near),
        paint,
        shading: None,
        beneath: false,
    }
}

const PAGE: [(f64, f64); 4] = [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)];

fn of(hex: &str) -> PlanePaint {
    PlanePaint::Colour(color(hex, 1.0))
}

fn item(source: Vec<Item>, solid: Solid) -> Item {
    let area = Rect::new(0.0, 0.0, 40.0, 20.0);
    Item::Warp(Warp::over(Group::new(source), area, solid).expect("a warp"))
}

fn planes(planes: Vec<Plane>) -> Solid {
    Solid::new(planes, Vec::new()).expect("a solid")
}

/// A disc drawn with smooth edges, over a wash of half opacity.
fn picture() -> Vec<Item> {
    let p = Point::new;
    let mut path = PathBuilder::new();
    path.move_to(31.3, 10.2)
        .cubic_to(p(31.3, 21.0), p(12.4, 19.0), p(12.4, 10.2))
        .cubic_to(p(12.4, 1.5), p(31.3, 0.7), p(31.3, 10.2))
        .close();
    let wash = Fill {
        paint: Paint::Solid(color("3366CC", 0.5)),
        rule: FillRule::NonZero,
    };
    vec![
        Item::Path(PathItem::filled(rect(2.0, 3.0, 20.0, 14.0), wash)),
        filled(path.finish().expect("a disc"), "D04010"),
    ]
}

#[test]
fn a_drawing_seen_where_it_lies_is_drawn_as_it_is() {
    let solid = planes(vec![flat(&PAGE, 0.0, PlanePaint::Drawing)]);
    for at in [
        Affine::IDENTITY,
        Affine::translate(3.3, -1.7),
        Affine::rotate(20.0, 20.0, 10.0),
    ] {
        let mut group = Group::new(picture());
        group.transform = at;
        let plain = drawn(&list(vec![Item::Group(group)]));
        let mut group = Group::new(vec![item(picture(), solid.clone())]);
        group.transform = at;
        let seen = drawn(&list(vec![Item::Group(group)]));
        // The engine rounds an edge's share of a pixel by where the pixel lies in its buffer.
        let far = (0..20)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .find(|&(x, y)| !near(px(&plain, x, y), px(&seen, x, y), 1));
        assert_eq!(far, None, "{at:?}");
    }
}

#[test]
fn the_plane_nearest_the_viewer_hides_the_others_in_any_order() {
    let back = flat(&PAGE, 0.0, of("101010"));
    let front = flat(
        &[(10.0, 0.0), (30.0, 0.0), (30.0, 20.0), (10.0, 20.0)],
        5.0,
        of("F0F0F0"),
    );
    let one = drawn(&list(vec![item(
        Vec::new(),
        planes(vec![back.clone(), front.clone()]),
    )]));
    let other = drawn(&list(vec![item(Vec::new(), planes(vec![front, back]))]));
    assert!(one.premultiplied() == other.premultiplied());
    assert_eq!(px(&one, 5, 5), [16, 16, 16, 255]);
    assert_eq!(px(&one, 20, 5), [240, 240, 240, 255]);
}

#[test]
fn a_plane_beneath_shows_where_the_others_are_clear_and_nowhere_else() {
    let of_half = |hex: &str| PlanePaint::Colour(color(hex, 0.5));
    // Both end within the pixels of the column 20.
    let sheet = [(0.0, 0.0), (20.5, 0.0), (20.5, 20.0), (0.0, 20.0)];
    let beneath = |near: f64, hex: &str| Plane {
        beneath: true,
        ..flat(&sheet, near, of(hex))
    };
    let seen = |all: Vec<Plane>| {
        let drawn = drawn(&list(vec![item(Vec::new(), planes(all))]));
        [px(&drawn, 10, 10), px(&drawn, 20, 10)]
    };
    // Over a red sheet, a blue one half clear: half of each, and at the edge half of that.
    let over = flat(&sheet, 5.0, of_half("0000FF"));
    let farther = flat(&sheet, 3.0, of("00FF00"));
    let red = beneath(0.0, "FF0000");
    let [inner, edge] = seen(vec![farther, red, over.clone()]);
    assert!(near(inner, [127, 0, 128, 255], 1), "{inner:?}");
    assert!(near(edge, [64, 0, 64, 128], 1), "{edge:?}");
    // An opaque one hides it to its very edge.
    let whole = flat(&sheet, 5.0, of("0000FF"));
    let [inner, edge] = seen(vec![whole, beneath(0.0, "FF0000")]);
    assert_eq!((inner, edge), ([0, 0, 255, 255], [0, 0, 128, 128]));
    // The nearest of all is seen alone, whichever it is.
    assert_eq!(
        seen(vec![over, beneath(9.0, "FF0000")])[0],
        [255, 0, 0, 255]
    );
}

#[test]
fn planes_lying_on_the_page_hide_one_another_place_by_place() {
    // Two sheets as near as they are far from the left edge and from the right one: each shows
    // on the side it is nearer on.
    let sheet = |slope: f64, start: f64, hex: &str| Plane {
        sight: Sight::lying([slope, 0.0, start]),
        ..flat(&PAGE, 0.0, of(hex))
    };
    let two = planes(vec![
        sheet(-1.0, 0.0, "FF0000"),
        sheet(1.0, -40.0, "0000FF"),
    ]);
    let drawn = drawn(&list(vec![item(Vec::new(), two)]));
    assert_eq!(px(&drawn, 19, 9), [255, 0, 0, 255]);
    assert_eq!(px(&drawn, 20, 9), [0, 0, 255, 255]);
}

#[test]
fn a_plane_that_leans_through_another_is_hidden_where_it_passes_behind() {
    // Nearer than the page's plane in its left half, farther in its right one.
    let leaning = |x: f64, y: f64| Corner {
        page: Point::new(x, y),
        distance: 1.0,
        near: 20.0 - x,
        source: Point::new(x, y),
    };
    let sight = Sight::through([leaning(0.0, 0.0), leaning(40.0, 0.0), leaning(0.0, 20.0)])
        .expect("a sight");
    let through = Plane {
        sight,
        ..flat(&PAGE, 0.0, of("FF0000"))
    };
    let drawn = drawn(&list(vec![item(
        Vec::new(),
        planes(vec![flat(&PAGE, 0.0, of("0000FF")), through]),
    )]));
    assert_eq!(px(&drawn, 18, 9), [255, 0, 0, 255]);
    assert_eq!(px(&drawn, 21, 9), [0, 0, 255, 255]);
}

#[test]
fn planes_sharing_an_edge_leave_nothing_between_them() {
    // A fan of planes about one point, no edge level or upright, and none on a pixel's.
    let hub = (19.37, 9.41);
    let rim = |k: usize| {
        let angle = 0.21 + k as f64 * TAU / 23.0;
        (
            hub.0 + 60.0 * libm::cos(angle),
            hub.1 + 60.0 * libm::sin(angle),
        )
    };
    let fan = (0..23)
        .map(|k| flat(&[hub, rim(k), rim(k + 1)], k as f64, of("808080")))
        .collect();
    let drawn = drawn(&list(vec![item(Vec::new(), planes(fan))]));
    let whole = drawn
        .premultiplied()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| *p == [128, 128, 128, 255]);
    assert!(whole, "a pixel between two planes is not whole");
}

#[test]
fn an_edge_covers_as_much_of_a_pixel_as_it_crosses() {
    // Slanted a little, so each of its pixels holds another share of the plane.
    let edge = |y: f64| 10.0 + y / 20.0;
    let plane = flat(
        &[
            (0.0, 0.0),
            (edge(0.0), 0.0),
            (edge(20.0), 20.0),
            (0.0, 20.0),
        ],
        0.0,
        of("000000"),
    );
    let drawn = drawn(&list(vec![item(Vec::new(), planes(vec![plane]))]));
    for y in 0..20 {
        let covered = f64::from(px(&drawn, 10, y)[3]) / 255.0;
        let share = edge(f64::from(y) + 0.5) - 10.0;
        assert!((covered - share).abs() <= 0.07, "{y}: {covered} of {share}");
    }
    // Level ones too, a share at a time.
    for tenths in 1..10 {
        let share = f64::from(tenths) / 10.0;
        let plane = flat(
            &[
                (0.0, 0.0),
                (40.0, 0.0),
                (40.0, 5.0 + share),
                (0.0, 5.0 + share),
            ],
            0.0,
            of("000000"),
        );
        let raster = super::drawn(&list(vec![item(Vec::new(), planes(vec![plane]))]));
        let covered = f64::from(px(&raster, 20, 5)[3]) / 255.0;
        assert!((covered - share).abs() <= 0.07, "{covered} of {share}");
    }
}

#[test]
fn a_shading_lights_the_drawing_by_where_it_lies() {
    let dark = Shade {
        gain: [0.5; 3],
        added: [0.0, 40.0, -20.0],
        alpha: 1.0,
    };
    let light = Shades::new(vec![(0.25, dark), (0.75, Shade::CLEAR)]).expect("shades");
    let plane = Plane {
        shading: Some(Shading {
            from: Point::new(0.0, 0.0),
            to: Point::new(40.0, 0.0),
            shades: 0,
        }),
        ..flat(&PAGE, 0.0, PlanePaint::Drawing)
    };
    let solid = Solid::new(vec![plane], vec![light]).expect("a solid");
    let drawn = drawn(&list(vec![item(
        vec![filled(rect(0.0, 0.0, 40.0, 20.0), "C86428")],
        solid,
    )]));
    // Past the first shade, half way between the two (the pixel's middle an eightieth on), and
    // past the last: (200, 100, 40) under each.
    assert_eq!(px(&drawn, 4, 9), [100, 90, 0, 255]);
    let middle = px(&drawn, 20, 9);
    assert!(near(middle, [153, 95, 21, 255], 1), "{middle:?}");
    assert_eq!(px(&drawn, 35, 9), [200, 100, 40, 255]);
}

#[test]
fn a_solid_shows_nothing_where_nothing_of_the_drawing_lies() {
    let source = || vec![filled(rect(0.0, 0.0, 10.0, 20.0), "FF8000")];
    let whole = planes(vec![flat(&PAGE, 0.0, PlanePaint::Drawing)]);
    let drawn = drawn(&list(vec![item(source(), whole)]));
    assert_eq!(px(&drawn, 5, 10), [255, 128, 0, 255]);
    assert_eq!(px(&drawn, 20, 10), [0, 0, 0, 0]);
}

#[test]
fn a_lens_shows_the_far_part_of_a_drawing_smaller() {
    // Stripes 4 px apart on a floor running away from the viewer: at the top of the page, twice
    // as far as at its foot, they are half as wide.
    let stripes = (0..10)
        .map(|k| {
            let hex = if k % 2 == 0 { "000000" } else { "FFFFFF" };
            filled(rect(f64::from(k) * 4.0, 0.0, 4.0, 20.0), hex)
        })
        .collect();
    let corner = |x: f64, y: f64| {
        let distance = 2.0 - y / 20.0;
        Corner {
            page: Point::new(20.0 + (x - 20.0) / distance, y),
            distance,
            near: 1.0 / distance,
            source: Point::new(x, y),
        }
    };
    let sight =
        Sight::through([corner(0.0, 0.0), corner(40.0, 0.0), corner(0.0, 20.0)]).expect("a sight");
    let floor = Plane {
        sight,
        ..flat(
            &[(10.0, 0.0), (30.0, 0.0), (40.0, 20.0), (0.0, 20.0)],
            0.0,
            PlanePaint::Drawing,
        )
    };
    let raster = drawn(&list(vec![item(stripes, planes(vec![floor]))]));
    let changes = |y: u32| {
        let dark = |x: u32| px(&raster, x, y)[0] < 128;
        (11..29).filter(|x| dark(*x) != dark(x + 1)).count()
    };
    assert_eq!(changes(0), 9, "two pixels a stripe at the top");
    assert_eq!(changes(19), 5, "four at the foot");
}

#[test]
fn a_solid_seen_from_another_side_reads_the_drawing_drawn_before() {
    let turned = |lean: f64| {
        let corner = |x: f64, y: f64| Corner {
            page: Point::new(x, lean.mul_add(x, y)),
            distance: 1.0,
            near: 0.0,
            source: Point::new(x, y),
        };
        let sight = Sight::through([corner(0.0, 0.0), corner(40.0, 0.0), corner(0.0, 20.0)])
            .expect("a sight");
        let plane = Plane {
            sight,
            ..flat(&PAGE, 0.0, PlanePaint::Drawing)
        };
        // A colour no other test draws, so the shared cache holds nothing of it yet.
        list(vec![item(
            vec![filled(rect(0.0, 0.0, 40.0, 20.0), "24680A")],
            planes(vec![plane]),
        )])
    };
    assert_eq!(drawn(&turned(0.1)).warped(), (1, 0));
    assert_eq!(drawn(&turned(0.2)).warped(), (0, 1));
}
