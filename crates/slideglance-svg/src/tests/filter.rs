//! Filters.

use super::*;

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
fn noise_light_displacement_convolution_and_tile_are_written_with_their_subregions() {
    use slideglance_draw::{Channel, ConvolveEdge, Light, NoiseKind};
    let primitives = vec![
        Primitive::Turbulence {
            kind: NoiseKind::FractalNoise,
            base_frequency_x: 0.05,
            base_frequency_y: 0.1,
            octaves: 2,
            seed: 3,
            stitch_tiles: false,
        },
        Primitive::SpecularLighting {
            input: Input::SourceAlpha,
            surface_scale: 5.0,
            specular_constant: 1.0,
            specular_exponent: 20.0,
            color: color("FFFFFF", 1.0),
            light: Light::Spot {
                x: 1.0,
                y: 2.0,
                z: 3.0,
                points_at_x: 4.0,
                points_at_y: 5.0,
                points_at_z: 0.0,
                specular_exponent: 1.0,
                limiting_cone_angle: Some(30.0),
            },
        },
        Primitive::DisplacementMap {
            input: Input::SourceGraphic,
            input2: Input::Result(0),
            scale: 30.0,
            x_channel: Channel::R,
            y_channel: Channel::G,
        },
        Primitive::ConvolveMatrix {
            input: Input::Result(2),
            order_x: 3,
            order_y: 1,
            kernel: vec![1.0, 2.0, 1.0],
            divisor: 4.0,
            bias: 0.0,
            target_x: 1,
            target_y: 0,
            edge: ConvolveEdge::Wrap,
            preserve_alpha: true,
        },
        Primitive::Tile {
            input: Input::Result(3),
        },
        Primitive::Blend {
            input: Input::Result(4),
            input2: Input::Result(1),
            mode: BlendMode::ColorDodge,
        },
    ];
    let filter = Filter::new(Rect::new(0.0, 0.0, 20.0, 20.0), primitives)
        .expect("a filter")
        .with_subregions(vec![
            None,
            None,
            None,
            Some(Rect::new(2.0, 3.0, 4.0, 5.0)),
            None,
            None,
        ])
        .expect("one a primitive")
        .with_primitive_spaces(vec![None, Some(FilterSpace::Srgb), None, None, None, None])
        .expect("one a primitive");
    let svg = written(vec![filtered(filter)]);
    let doc = Document::parse(&svg).expect("parsed");
    let noise = only(&doc, "feTurbulence");
    assert_eq!(noise.attribute("type"), Some("fractalNoise"));
    assert_eq!(noise.attribute("baseFrequency"), Some("0.05 0.1"));
    let light = only(&doc, "feSpecularLighting");
    assert_eq!(light.attribute("color-interpolation-filters"), Some("sRGB"));
    assert_eq!(
        only(&doc, "feSpotLight").attribute("limitingConeAngle"),
        Some("30")
    );
    let map = only(&doc, "feDisplacementMap");
    assert_eq!(map.attribute("in2"), Some("r0"));
    assert_eq!(map.attribute("xChannelSelector"), Some("R"));
    let kernel = only(&doc, "feConvolveMatrix");
    assert_eq!(kernel.attribute("kernelMatrix"), Some("1 2 1"));
    assert_eq!(kernel.attribute("order"), Some("3 1"));
    assert_eq!(kernel.attribute("edgeMode"), Some("wrap"));
    assert_eq!(kernel.attribute("x"), Some("2"));
    assert_eq!(kernel.attribute("height"), Some("5"));
    assert_eq!(only(&doc, "feTile").attribute("in"), Some("r3"));
    assert_eq!(only(&doc, "feBlend").attribute("mode"), Some("color-dodge"));
}
