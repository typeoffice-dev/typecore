//! Filter graphs and the numbers each primitive takes.

use typecore_color::Rgb;

use super::*;

fn region() -> Rect {
    Rect::new(-10.0, -10.0, 120.0, 120.0)
}

/// The outer shadow SlideGlance 1 draws: blur the alpha, move it, flood
/// a colour, keep the flood where the moved blur is, and merge the
/// drawing over it.
fn shadow() -> Vec<Primitive> {
    vec![
        Primitive::GaussianBlur {
            input: Input::SourceAlpha,
            std_dev_x: 2.0,
            std_dev_y: 2.0,
        },
        Primitive::Offset {
            input: Input::Result(0),
            dx: 3.0,
            dy: 3.0,
        },
        Primitive::Flood {
            color: ResolvedColor::new(Rgb::new(0, 0, 0), 0.4),
        },
        Primitive::Composite {
            input: Input::Result(2),
            input2: Input::Result(1),
            op: CompositeOp::In,
        },
        Primitive::Merge {
            inputs: vec![Input::Result(3), Input::SourceGraphic],
        },
    ]
}

#[test]
fn a_shadow_graph_reads_only_results_before_each_primitive() {
    let filter = Filter::new(region(), shadow()).expect("valid");
    assert_eq!(filter.primitives().len(), 5);
}

#[test]
fn a_filter_computes_in_linear_light_unless_it_names_srgb() {
    let filter = Filter::new(region(), shadow()).expect("valid");
    assert_eq!(filter.space(), FilterSpace::LinearRgb);
    let srgb = filter.clone().with_space(FilterSpace::Srgb);
    assert_eq!(srgb.space(), FilterSpace::Srgb);
    // The space is part of what the filter draws, so two filters that
    // differ only in it are different filters.
    assert_ne!(srgb, filter);
}

#[test]
fn a_primitive_reading_itself_or_a_later_result_is_refused() {
    let mut graph = shadow();
    graph[1] = Primitive::Offset {
        input: Input::Result(1),
        dx: 0.0,
        dy: 0.0,
    };
    assert_eq!(
        Filter::new(region(), graph),
        Err(DrawError::FilterForwardReference {
            primitive: 1,
            input: 1
        })
    );
    // A merge, which reads many inputs, is checked on each of them.
    let mut graph = shadow();
    graph[4] = Primitive::Merge {
        inputs: vec![Input::SourceGraphic, Input::Result(7)],
    };
    assert_eq!(
        Filter::new(region(), graph),
        Err(DrawError::FilterForwardReference {
            primitive: 4,
            input: 7
        })
    );
}

#[test]
fn the_second_input_of_a_composite_or_a_blend_is_checked_too() {
    let mut graph = shadow();
    graph[3] = Primitive::Composite {
        input: Input::Result(2),
        input2: Input::Result(3),
        op: CompositeOp::In,
    };
    assert_eq!(
        Filter::new(region(), graph),
        Err(DrawError::FilterForwardReference {
            primitive: 3,
            input: 3
        })
    );
    let blend = Primitive::Blend {
        input: Input::SourceGraphic,
        input2: Input::Result(1),
        mode: BlendMode::Multiply,
    };
    assert_eq!(
        Filter::new(region(), vec![blend]),
        Err(DrawError::FilterForwardReference {
            primitive: 0,
            input: 1
        })
    );
}

#[test]
fn a_filter_has_a_region_and_a_primitive() {
    assert_eq!(
        Filter::new(region(), Vec::new()),
        Err(DrawError::EmptyFilter)
    );
    assert_eq!(
        Filter::new(Rect::new(0.0, 0.0, 0.0, 10.0), shadow()),
        Err(DrawError::NoArea("a filter region"))
    );
}

#[test]
fn each_primitive_checks_its_own_numbers() {
    let one = |p: Primitive| Filter::new(region(), vec![p]);
    assert!(
        one(Primitive::GaussianBlur {
            input: Input::SourceGraphic,
            std_dev_x: -1.0,
            std_dev_y: 0.0,
        })
        .is_err()
    );
    assert!(one(Primitive::Merge { inputs: Vec::new() }).is_err());
    assert!(
        one(Primitive::ComponentTransfer {
            input: Input::SourceGraphic,
            r: Transfer::Identity,
            g: Transfer::Identity,
            b: Transfer::Identity,
            a: Transfer::Table(Vec::new()),
        })
        .is_err()
    );
    assert!(
        one(Primitive::Flood {
            color: ResolvedColor::new(Rgb::new(0, 0, 0), 2.0),
        })
        .is_err()
    );
    assert!(
        one(Primitive::ColorMatrix {
            input: Input::SourceGraphic,
            matrix: ColorMatrix::Saturate(f64::NAN),
        })
        .is_err()
    );
    assert!(
        one(Primitive::Morphology {
            input: Input::SourceAlpha,
            op: MorphologyOp::Dilate,
            radius_x: 2.0,
            radius_y: 2.0,
        })
        .is_ok()
    );
}

fn convolve(kernel: Vec<f64>, divisor: f64) -> Primitive {
    Primitive::ConvolveMatrix {
        input: Input::SourceGraphic,
        order_x: 3,
        order_y: 3,
        kernel,
        divisor,
        bias: 0.0,
        target_x: 1,
        target_y: 1,
        edge: ConvolveEdge::Duplicate,
        preserve_alpha: false,
    }
}

#[test]
fn a_convolution_needs_its_order_of_entries_and_a_divisor() {
    assert!(Filter::new(region(), vec![convolve(vec![1.0; 9], 9.0)]).is_ok());
    assert_eq!(
        Filter::new(region(), vec![convolve(vec![1.0; 8], 9.0)]),
        Err(DrawError::CountMismatch {
            what: "a convolution kernel",
            expected: 9,
            found: 8,
        })
    );
    assert_eq!(
        Filter::new(region(), vec![convolve(vec![1.0; 9], 0.0)]),
        Err(DrawError::NotPositive("a convolution divisor"))
    );
}

#[test]
fn what_is_computed_at_each_pixel_is_bounded() {
    let noise = |octaves: u32| {
        let primitive = Primitive::Turbulence {
            kind: NoiseKind::Turbulence,
            base_frequency_x: 0.1,
            base_frequency_y: 0.1,
            octaves,
            seed: 1,
            stitch_tiles: false,
        };
        Filter::new(region(), vec![primitive])
    };
    assert!(noise(MAX_OCTAVES).is_ok());
    assert!(matches!(
        noise(MAX_OCTAVES + 1),
        Err(DrawError::PastBound { .. })
    ));
    let kernel = |order_y: u32| {
        let primitive = Primitive::ConvolveMatrix {
            input: Input::SourceGraphic,
            order_x: 32,
            order_y,
            kernel: vec![1.0; 32 * order_y as usize],
            divisor: 1.0,
            bias: 0.0,
            target_x: 0,
            target_y: 0,
            edge: ConvolveEdge::None,
            preserve_alpha: false,
        };
        Filter::new(region(), vec![primitive])
    };
    assert!(kernel(32).is_ok());
    assert!(matches!(kernel(33), Err(DrawError::PastBound { .. })));
}

#[test]
fn a_primitive_takes_its_own_subregion_and_space_or_the_filters() {
    let filter = Filter::new(region(), shadow())
        .expect("valid")
        .with_space(FilterSpace::Srgb);
    assert_eq!(filter.subregion(0), None);
    assert_eq!(filter.space_of(4), FilterSpace::Srgb);
    let sub = Rect::new(0.0, 0.0, 10.0, 10.0);
    let filter = filter
        .with_subregions(vec![Some(sub), None, None, None, None])
        .expect("one a primitive")
        .with_primitive_spaces(vec![None, Some(FilterSpace::LinearRgb), None, None, None])
        .expect("one a primitive");
    assert_eq!(filter.subregion(0), Some(sub));
    assert_eq!(filter.space_of(1), FilterSpace::LinearRgb);
    assert_eq!(filter.space_of(2), FilterSpace::Srgb);
    assert_eq!(
        filter.clone().with_subregions(vec![None]),
        Err(DrawError::CountMismatch {
            what: "a filter's subregions",
            expected: 5,
            found: 1,
        })
    );
}
