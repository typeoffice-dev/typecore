//! The writer's output per item kind, read back with an XML parser.

use std::num::NonZeroU32;
use std::sync::Arc;

use roxmltree::{Document, Node};
use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    Affine, Alpha, BlendMode, Clip, ColorMatrix, CompositeOp, Dash, DisplayList, DrawError,
    EdgeMode, FaceRef, Fill, FillRule, Filter, FilterSpace, Glyph, GlyphRun, GradientStop, Group,
    ImageData, ImageFormat, Input, Item, LineCap, LineJoin, LinearGradient, Link, Mask, MaskKind,
    MorphologyOp, NodeKey, Opacity, Paint, Path, PathEl, PathItem, Pattern, Picture, Point,
    Primitive, RadialGradient, Rect, SlideJump, Spread, Stops, Stroke, Transfer,
};

use super::*;

fn color(hex: &str, alpha: f64) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), alpha)
}

fn solid(hex: &str) -> Fill {
    Fill {
        paint: Paint::Solid(color(hex, 1.0)),
        rule: FillRule::NonZero,
    }
}

fn square(x: f64, y: f64, side: f64) -> Path {
    Path::rect(Rect::new(x, y, side, side)).expect("a square")
}

fn list(items: Vec<Item>) -> DisplayList {
    let mut list = DisplayList::new(100.0, 50.0).expect("a list");
    list.items = items;
    list
}

/// The document `items` give, which must parse.
fn written(items: Vec<Item>) -> String {
    let svg = write_svg(&list(items)).expect("written");
    Document::parse(&svg).expect("well-formed XML");
    svg
}

fn elements<'a>(doc: &'a Document<'a>, name: &str) -> Vec<Node<'a, 'a>> {
    doc.descendants()
        .filter(|n| n.tag_name().name() == name)
        .collect()
}

fn only<'a>(doc: &'a Document<'a>, name: &str) -> Node<'a, 'a> {
    let found = elements(doc, name);
    assert_eq!(found.len(), 1, "one <{name}>");
    found[0]
}

fn stops(pairs: &[(f64, &str, f64)]) -> Stops {
    Stops::new(
        pairs
            .iter()
            .map(|&(offset, hex, alpha)| GradientStop {
                offset,
                color: color(hex, alpha),
            })
            .collect(),
    )
    .expect("stops")
}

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

#[test]
fn a_clip_is_a_user_space_clip_path_with_its_rule_and_edges() {
    let mut group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 10.0),
        solid("000000"),
    ))]);
    group.clip = Some(Clip {
        path: square(1.0, 1.0, 2.0),
        rule: FillRule::EvenOdd,
        edges: EdgeMode::Crisp,
    });
    let svg = written(vec![Item::Group(group)]);
    let doc = Document::parse(&svg).expect("parsed");
    let clip = only(&doc, "clipPath");
    assert_eq!(clip.attribute("clipPathUnits"), Some("userSpaceOnUse"));
    let path = clip.first_element_child().expect("a clip outline");
    assert_eq!(path.attribute("clip-rule"), Some("evenodd"));
    assert_eq!(path.attribute("shape-rendering"), Some("crispEdges"));
    let g = only(&doc, "g");
    assert_eq!(
        g.attribute("clip-path"),
        Some(format!("url(#{})", clip.attribute("id").expect("an id")).as_str())
    );
}

#[test]
fn a_mask_region_covers_what_the_mask_draws_and_states_its_kind() {
    let masked = |kind: MaskKind, items: Vec<Item>| {
        let mut group = Group::new(vec![Item::Path(PathItem::filled(
            square(0.0, 0.0, 50.0),
            solid("000000"),
        ))]);
        group.mask = Some(Box::new(Mask { kind, items }));
        Item::Group(group)
    };
    let svg = written(vec![
        masked(
            MaskKind::Alpha,
            vec![Item::Path(PathItem::filled(
                square(5.0, 6.0, 7.0),
                solid("FFFFFF"),
            ))],
        ),
        masked(MaskKind::Luminance, vec![]),
    ]);
    let doc = Document::parse(&svg).expect("parsed");
    let masks = elements(&doc, "mask");
    assert_eq!(masks.len(), 2);
    let region =
        |m: &Node| ["x", "y", "width", "height"].map(|a| m.attribute(a).unwrap_or("").to_owned());
    assert_eq!(masks[0].attribute("maskUnits"), Some("userSpaceOnUse"));
    assert_eq!(masks[0].attribute("mask-type"), Some("alpha"));
    assert_eq!(region(&masks[0]), ["5", "6", "7", "7"]);
    // A mask drawing nothing shows nothing: a region with no area.
    assert_eq!(masks[1].attribute("mask-type"), None);
    assert_eq!(region(&masks[1]), ["0", "0", "0", "0"]);
}

#[test]
fn a_group_writes_its_transform_opacity_key_and_link() {
    let mut group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 1.0),
        solid("000000"),
    ))]);
    group.transform = Affine::translate(3.0, 4.0);
    group.opacity = Opacity::new(0.75).expect("an opacity");
    group.key = Some(NodeKey::new("slide1/sp\"2").expect("a key"));
    group.link = Some(Link::Url("https://example.com/?a=1&b=2".to_owned()));
    let svg = written(vec![Item::Group(group)]);
    let doc = Document::parse(&svg).expect("parsed");
    let a = only(&doc, "a");
    assert_eq!(a.attribute("href"), Some("https://example.com/?a=1&b=2"));
    let g = only(&doc, "g");
    assert_eq!(g.parent_element(), Some(a));
    assert_eq!(g.attribute("transform"), Some("matrix(1 0 0 1 3 4)"));
    assert_eq!(g.attribute("opacity"), Some("0.75"));
    assert_eq!(g.attribute("data-key"), Some("slide1/sp\"2"));
}

#[test]
fn a_plain_group_writes_its_items_alone() {
    let group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 1.0),
        solid("000000"),
    ))]);
    let svg = written(vec![Item::Group(group)]);
    let doc = Document::parse(&svg).expect("parsed");
    assert!(elements(&doc, "g").is_empty());
    assert_eq!(elements(&doc, "path").len(), 1);
}

fn linked(link: Link) -> Result<String, SvgError> {
    let mut group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 1.0),
        solid("000000"),
    ))]);
    group.link = Some(link);
    write_svg(&list(vec![Item::Group(group)]))
}

#[test]
fn a_slide_jump_is_a_fragment() {
    let number = NonZeroU32::new(3).expect("non-zero");
    let cases = [
        (SlideJump::Number(number), "#slide-3"),
        (SlideJump::Next, "#next-slide"),
        (SlideJump::Previous, "#previous-slide"),
        (SlideJump::First, "#first-slide"),
        (SlideJump::Last, "#last-slide"),
        (SlideJump::EndShow, "#end-show"),
    ];
    for (jump, fragment) in cases {
        let svg = linked(Link::Slide(jump)).expect("written");
        assert!(svg.contains(&format!("<a href=\"{fragment}\">")), "{svg}");
    }
}

#[test]
fn a_link_that_would_run_code_is_refused_however_it_is_spelt() {
    for url in [
        " JavaScript:alert(1)",
        "java\tscript:x",
        "data:text/html,x",
        "VBScript:x",
    ] {
        assert_eq!(
            linked(Link::Url(url.to_owned())),
            Err(SvgError::UnsafeLink(url.to_owned())),
            "{url:?}"
        );
    }
    for url in ["mailto:a@b.c", "file.pptx", "https://x/javascript:"] {
        assert!(linked(Link::Url(url.to_owned())).is_ok(), "{url:?}");
    }
}

fn filtered(filter: Filter) -> Item {
    let mut group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 10.0),
        solid("000000"),
    ))]);
    group.filter = Some(Box::new(filter));
    Item::Group(group)
}

#[test]
fn a_filter_writes_its_region_space_and_every_primitive_in_order() {
    let image = vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 2.0),
        solid("FFFFFF"),
    ))];
    let primitives = vec![
        Primitive::GaussianBlur {
            input: Input::SourceAlpha,
            std_dev_x: 2.0,
            std_dev_y: 3.0,
        },
        Primitive::Offset {
            input: Input::Result(0),
            dx: 1.0,
            dy: -1.0,
        },
        Primitive::Flood {
            color: color("112233", 0.4),
        },
        Primitive::Composite {
            input: Input::Result(2),
            input2: Input::Result(1),
            op: CompositeOp::In,
        },
        Primitive::Composite {
            input: Input::Result(3),
            input2: Input::SourceGraphic,
            op: CompositeOp::Arithmetic {
                k1: 0.0,
                k2: 1.0,
                k3: 1.0,
                k4: 0.0,
            },
        },
        Primitive::Blend {
            input: Input::Result(4),
            input2: Input::SourceGraphic,
            mode: BlendMode::Multiply,
        },
        Primitive::ColorMatrix {
            input: Input::Result(5),
            matrix: ColorMatrix::Saturate(0.5),
        },
        Primitive::ComponentTransfer {
            input: Input::Result(6),
            r: Transfer::Identity,
            g: Transfer::Table(vec![0.0, 1.0]),
            b: Transfer::Linear {
                slope: 2.0,
                intercept: 0.0,
            },
            a: Transfer::Gamma {
                amplitude: 1.0,
                exponent: 2.0,
                offset: 0.0,
            },
        },
        Primitive::Morphology {
            input: Input::Result(7),
            op: MorphologyOp::Dilate,
            radius_x: 1.0,
            radius_y: 2.0,
        },
        Primitive::Image { items: image },
        Primitive::Merge {
            inputs: vec![Input::Result(8), Input::Result(9), Input::SourceGraphic],
        },
    ];
    let filter = Filter::new(Rect::new(-5.0, -5.0, 20.0, 20.0), primitives)
        .expect("a filter")
        .with_space(FilterSpace::Srgb);
    let svg = written(vec![filtered(filter)]);
    let doc = Document::parse(&svg).expect("parsed");
    let f = only(&doc, "filter");
    assert_eq!(f.attribute("filterUnits"), Some("userSpaceOnUse"));
    assert_eq!(f.attribute("primitiveUnits"), Some("userSpaceOnUse"));
    assert_eq!(f.attribute("x"), Some("-5"));
    assert_eq!(f.attribute("width"), Some("20"));
    assert_eq!(f.attribute("color-interpolation-filters"), Some("sRGB"));
    let names: Vec<&str> = f
        .children()
        .filter(Node::is_element)
        .map(|n| n.tag_name().name())
        .collect();
    assert_eq!(
        names,
        [
            "feGaussianBlur",
            "feOffset",
            "feFlood",
            "feComposite",
            "feComposite",
            "feBlend",
            "feColorMatrix",
            "feComponentTransfer",
            "feMorphology",
            "feImage",
            "feMerge"
        ]
    );
    let results: Vec<&str> = f
        .children()
        .filter(Node::is_element)
        .filter_map(|n| n.attribute("result"))
        .collect();
    assert_eq!(
        results,
        [
            "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10"
        ]
    );
    let blur = only(&doc, "feGaussianBlur");
    assert_eq!(blur.attribute("in"), Some("SourceAlpha"));
    assert_eq!(blur.attribute("stdDeviation"), Some("2 3"));
    let flood = only(&doc, "feFlood");
    assert_eq!(flood.attribute("flood-color"), Some("#112233"));
    assert_eq!(flood.attribute("flood-opacity"), Some("0.4"));
    let arithmetic = elements(&doc, "feComposite")[1];
    assert_eq!(arithmetic.attribute("operator"), Some("arithmetic"));
    assert_eq!(arithmetic.attribute("k2"), Some("1"));
    assert_eq!(only(&doc, "feBlend").attribute("mode"), Some("multiply"));
    let funcs: Vec<&str> = only(&doc, "feComponentTransfer")
        .children()
        .filter(Node::is_element)
        .map(|n| n.tag_name().name())
        .collect();
    // The identity red channel is SVG's default and is left out.
    assert_eq!(funcs, ["feFuncG", "feFuncB", "feFuncA"]);
    assert_eq!(only(&doc, "feMorphology").attribute("radius"), Some("1 2"));
    let merged: Vec<&str> = elements(&doc, "feMergeNode")
        .iter()
        .filter_map(|n| n.attribute("in"))
        .collect();
    assert_eq!(merged, ["r8", "r9", "SourceGraphic"]);
    // The image primitive draws a group of the definitions.
    let target = only(&doc, "feImage").attribute("href").expect("an href");
    let id = target.trim_start_matches('#');
    let drawn = doc
        .descendants()
        .find(|n| n.attribute("id") == Some(id))
        .expect("the image's group");
    assert_eq!(drawn.tag_name().name(), "g");
}

#[test]
fn a_filter_in_linear_light_says_so() {
    let filter = Filter::new(
        Rect::new(0.0, 0.0, 10.0, 10.0),
        vec![Primitive::ColorMatrix {
            input: Input::SourceGraphic,
            matrix: ColorMatrix::LuminanceToAlpha,
        }],
    )
    .expect("a filter");
    let svg = written(vec![filtered(filter)]);
    let doc = Document::parse(&svg).expect("parsed");
    assert_eq!(
        only(&doc, "filter").attribute("color-interpolation-filters"),
        Some("linearRGB")
    );
    assert_eq!(
        only(&doc, "feColorMatrix").attribute("type"),
        Some("luminanceToAlpha")
    );
}

#[test]
fn an_image_is_defined_once_and_each_picture_maps_its_source_onto_its_box() {
    let mut list = DisplayList::new(100.0, 50.0).expect("a list");
    let id = list
        .add_image(ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(&b"png"[..]),
            width: 40,
            height: 20,
        })
        .expect("an id");
    let whole = Picture::new(id, Rect::new(0.0, 0.0, 10.0, 5.0), None).expect("a picture");
    let mut cropped = Picture::new(
        id,
        Rect::new(10.0, 10.0, 20.0, 20.0),
        Some(Rect::new(10.0, 0.0, 20.0, 20.0)),
    )
    .expect("a picture");
    cropped.opacity = Opacity::new(0.5).expect("an opacity");
    list.items = vec![Item::Picture(whole), Item::Picture(cropped)];
    let svg = write_svg(&list).expect("written");
    let doc = Document::parse(&svg).expect("parsed");
    let image = only(&doc, "image");
    assert_eq!(image.attribute("href"), Some("data:image/png;base64,cG5n"));
    assert_eq!(image.attribute("width"), Some("40"));
    let viewports: Vec<Node> = elements(&doc, "svg").into_iter().skip(1).collect();
    assert_eq!(viewports.len(), 2);
    assert_eq!(viewports[0].attribute("viewBox"), Some("0 0 40 20"));
    assert_eq!(viewports[1].attribute("viewBox"), Some("10 0 20 20"));
    assert_eq!(viewports[1].attribute("x"), Some("10"));
    assert_eq!(viewports[1].attribute("preserveAspectRatio"), Some("none"));
    assert_eq!(
        viewports[1]
            .parent_element()
            .and_then(|g| g.attribute("opacity")),
        Some("0.5")
    );
    assert_eq!(elements(&doc, "use").len(), 2);
}

#[test]
fn decoded_pixels_become_a_png() {
    let mut list = DisplayList::new(10.0, 10.0).expect("a list");
    let pixels =
        ImageData::rgba8(1, 1, Alpha::Straight, Arc::from(&[1u8, 2, 3, 4][..])).expect("pixels");
    let id = list.add_image(pixels).expect("an id");
    list.items = vec![Item::Picture(
        Picture::new(id, Rect::new(0.0, 0.0, 1.0, 1.0), None).expect("a picture"),
    )];
    let svg = write_svg(&list).expect("written");
    assert!(
        svg.contains("href=\"data:image/png;base64,iVBORw0KGgo"),
        "{svg}"
    );
}

#[test]
fn a_glyph_run_is_not_written_yet() {
    let mut list = DisplayList::new(10.0, 10.0).expect("a list");
    let face = list
        .add_face(FaceRef {
            family: "Arial".to_owned(),
            weight: 400,
            italic: false,
        })
        .expect("a face");
    let glyph = Glyph {
        id: 1,
        cluster: 0,
        x: 0.0,
        y: 0.0,
        advance: 5.0,
        rotate: 0.0,
    };
    let mut run = GlyphRun::new(
        face,
        10.0,
        Point::new(0.0, 8.0),
        "a".to_owned(),
        vec![glyph],
    )
    .expect("a run");
    run.fill = Some(solid("000000"));
    list.items = vec![Item::Glyphs(run)];
    assert_eq!(
        write_svg(&list),
        Err(SvgError::NotImplemented("a glyph run"))
    );
}

#[test]
fn a_list_breaking_its_rules_is_refused() {
    let nothing = PathItem {
        path: square(0.0, 0.0, 1.0),
        fill: None,
        stroke: None,
        stroke_first: false,
        edges: EdgeMode::Smooth,
    };
    assert_eq!(
        write_svg(&list(vec![Item::Path(nothing)])),
        Err(SvgError::Invalid(DrawError::PaintsNothing))
    );
}

#[test]
fn the_same_list_gives_the_same_bytes() {
    let gradient = LinearGradient {
        start: Point::new(0.0, 0.0),
        end: Point::new(1.0, 1.0),
        stops: stops(&[(0.0, "000000", 1.0), (1.0, "FFFFFF", 1.0)]),
        spread: Spread::Pad,
        transform: Affine::IDENTITY,
    };
    let mut group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 3.0),
        Fill {
            paint: Paint::Linear(Box::new(gradient)),
            rule: FillRule::NonZero,
        },
    ))]);
    group.clip = Some(Clip {
        path: square(0.0, 0.0, 2.0),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    let items = vec![Item::Group(group)];
    assert_eq!(written(items.clone()), written(items));
}
