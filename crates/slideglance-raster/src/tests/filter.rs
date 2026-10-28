//! Filters: each primitive's effect on the group's pixels, the colour
//! space, the region and the scale.

use slideglance_draw::{
    Affine, ColorMatrix, CompositeOp, Filter, FilterSpace, Group, Input, Primitive,
};

use super::*;

fn filtered(
    items: Vec<Item>,
    region: Rect,
    primitives: Vec<Primitive>,
    space: FilterSpace,
) -> Item {
    let mut group = Group::new(items);
    group.filter = Some(Box::new(
        Filter::new(region, primitives)
            .expect("a filter")
            .with_space(space),
    ));
    Item::Group(group)
}

fn region() -> Rect {
    Rect::new(0.0, 0.0, 40.0, 20.0)
}

#[test]
fn a_flood_fills_the_region_and_nothing_past_it() {
    let item = filtered(
        Vec::new(),
        Rect::new(10.0, 5.0, 10.0, 5.0),
        vec![Primitive::Flood {
            color: color("336699", 1.0),
        }],
        FilterSpace::LinearRgb,
    );
    let raster = drawn(&list(vec![item]));
    // The flood's colour comes back as stated through linear light.
    assert!(near(px(&raster, 12, 6), [0x33, 0x66, 0x99, 255], 1));
    assert_eq!(px(&raster, 5, 6), [0; 4]);
}

#[test]
fn an_offset_moves_the_drawing_by_its_distance() {
    let item = filtered(
        vec![filled(rect(0.0, 0.0, 4.0, 4.0), "FF0000")],
        region(),
        vec![Primitive::Offset {
            input: Input::SourceGraphic,
            dx: 10.0,
            dy: 5.0,
        }],
        FilterSpace::Srgb,
    );
    let raster = drawn(&list(vec![item]));
    assert_eq!(px(&raster, 11, 6), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 1, 1), [0; 4]);
}

#[test]
fn a_blur_spreads_an_edge_over_neighbouring_pixels() {
    let item = filtered(
        vec![filled(rect(20.0, 0.0, 20.0, 20.0), "000000")],
        region(),
        vec![Primitive::GaussianBlur {
            input: Input::SourceGraphic,
            std_dev_x: 2.0,
            std_dev_y: 0.0,
        }],
        FilterSpace::Srgb,
    );
    let raster = drawn(&list(vec![item]));
    let left = px(&raster, 18, 10)[3];
    let right = px(&raster, 21, 10)[3];
    assert!(left > 0 && left < 128, "{left}");
    assert!(right > 128 && right < 255, "{right}");
    assert_eq!(px(&raster, 5, 10)[3], 0);
}

#[test]
fn a_blur_scales_with_the_target() {
    let item = || {
        filtered(
            vec![filled(rect(20.0, 0.0, 20.0, 20.0), "000000")],
            region(),
            vec![Primitive::GaussianBlur {
                input: Input::SourceGraphic,
                std_dev_x: 2.0,
                std_dev_y: 0.0,
            }],
            FilterSpace::Srgb,
        )
    };
    let one = drawn(&list(vec![item()]));
    let two = render(&list(vec![item()]), &[], 2.0).expect("drawn");
    // The ink the blur carries past the edge, in slide px: the same at
    // both scales when the deviation scales with the target.
    let spilled = |raster: &Raster, scale: u32| {
        let row = 10 * scale;
        let ink: u32 = (0..20 * scale)
            .map(|x| u32::from(px(raster, x, row)[3]))
            .sum();
        f64::from(ink) / 255.0 / f64::from(scale)
    };
    let (a, b) = (spilled(&one, 1), spilled(&two, 2));
    assert!(a > 0.5 && (a - b).abs() < a * 0.1, "{a} {b}");
}

#[test]
fn a_shadow_graph_draws_the_moved_blurred_alpha_in_its_colour_under_the_drawing() {
    let item = filtered(
        vec![filled(rect(5.0, 5.0, 10.0, 5.0), "FF0000")],
        region(),
        vec![
            Primitive::GaussianBlur {
                input: Input::SourceAlpha,
                std_dev_x: 0.5,
                std_dev_y: 0.5,
            },
            Primitive::Offset {
                input: Input::Result(0),
                dx: 10.0,
                dy: 5.0,
            },
            Primitive::Flood {
                color: color("0000FF", 1.0),
            },
            Primitive::Composite {
                input: Input::Result(2),
                input2: Input::Result(1),
                op: CompositeOp::In,
            },
            Primitive::Merge {
                inputs: vec![Input::Result(3), Input::SourceGraphic],
            },
        ],
        FilterSpace::Srgb,
    );
    let raster = drawn(&list(vec![item]));
    assert_eq!(px(&raster, 7, 7), [255, 0, 0, 255], "the drawing on top");
    assert!(near(px(&raster, 22, 12), [0, 0, 255, 255], 2), "the shadow");
    assert_eq!(px(&raster, 35, 2), [0; 4]);
}

#[test]
fn a_colour_matrix_greys_a_colour_in_the_filters_space() {
    let grey = |space| {
        let item = filtered(
            vec![filled(rect(0.0, 0.0, 40.0, 20.0), "FF0000")],
            region(),
            vec![Primitive::ColorMatrix {
                input: Input::SourceGraphic,
                matrix: ColorMatrix::Saturate(0.0),
            }],
            space,
        );
        px(&drawn(&list(vec![item])), 5, 5)
    };
    let srgb = grey(FilterSpace::Srgb);
    // 0.213 of full red, in sRGB: level 54.
    assert!(near(srgb, [54, 54, 54, 255], 1), "{srgb:?}");
    let linear = grey(FilterSpace::LinearRgb);
    // 0.213 in linear light is level 127 in sRGB.
    assert!(near(linear, [127, 127, 127, 255], 1), "{linear:?}");
}

#[test]
fn a_filtered_group_under_a_turn_is_drawn_turned() {
    let mut item = filtered(
        vec![filled(rect(0.0, 0.0, 10.0, 4.0), "00FF00")],
        Rect::new(-2.0, -2.0, 14.0, 8.0),
        vec![Primitive::Offset {
            input: Input::SourceGraphic,
            dx: 0.0,
            dy: 0.0,
        }],
        FilterSpace::Srgb,
    );
    if let Item::Group(g) = &mut item {
        // A quarter turn about the origin, then moved into view.
        g.transform = Affine::translate(20.0, 2.0).then(Affine::rotate(90.0, 0.0, 0.0));
    }
    let raster = drawn(&list(vec![item]));
    // The 10 by 4 bar now runs down from 20, 2, 4 px wide to the left.
    assert!(px(&raster, 18, 7)[1] > 200, "{:?}", px(&raster, 18, 7));
    assert_eq!(px(&raster, 25, 7)[3], 0);
}

#[test]
fn a_filter_whose_region_lies_off_the_target_draws_nothing() {
    let item = filtered(
        Vec::new(),
        Rect::new(500.0, 500.0, 10.0, 10.0),
        vec![Primitive::Flood {
            color: color("000000", 1.0),
        }],
        FilterSpace::Srgb,
    );
    let raster = drawn(&list(vec![item]));
    assert!(raster.premultiplied().iter().all(|&b| b == 0));
}

#[test]
fn an_image_primitive_draws_its_items_in_the_groups_space() {
    let item = filtered(
        Vec::new(),
        region(),
        vec![Primitive::Image {
            items: vec![filled(rect(30.0, 10.0, 4.0, 4.0), "0000FF")],
        }],
        FilterSpace::Srgb,
    );
    let mut group = Group::new(vec![item]);
    group.transform = Affine::translate(-10.0, 0.0);
    let raster = drawn(&list(vec![Item::Group(group)]));
    assert_eq!(px(&raster, 21, 11), [0, 0, 255, 255]);
}

#[test]
fn a_flood_stops_at_its_subregion_and_a_tile_repeats_it() {
    // A 10 px flood at the region's corner, tiled across the region.
    let mut group = Group::new(Vec::new());
    group.filter = Some(Box::new(
        Filter::new(
            region(),
            vec![
                Primitive::Flood {
                    color: color("0070C0", 1.0),
                },
                Primitive::Tile {
                    input: Input::Result(0),
                },
            ],
        )
        .expect("a filter")
        .with_space(FilterSpace::Srgb)
        .with_subregions(vec![Some(Rect::new(0.0, 0.0, 5.0, 5.0)), None])
        .expect("one a primitive"),
    ));
    let raster = drawn(&list(vec![Item::Group(group)]));
    // The tile is the flood's 5 px square: every pixel of the region is blue.
    assert_eq!(px(&raster, 2, 2), [0x00, 0x70, 0xC0, 255]);
    assert_eq!(px(&raster, 37, 17), [0x00, 0x70, 0xC0, 255]);

    let mut alone = Group::new(Vec::new());
    alone.filter = Some(Box::new(
        Filter::new(
            region(),
            vec![Primitive::Flood {
                color: color("0070C0", 1.0),
            }],
        )
        .expect("a filter")
        .with_subregions(vec![Some(Rect::new(0.0, 0.0, 5.0, 5.0))])
        .expect("one a primitive"),
    ));
    let raster = drawn(&list(vec![Item::Group(alone)]));
    assert_eq!(px(&raster, 7, 2), [0; 4]);
}

/// A blue flood over `flood` tiled by an offset of nothing over `cell`, across the region.
fn tiled_flood(flood: Rect, cell: Rect) -> Item {
    let mut group = Group::new(Vec::new());
    group.filter = Some(Box::new(
        Filter::new(
            region(),
            vec![
                Primitive::Flood {
                    color: color("0070C0", 1.0),
                },
                Primitive::Offset {
                    input: Input::Result(0),
                    dx: 0.0,
                    dy: 0.0,
                },
                Primitive::Tile {
                    input: Input::Result(1),
                },
            ],
        )
        .expect("a filter")
        .with_space(FilterSpace::Srgb)
        .with_subregions(vec![Some(flood), Some(cell), None])
        .expect("one a primitive"),
    ));
    Item::Group(group)
}

#[test]
fn a_subregion_holds_the_pixels_whose_corner_lies_inside_it() {
    // The flood from 2.4 to 4.9 px covers pixels 3 and 4; the cell from 2.4 to 7.4 px is
    // pixels 3 to 7, so the tile repeats every 5 pixels, not every 6.
    let raster = drawn(&list(vec![tiled_flood(
        Rect::new(2.4, 0.0, 2.5, 20.0),
        Rect::new(2.4, 0.0, 5.0, 20.0),
    )]));
    let blue = [0x00, 0x70, 0xC0, 255];
    let row: Vec<bool> = (0..20).map(|x| px(&raster, x, 5) == blue).collect();
    let expected: Vec<bool> = (0..20).map(|x| matches!(x % 5, 3 | 4)).collect();
    assert_eq!(row, expected);
}

#[test]
fn a_subregion_on_the_regions_edge_keeps_the_regions_pixels() {
    // A region from 0.5 px reaches pixel 0, and so does a flood over the whole region.
    let item = filtered(
        Vec::new(),
        Rect::new(0.5, 0.0, 39.5, 20.0),
        vec![Primitive::Flood {
            color: color("0070C0", 1.0),
        }],
        FilterSpace::Srgb,
    );
    let Item::Group(mut group) = item else {
        unreachable!("filtered makes a group")
    };
    let filter = group.filter.take().expect("a filter");
    group.filter = Some(Box::new(
        (*filter)
            .with_subregions(vec![Some(Rect::new(0.5, 0.0, 39.5, 20.0))])
            .expect("one a primitive"),
    ));
    let raster = drawn(&list(vec![Item::Group(group)]));
    assert_ne!(px(&raster, 0, 5)[3], 0);
}

#[test]
fn a_translucent_flood_map_moves_by_the_level_powerpoint_holds() {
    // Black over x 0 to 20 moved by a flood of #C08080 at half opacity in linearRGB at scale
    // 200: held, its red reads 132 of 255 and moves 3.5 px, where the flood's own 134.4 would
    // move 5.4; pixel 15 reads the black, pixel 16 past it.
    let mut group = Group::new(vec![filled(rect(0.0, 0.0, 20.0, 20.0), "000000")]);
    group.filter = Some(Box::new(
        Filter::new(
            region(),
            vec![
                Primitive::Flood {
                    color: color("C08080", 0.5),
                },
                Primitive::DisplacementMap {
                    input: Input::SourceGraphic,
                    input2: Input::Result(0),
                    scale: 200.0,
                    x_channel: slideglance_draw::Channel::R,
                    y_channel: slideglance_draw::Channel::A,
                },
            ],
        )
        .expect("a filter"),
    ));
    let raster = drawn(&list(vec![Item::Group(group)]));
    assert_eq!(px(&raster, 15, 10)[3], 255);
    assert_eq!(px(&raster, 16, 10)[3], 0);
}

#[test]
fn a_primitive_computes_in_its_own_colour_space() {
    // Black over white blurred: lighter in linear light than in sRGB.
    let blurred = |space: FilterSpace| {
        let mut group = Group::new(vec![
            filled(rect(0.0, 0.0, 40.0, 20.0), "FFFFFF"),
            filled(rect(20.0, 0.0, 20.0, 20.0), "000000"),
        ]);
        group.filter = Some(Box::new(
            Filter::new(
                region(),
                vec![Primitive::GaussianBlur {
                    input: Input::SourceGraphic,
                    std_dev_x: 3.0,
                    std_dev_y: 0.0,
                }],
            )
            .expect("a filter")
            .with_space(FilterSpace::Srgb)
            .with_primitive_spaces(vec![Some(space)])
            .expect("one a primitive"),
        ));
        px(&drawn(&list(vec![Item::Group(group)])), 20, 10)[0]
    };
    assert!(blurred(FilterSpace::LinearRgb) > blurred(FilterSpace::Srgb) + 20);
}

#[test]
fn noise_and_light_draw_where_the_region_is() {
    let noise = filtered(
        Vec::new(),
        region(),
        vec![Primitive::Turbulence {
            kind: slideglance_draw::NoiseKind::Turbulence,
            base_frequency_x: 0.1,
            base_frequency_y: 0.1,
            octaves: 2,
            seed: 3,
            stitch_tiles: false,
        }],
        FilterSpace::Srgb,
    );
    let raster = drawn(&list(vec![noise]));
    let inked = (0..40).filter(|&x| px(&raster, x, 10)[3] > 0).count();
    assert!(inked > 30, "{inked}");

    let lit = filtered(
        vec![filled(rect(5.0, 5.0, 30.0, 10.0), "000000")],
        region(),
        vec![Primitive::DiffuseLighting {
            input: Input::SourceGraphic,
            surface_scale: 5.0,
            diffuse_constant: 1.0,
            color: color("FFC000", 1.0),
            light: slideglance_draw::Light::Distant {
                azimuth: 0.0,
                elevation: 90.0,
            },
        }],
        FilterSpace::Srgb,
    );
    let raster = drawn(&list(vec![lit]));
    // A flat surface lit from straight above reflects the light's whole colour.
    assert_eq!(px(&raster, 20, 10), [0xFF, 0xC0, 0x00, 255]);
    // Past what the group drew the source is not lit.
    assert_eq!(px(&raster, 2, 10), [0; 4]);
}

#[test]
fn a_lighting_of_a_blurred_source_lights_the_whole_region() {
    let lit = filtered(
        vec![filled(rect(5.0, 5.0, 30.0, 10.0), "000000")],
        region(),
        vec![
            Primitive::GaussianBlur {
                input: Input::SourceAlpha,
                std_dev_x: 0.5,
                std_dev_y: 0.5,
            },
            Primitive::DiffuseLighting {
                input: Input::Result(0),
                surface_scale: 5.0,
                diffuse_constant: 1.0,
                color: color("FFC000", 1.0),
                light: slideglance_draw::Light::Distant {
                    azimuth: 0.0,
                    elevation: 90.0,
                },
            },
        ],
        FilterSpace::Srgb,
    );
    let raster = drawn(&list(vec![lit]));
    assert_eq!(px(&raster, 0, 0), [0xFF, 0xC0, 0x00, 255]);
}

/// A shape's glow as the effect chain builds it: the alpha dilated by copies moved round
/// two circles, blurred, painted in the colour and merged under the drawing. `lead`
/// primitives no other reads come first.
fn glowing_after(lead: Vec<Primitive>, shape: Rect, radius: f64, hex: &str) -> Item {
    let (grow, soften) = (radius * 0.473, radius * 0.166);
    let at = lead.len();
    let mut primitives = lead;
    for reach in [grow, grow / 2.0] {
        for k in 0..16 {
            let angle = std::f64::consts::TAU * f64::from(k) / 16.0;
            primitives.push(Primitive::Offset {
                input: Input::SourceAlpha,
                dx: (reach * libm::cos(angle) * 1000.0).round() / 1000.0,
                dy: (reach * libm::sin(angle) * 1000.0).round() / 1000.0,
            });
        }
    }
    let mut inputs = vec![Input::SourceAlpha];
    inputs.extend((at..at + 32).map(Input::Result));
    primitives.push(Primitive::Merge { inputs });
    primitives.push(Primitive::GaussianBlur {
        input: Input::Result(at + 32),
        std_dev_x: soften,
        std_dev_y: soften,
    });
    primitives.push(Primitive::Flood {
        color: color(hex, 0.6),
    });
    primitives.push(Primitive::Composite {
        input: Input::Result(at + 34),
        input2: Input::Result(at + 33),
        op: CompositeOp::In,
    });
    primitives.push(Primitive::Merge {
        inputs: vec![Input::Result(at + 35), Input::SourceGraphic],
    });
    let region = Rect::new(
        shape.x - radius * 1.5,
        shape.y - radius * 1.5,
        shape.width + radius * 3.0,
        shape.height + radius * 3.0,
    );
    let path = Path::rect(shape).expect("a rectangle");
    filtered(
        vec![filled(path, "4472C4")],
        region,
        primitives,
        FilterSpace::Srgb,
    )
}

fn glowing(shape: Rect, radius: f64, hex: &str) -> Item {
    glowing_after(Vec::new(), shape, radius, hex)
}

#[test]
fn an_offset_past_any_plane_draws_nothing_of_the_moved_layer() {
    // A picture may state any finite offset: merged after its moves or computed on its
    // own, an offset far past the plane leaves the drawing whole. One not a number or
    // infinite is refused before it is drawn.
    for d in [f64::INFINITY, f64::NAN] {
        let moved = Primitive::Offset {
            input: Input::SourceAlpha,
            dx: d,
            dy: 0.0,
        };
        assert!(Filter::new(region(), vec![moved]).is_err(), "{d}");
    }
    for d in [f64::MAX, -f64::MAX, 1.0e300, 9.3e18, -9.3e18] {
        let moves = vec![
            Primitive::Offset {
                input: Input::SourceAlpha,
                dx: d,
                dy: -d,
            },
            Primitive::Offset {
                input: Input::SourceGraphic,
                dx: d,
                dy: d,
            },
            Primitive::Merge {
                inputs: vec![Input::Result(0), Input::Result(1), Input::SourceGraphic],
            },
        ];
        let item = filtered(
            vec![filled(rect(5.0, 5.0, 10.0, 5.0), "FF0000")],
            region(),
            moves,
            FilterSpace::Srgb,
        );
        let raster = drawn(&list(vec![item]));
        assert_eq!(px(&raster, 7, 7), [255, 0, 0, 255], "{d}");
    }
}

#[test]
fn a_glow_computed_where_it_shows_matches_one_computed_everywhere() {
    // A primitive the demand does not follow, read by nothing, makes the filter compute
    // every primitive everywhere; the glow's pixels are the same either way, at edges of
    // fractional coverage too.
    let unread = || vec![Primitive::Image { items: Vec::new() }];
    for shape in [
        Rect::new(40.0, 30.0, 320.0, 240.0),
        Rect::new(40.3, 30.6, 319.5, 239.2),
    ] {
        let drawn = |lead: Vec<Primitive>| {
            let mut slide = DisplayList::new(400.0, 300.0).expect("a list");
            slide.items.push(glowing_after(lead, shape, 26.7, "FFC000"));
            render(&slide, &[], 2.0).expect("drawn")
        };
        let (fast, whole) = (drawn(Vec::new()), drawn(unread()));
        let worst = fast
            .premultiplied()
            .iter()
            .zip(whole.premultiplied())
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert_eq!(worst, Some(0), "{shape:?}");
    }
}

/// A shape with a soft edge and a glow as the effect chain builds them, in a region
/// half its box past each side: the alpha eroded by four rectangles multiplied together,
/// blurred, the drawing kept in it, and that silhouette dilated, blurred and painted
/// under it. `lead` primitives no other reads come first; `pad` merges a transparent
/// flood under the result, which leaves its pixels as they are.
fn softened(lead: Vec<Primitive>, pad: bool, shape: Rect, turn: f64) -> Item {
    let (erode, soften, grow, glow) = (11.47, 4.4, 11.3, 4.0);
    let at = lead.len();
    let r = |k: usize| Input::Result(at + k);
    let mut p = lead;
    for (a, b) in [
        (0.981, 0.195),
        (0.831, 0.556),
        (0.556, 0.831),
        (0.195, 0.981),
    ] {
        p.push(Primitive::Morphology {
            input: Input::SourceAlpha,
            op: slideglance_draw::MorphologyOp::Erode,
            radius_x: erode * a,
            radius_y: erode * b,
        });
    }
    p.push(Primitive::Composite {
        input: r(0),
        input2: r(1),
        op: CompositeOp::In,
    });
    p.push(Primitive::Composite {
        input: r(4),
        input2: r(2),
        op: CompositeOp::In,
    });
    p.push(Primitive::Composite {
        input: r(5),
        input2: r(3),
        op: CompositeOp::In,
    });
    p.push(Primitive::GaussianBlur {
        input: r(6),
        std_dev_x: soften,
        std_dev_y: soften,
    });
    p.push(Primitive::Composite {
        input: Input::SourceGraphic,
        input2: r(7),
        op: CompositeOp::In,
    });
    let mut alpha = [0.0; 20];
    alpha[18] = 1.0;
    p.push(Primitive::ColorMatrix {
        input: r(8),
        matrix: ColorMatrix::Matrix(Box::new(alpha)),
    });
    let mut grown = vec![r(9)];
    for k in 0..16 {
        let angle = std::f64::consts::TAU * f64::from(k) / 16.0;
        p.push(Primitive::Offset {
            input: r(9),
            dx: grow * libm::cos(angle),
            dy: grow * libm::sin(angle),
        });
        grown.push(r(10 + k as usize));
    }
    p.push(Primitive::Merge { inputs: grown });
    p.push(Primitive::GaussianBlur {
        input: r(26),
        std_dev_x: glow,
        std_dev_y: glow,
    });
    p.push(Primitive::Flood {
        color: color("FFC000", 0.6),
    });
    p.push(Primitive::Composite {
        input: r(28),
        input2: r(27),
        op: CompositeOp::In,
    });
    p.push(Primitive::Merge {
        inputs: vec![r(29), r(8)],
    });
    if pad {
        p.push(Primitive::Flood {
            color: color("000000", 0.0),
        });
        p.push(Primitive::Merge {
            inputs: vec![r(31), r(30)],
        });
    }
    let region = Rect::new(
        shape.x - shape.width / 2.0,
        shape.y - shape.height / 2.0,
        shape.width * 2.0,
        shape.height * 2.0,
    );
    let mut group = Group::new(vec![filled(Path::rect(shape).expect("a box"), "4472C4")]);
    group.filter = Some(Box::new(
        Filter::new(region, p)
            .expect("a filter")
            .with_space(FilterSpace::Srgb),
    ));
    group.transform = Affine::rotate(turn, shape.x, shape.y);
    Item::Group(group)
}

#[test]
fn a_soft_edge_cut_to_its_reach_matches_one_computed_over_its_region() {
    // The result cut to the drawing grown by the effect's reach, computed only where it
    // shows, against the whole region computed everywhere: a primitive the demand does not
    // follow turns the demand off, and a transparent flood merged under the result keeps
    // the region. Edges of fractional coverage and a turned group, whose result is
    // resampled, draw the same pixels.
    let unread = || vec![Primitive::Image { items: Vec::new() }];
    for (shape, turn) in [
        (Rect::new(120.0, 90.0, 160.0, 110.0), 0.0),
        (Rect::new(120.3, 90.6, 159.5, 110.2), 0.0),
        (Rect::new(120.0, 90.0, 160.0, 110.0), 17.0),
    ] {
        let drawn = |lead: Vec<Primitive>, pad: bool| {
            let mut slide = DisplayList::new(400.0, 300.0).expect("a list");
            slide.items.push(softened(lead, pad, shape, turn));
            render(&slide, &[], 2.0).expect("drawn")
        };
        let fast = drawn(Vec::new(), false);
        let whole = drawn(unread(), true);
        assert!(fast.premultiplied().iter().any(|v| *v != 0));
        assert!(
            fast.premultiplied() == whole.premultiplied(),
            "{shape:?} {turn}"
        );
    }
}

/// A full-screen slide of large shapes with glows, drawn at twice its size: the time
/// each takes and a hash of its pixels, which a faster filter keeps.
#[test]
#[ignore = "a timing, run by hand"]
fn glow_slides_draw_quickly() {
    use std::time::Instant;
    let mut empty = DisplayList::new(1920.0, 1080.0).expect("a list");
    empty
        .items
        .push(filled(rect(160.0, 120.0, 1600.0, 840.0), "4472C4"));
    let start = Instant::now();
    render(&empty, &[], 2.0).expect("drawn");
    eprintln!("no glow: {:?}", start.elapsed());
    for count in [1usize, 7] {
        let mut slide = DisplayList::new(1920.0, 1080.0).expect("a list");
        for k in 0..count {
            let k = k as f64;
            let shape = if count == 1 {
                Rect::new(160.0, 120.0, 1600.0, 840.0)
            } else {
                Rect::new(60.0 + k * 40.0, 60.0 + k * 50.0, 1300.0, 600.0)
            };
            slide.items.push(glowing(shape, 26.7, "FFC000"));
        }
        let start = Instant::now();
        let raster = render(&slide, &[], 2.0).expect("drawn");
        let took = start.elapsed();
        let hash = raster
            .premultiplied()
            .iter()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)
            });
        eprintln!("{count} glows: {took:?} hash {hash:016x}");
    }
}
