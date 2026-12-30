//! Warps: a sheet written as its cells, a solid as the pixels it is drawn into.

use typecore_draw::{Plane, PlaneOutline, PlanePaint, Sight, Solid, Warp, WarpCell};

use super::*;

/// A rectangle of the page standing for the front of a solid, 30 by 20 px at (10, 5) and `by` past
/// it.
fn front(by: f64) -> Plane {
    let corners = [(10.0, 5.0), (40.0, 5.0), (40.0, 25.0), (10.0, 25.0)];
    Plane {
        outline: PlaneOutline::Quad(corners.map(|(x, y)| Point::new(x + by, y + by))),
        sight: Sight::flat(0.0),
        paint: PlanePaint::Drawing,
        shading: None,
        beneath: false,
    }
}

fn source() -> Group {
    Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 50.0),
        solid("C86428"),
    ))])
}

#[test]
fn a_solid_is_written_as_a_picture_over_the_box_it_covers() {
    // Two pixels to the unit, whole ones from the box's own corner on.
    for (by, placed) in [
        (0.0, ["10", "5", "30", "20"]),
        (0.2, ["10", "5", "30.5", "20.5"]),
    ] {
        let area = Rect::new(0.0, 0.0, 50.0, 50.0);
        let seen = Solid::new(vec![front(by)], Vec::new()).expect("a solid");
        let warp = Warp::over(source(), area, seen).expect("a warp");
        let svg = written(vec![Item::Warp(warp)]);
        let doc = Document::parse(&svg).expect("well-formed XML");
        let images = elements(&doc, "image");
        assert_eq!(images.len(), 1);
        let at = |name: &str| images[0].attribute(name).expect("an attribute");
        assert_eq!(["x", "y", "width", "height"].map(at), placed);
        assert!(at("href").starts_with("data:image/png;base64,"));
        // The source is in the picture and nowhere else.
        assert!(elements(&doc, "path").is_empty());
    }
}

#[test]
fn a_solid_nothing_of_which_shows_writes_nothing() {
    let area = Rect::new(0.0, 0.0, 50.0, 50.0);
    let seen = Solid::new(Vec::new(), Vec::new()).expect("a solid");
    let warp = Warp::over(source(), area, seen).expect("a warp");
    let svg = written(vec![Item::Warp(warp)]);
    let doc = Document::parse(&svg).expect("well-formed XML");
    assert!(elements(&doc, "image").is_empty());
}

#[test]
fn a_sheet_is_written_as_a_use_of_its_source_for_each_cell() {
    let corners = [
        Point::new(0.0, 0.0),
        Point::new(50.0, 0.0),
        Point::new(0.0, 50.0),
    ];
    let cell = WarpCell {
        from: corners,
        to: corners,
        shade: 0.0,
    };
    let area = Rect::new(0.0, 0.0, 50.0, 50.0);
    let warp = Warp::new(source(), area, vec![cell; 2]).expect("a warp");
    let svg = written(vec![Item::Warp(warp)]);
    let doc = Document::parse(&svg).expect("well-formed XML");
    assert_eq!(elements(&doc, "use").len(), 2);
    assert!(elements(&doc, "image").is_empty());
}
