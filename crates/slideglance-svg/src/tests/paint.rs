//! Paths, fills, strokes, gradients and patterns.

use super::*;

#[test]
fn an_empty_list_is_a_document_of_the_slides_size_and_no_definitions() {
    let svg = written(vec![]);
    assert_eq!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"50\" viewBox=\"0 0 100 50\"></svg>"
    );
}

#[test]
fn a_filled_path_writes_its_data_colour_opacity_rule_and_edges() {
    let mut item = PathItem::filled(
        square(1.0, 2.0, 3.0),
        Fill {
            paint: Paint::Solid(color("FF0000", 0.5)),
            rule: FillRule::EvenOdd,
        },
    );
    item.edges = EdgeMode::Crisp;
    let svg = written(vec![Item::Path(item)]);
    let doc = Document::parse(&svg).expect("parsed");
    let path = only(&doc, "path");
    assert_eq!(path.attribute("d"), Some("M1 2 L4 2 L4 5 L1 5 Z"));
    assert_eq!(path.attribute("fill"), Some("#FF0000"));
    assert_eq!(path.attribute("fill-opacity"), Some("0.5"));
    assert_eq!(path.attribute("fill-rule"), Some("evenodd"));
    assert_eq!(path.attribute("shape-rendering"), Some("crispEdges"));
    assert_eq!(path.attribute("stroke"), None);
}

#[test]
fn a_crisp_stroke_is_written_smooth() {
    // `crispEdges` would let a line under a pixel wide vanish; the crisp
    // outline's whole-pixel width is the rasterizer's.
    let stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), 0.25).expect("a stroke");
    let mut item = PathItem::stroked(square(1.0, 2.0, 3.0), stroke);
    item.edges = EdgeMode::Crisp;
    let svg = written(vec![Item::Path(item)]);
    let doc = Document::parse(&svg).expect("parsed");
    let path = only(&doc, "path");
    assert_eq!(path.attribute("stroke"), Some("#000000"));
    assert_eq!(path.attribute("shape-rendering"), None);
}

#[test]
fn every_path_element_kind_is_written() {
    let path = Path::new(vec![
        PathEl::MoveTo(Point::new(0.0, 0.0)),
        PathEl::LineTo(Point::new(1.5, 0.0)),
        PathEl::QuadTo(Point::new(2.0, 1.0), Point::new(3.0, 0.0)),
        PathEl::CubicTo(
            Point::new(4.0, 1.0),
            Point::new(5.0, -1.0),
            Point::new(6.0, -0.0),
        ),
        PathEl::Close,
    ])
    .expect("a path");
    let svg = written(vec![Item::Path(PathItem::filled(path, solid("000000")))]);
    let doc = Document::parse(&svg).expect("parsed");
    assert_eq!(
        only(&doc, "path").attribute("d"),
        Some("M0 0 L1.5 0 Q2 1 3 0 C4 1 5 -1 6 0 Z")
    );
}

#[test]
fn a_stroke_writes_its_width_ends_corners_dashes_and_order() {
    let mut stroke = Stroke::new(Paint::Solid(color("00FF00", 0.25)), 2.5)
        .expect("a stroke")
        .with_miter_limit(8.0)
        .expect("a limit");
    stroke.cap = LineCap::Round;
    stroke.dash = Some(Dash::new(vec![3.0, 1.0], 0.5).expect("a dash"));
    let mut item = PathItem::filled(square(0.0, 0.0, 10.0), solid("0000FF"));
    item.stroke = Some(stroke);
    item.stroke_first = true;
    let svg = written(vec![Item::Path(item)]);
    let doc = Document::parse(&svg).expect("parsed");
    let path = only(&doc, "path");
    assert_eq!(path.attribute("stroke"), Some("#00FF00"));
    assert_eq!(path.attribute("stroke-width"), Some("2.5"));
    assert_eq!(path.attribute("stroke-opacity"), Some("0.25"));
    assert_eq!(path.attribute("stroke-linecap"), Some("round"));
    assert_eq!(path.attribute("stroke-linejoin"), None);
    assert_eq!(path.attribute("stroke-miterlimit"), Some("8"));
    assert_eq!(path.attribute("stroke-dasharray"), Some("3 1"));
    assert_eq!(path.attribute("stroke-dashoffset"), Some("0.5"));
    assert_eq!(path.attribute("paint-order"), Some("stroke"));
}

#[test]
fn a_round_or_bevel_join_drops_the_miter_limit() {
    let mut stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), 1.0)
        .expect("a stroke")
        .with_miter_limit(8.0)
        .expect("a limit");
    stroke.join = LineJoin::Bevel;
    let svg = written(vec![Item::Path(PathItem::stroked(
        square(0.0, 0.0, 1.0),
        stroke,
    ))]);
    let doc = Document::parse(&svg).expect("parsed");
    let path = only(&doc, "path");
    assert_eq!(path.attribute("fill"), Some("none"));
    assert_eq!(path.attribute("stroke-linejoin"), Some("bevel"));
    assert_eq!(path.attribute("stroke-miterlimit"), None);
}

#[test]
fn a_linear_gradient_is_defined_in_user_space_and_named_by_the_fill() {
    let gradient = LinearGradient {
        start: Point::new(0.0, 0.0),
        end: Point::new(10.0, 0.0),
        stops: stops(&[(0.0, "FF0000", 1.0), (1.0, "0000FF", 0.5)]),
        spread: Spread::Reflect,
        transform: Affine::scale(2.0, 1.0),
    };
    let fill = Fill {
        paint: Paint::Linear(Box::new(gradient)),
        rule: FillRule::NonZero,
    };
    let svg = written(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 5.0),
        fill,
    ))]);
    let doc = Document::parse(&svg).expect("parsed");
    let g = only(&doc, "linearGradient");
    assert_eq!(g.attribute("gradientUnits"), Some("userSpaceOnUse"));
    assert_eq!(g.attribute("x2"), Some("10"));
    assert_eq!(g.attribute("spreadMethod"), Some("reflect"));
    assert_eq!(
        g.attribute("gradientTransform"),
        Some("matrix(2 0 0 1 0 0)")
    );
    let stop = elements(&doc, "stop");
    assert_eq!(stop.len(), 2);
    assert_eq!(stop[1].attribute("stop-color"), Some("#0000FF"));
    assert_eq!(stop[1].attribute("stop-opacity"), Some("0.5"));
    assert_eq!(stop[0].attribute("stop-opacity"), None);
    let id = g.attribute("id").expect("an id");
    assert_eq!(
        only(&doc, "path").attribute("fill"),
        Some(format!("url(#{id})").as_str())
    );
}

#[test]
fn a_radial_gradient_writes_its_focal_radius_only_when_it_has_one() {
    let radial = |focus_radius: f64| {
        let g = RadialGradient::new(
            Point::new(5.0, 5.0),
            5.0,
            Point::new(4.0, 5.0),
            focus_radius,
            stops(&[(0.0, "FFFFFF", 1.0)]),
        )
        .expect("a gradient");
        Item::Path(PathItem::filled(
            square(0.0, 0.0, 10.0),
            Fill {
                paint: Paint::Radial(Box::new(g)),
                rule: FillRule::NonZero,
            },
        ))
    };
    let svg = written(vec![radial(0.0), radial(1.5)]);
    let doc = Document::parse(&svg).expect("parsed");
    let found = elements(&doc, "radialGradient");
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].attribute("fx"), Some("4"));
    assert_eq!(found[0].attribute("fr"), None);
    assert_eq!(found[1].attribute("fr"), Some("1.5"));
}

#[test]
fn a_pattern_holds_its_tile_items_and_their_own_paints_are_defined_first() {
    let inner = LinearGradient {
        start: Point::new(0.0, 0.0),
        end: Point::new(1.0, 0.0),
        stops: stops(&[(0.0, "000000", 1.0)]),
        spread: Spread::Pad,
        transform: Affine::IDENTITY,
    };
    let cell = Item::Path(PathItem::filled(
        square(0.0, 0.0, 4.0),
        Fill {
            paint: Paint::Linear(Box::new(inner)),
            rule: FillRule::NonZero,
        },
    ));
    let pattern = Pattern::new(
        Rect::new(2.0, 3.0, 8.0, 8.0),
        Affine::translate(1.0, 1.0),
        vec![cell],
    )
    .expect("a pattern");
    let fill = Fill {
        paint: Paint::Pattern(Box::new(pattern)),
        rule: FillRule::NonZero,
    };
    let svg = written(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 20.0),
        fill,
    ))]);
    let doc = Document::parse(&svg).expect("parsed");
    let p = only(&doc, "pattern");
    assert_eq!(p.attribute("patternUnits"), Some("userSpaceOnUse"));
    assert_eq!(p.attribute("x"), Some("2"));
    assert_eq!(p.attribute("height"), Some("8"));
    assert_eq!(p.attribute("patternTransform"), Some("matrix(1 0 0 1 1 1)"));
    let tile_path = p
        .children()
        .find(|n| n.has_tag_name("path"))
        .expect("a cell");
    assert!(
        tile_path
            .attribute("fill")
            .is_some_and(|f| f.starts_with("url(#"))
    );
    let order: Vec<&str> = doc
        .descendants()
        .filter(|n| n.has_tag_name("linearGradient") || n.has_tag_name("pattern"))
        .map(|n| n.tag_name().name())
        .collect();
    assert_eq!(order, ["linearGradient", "pattern"]);
}
