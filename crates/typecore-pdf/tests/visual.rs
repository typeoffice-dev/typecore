//! The rest of the visual layer: gradients as shadings, patterns as
//! tiling patterns, masks as soft masks, filters as rasters, and what a
//! page refuses.

use crate::common;

use std::io::Cursor;
use std::sync::Arc;

use image::ExtendedColorType;
use image::codecs::webp::WebPEncoder;
use tiff::encoder::{TiffEncoder, colortype};
use typecore_draw::{
    Affine, Compose, Dash, DisplayList, Fill, FillRule, Filter, GradientStop, Group, ImageData,
    ImageFormat, Input, Item, LinearGradient, Mask, MaskKind, Opacity, Paint, PathItem, Pattern,
    Picture, Plane, PlaneOutline, PlanePaint, Point, Primitive, RadialGradient, Rect, Sight, Solid,
    Spread, Stops, Stroke, Warp,
};
use typecore_pdf_inspect::{contains, count, inflated_streams, page_content};

use common::{color, export_one, filled, jpeg, rect, slide};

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

fn painted(path: typecore_draw::Path, paint: Paint) -> Item {
    Item::Path(PathItem::filled(
        path,
        Fill {
            paint,
            rule: FillRule::NonZero,
        },
    ))
}

fn linear(start: (f64, f64), end: (f64, f64), stops: Stops, spread: Spread, at: Affine) -> Paint {
    Paint::Linear(Box::new(LinearGradient {
        start: Point::new(start.0, start.1),
        end: Point::new(end.0, end.1),
        stops,
        spread,
        transform: at,
    }))
}

#[test]
fn an_axial_gradient_is_a_shading_painted_into_the_clip() {
    // Two stops at one offset keep both colours as a hard edge; the last
    // stop is translucent, which asks for a luminosity soft mask. The
    // render states a bounding-box gradient in user space with the box in
    // its transform.
    let paint = linear(
        (0.0, 0.0),
        (1.0, 0.0),
        stops(&[
            (0.0, "FF0000", 1.0),
            (0.5, "00FF00", 1.0),
            (0.5, "0000FF", 1.0),
            (1.0, "000000", 0.5),
        ]),
        Spread::Pad,
        Affine::new([300.0, 0.0, 0.0, 200.0, 100.0, 80.0]),
    );
    let out = export_one(&slide(vec![painted(
        rect(100.0, 80.0, 300.0, 200.0),
        paint,
    )]));
    let pdf = &out.pdf;
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);

    assert!(contains(pdf, b"/ShadingType 2"));
    assert!(contains(pdf, b"/Coords [0 0 1 0]"), "axis");
    assert!(contains(pdf, b"/Extend [true true]"));
    // Three segments stitched at the two middle stops, the second pulled
    // a step past the first so both colours stay.
    assert!(contains(pdf, b"/FunctionType 3"));
    assert!(contains(pdf, b"/Bounds [0.5 0.5001]"), "bounds");
    assert!(contains(pdf, b"/C0 [1 0 0]"));
    assert!(contains(pdf, b"/C1 [0 1 0]"));
    // The alpha shading is gray and drives a luminosity mask.
    assert_eq!(count(pdf, b"/ShadingType 2"), 2, "colour and alpha");
    assert!(contains(pdf, b"/ColorSpace /DeviceGray"));
    assert!(contains(pdf, b"/S /Luminosity"));
    assert!(contains(pdf, b"/C0 [1]"));
    assert!(contains(pdf, b"/C1 [0.5]"));

    // The path clips, the mask state is set, and the shading is painted.
    let ops = page_content(pdf, "405");
    assert!(
        ops.contains(
            "100 80 m\n400 80 l\n400 280 l\n100 280 l\nh\nW\nn\n/GS1 gs\n300 0 0 200 100 80 cm\n/Sh1 sh"
        ),
        "{ops}"
    );
    // The mask form paints the alpha shading under the same transform.
    let streams = inflated_streams(pdf);
    assert!(
        streams
            .iter()
            .any(|s| s == b"q\n300 0 0 200 100 80 cm\n/Sh1 sh\nQ"),
        "the alpha mask's content"
    );
}

#[test]
fn a_radial_gradient_keeps_its_transform_and_focal_point() {
    let mut gradient = RadialGradient::new(
        Point::new(200.0, 100.0),
        50.0,
        Point::new(210.0, 100.0),
        0.0,
        stops(&[(0.0, "FFFFFF", 1.0), (1.0, "000000", 1.0)]),
    )
    .expect("a gradient");
    gradient.transform = Affine::translate(5.0, 0.0);
    let out = export_one(&slide(vec![painted(
        rect(150.0, 50.0, 100.0, 100.0),
        Paint::Radial(Box::new(gradient)),
    )]));
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    assert!(contains(&out.pdf, b"/ShadingType 3"));
    assert!(
        contains(&out.pdf, b"/Coords [210 100 0 200 100 50]"),
        "focal point, then centre and radius"
    );
    // Two stops need no stitching: one exponential function.
    assert!(!contains(&out.pdf, b"/FunctionType 3"));
    assert!(contains(&out.pdf, b"/FunctionType 2"));
    let ops = page_content(&out.pdf, "405");
    assert!(ops.contains("W\nn\n1 0 0 1 5 0 cm\n/Sh1 sh"), "{ops}");
}

#[test]
fn a_spread_is_the_stop_function_tiled_across_the_area() {
    let two = || stops(&[(0.0, "FF0000", 1.0), (1.0, "0000FF", 1.0)]);
    let repeat = linear(
        (0.0, 0.0),
        (20.0, 0.0),
        two(),
        Spread::Repeat,
        Affine::IDENTITY,
    );
    let reflect = linear(
        (0.0, 0.0),
        (20.0, 0.0),
        two(),
        Spread::Reflect,
        Affine::IDENTITY,
    );
    let radial = |focus: f64| {
        let mut g = RadialGradient::new(
            Point::new(50.0, 50.0),
            10.0,
            Point::new(focus, 50.0),
            0.0,
            two(),
        )
        .expect("a gradient");
        g.spread = Spread::Repeat;
        Paint::Radial(Box::new(g))
    };
    let out = export_one(&slide(vec![
        painted(rect(0.0, 0.0, 100.0, 10.0), repeat),
        painted(rect(0.0, 20.0, 100.0, 10.0), reflect),
        painted(rect(0.0, 40.0, 100.0, 100.0), radial(50.0)),
        painted(rect(200.0, 40.0, 100.0, 100.0), radial(55.0)),
    ]));
    let pdf = &out.pdf;
    // The rectangle spans t in [0, 5] along a 20 px axis: five copies.
    assert!(contains(pdf, b"/Coords [0 0 100 0]"), "the tiled axis");
    assert!(contains(pdf, b"/Bounds [0.2 0.4 0.6 0.8]"));
    assert!(contains(pdf, b"/Encode [0 1 0 1 0 1 0 1 0 1]"), "repeat");
    assert!(contains(pdf, b"/Encode [0 1 1 0 0 1 1 0 0 1]"), "reflect");
    // The concentric radial spread grows the circle to the farthest corner
    // of the box: from (50, 50) to (100, 140) is 103 px, eleven radii.
    assert!(
        contains(pdf, b"/Coords [50 50 0 50 50 110]"),
        "tiled radius"
    );
    // The off-centre one moves its centre 5 px left and grows its radius
    // by 10 px per copy, from the focal point outward; the box's farthest
    // corners lie on the circle of copy 50.6, so 51 copies reach them.
    assert!(
        contains(pdf, b"/Coords [55 50 0 -200 50 510]"),
        "the off-centre circles at copies 0 and 51"
    );
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
}

#[test]
fn a_gradient_stroke_is_its_outline_filled_with_the_shading() {
    let paint = linear(
        (0.0, 0.0),
        (200.0, 0.0),
        stops(&[(0.0, "FF0000", 1.0), (1.0, "0000FF", 1.0)]),
        Spread::Pad,
        Affine::IDENTITY,
    );
    let mut stroke = Stroke::new(paint, 8.0).expect("a stroke");
    stroke.dash = Some(Dash::new(vec![20.0, 10.0], 0.0).expect("a dash"));
    let out = export_one(&slide(vec![Item::Path(PathItem::stroked(
        rect(10.0, 10.0, 190.0, 40.0),
        stroke,
    ))]));
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    let ops = page_content(&out.pdf, "405");
    assert!(ops.contains("W\nn\n/Sh1 sh"), "the outline clips: {ops}");
    assert!(!ops.contains("\nS\n"), "no solid stroke op: {ops}");
    assert!(!ops.contains(" w\n"), "no line width: {ops}");
    assert!(contains(&out.pdf, b"/Coords [0 0 200 0]"));
    // Dashes: the outline is many closed subpaths.
    assert!(ops.matches("\nh\n").count() >= 6, "{ops}");
}

#[test]
fn a_pattern_is_a_tiling_pattern_with_its_own_resources() {
    let mut list = slide(Vec::new());
    let id = list
        .add_image(ImageData {
            format: ImageFormat::Jpeg,
            bytes: Arc::from(jpeg()),
            width: 8,
            height: 8,
        })
        .expect("an id");
    let pattern = Pattern::new(
        Rect::new(5.0, 7.0, 20.0, 10.0),
        Affine::IDENTITY,
        vec![
            filled(rect(0.0, 0.0, 20.0, 10.0), "FF0000"),
            Item::Picture(
                Picture::new(id, Rect::new(0.0, 0.0, 2.0, 2.0), None).expect("a picture"),
            ),
        ],
    )
    .expect("a pattern");
    let mut faded = Group::new(vec![painted(
        rect(100.0, 80.0, 300.0, 200.0),
        Paint::Pattern(Box::new(pattern)),
    )]);
    faded.transform = Affine::translate(10.0, 20.0);
    faded.opacity = typecore_draw::Opacity::new(0.5).expect("an opacity");
    list.items = vec![Item::Group(faded)];
    let out = export_one(&list);
    let pdf = &out.pdf;
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    assert!(contains(pdf, b"/PatternType 1"));
    assert!(contains(pdf, b"/PaintType 1"));
    assert!(contains(pdf, b"/TilingType 1"));
    assert!(contains(pdf, b"/BBox [0 0 20 10]"));
    assert!(contains(pdf, b"/XStep 20"));
    assert!(contains(pdf, b"/YStep 10"));
    // Pattern space is the page's default space: the pixel-to-point flip,
    // the group's translation and the tile's origin.
    assert!(
        contains(pdf, b"/Matrix [0.75 0 0 -0.75 11.25 384.75]"),
        "pattern matrix"
    );
    // The cell carries the picture as its own resource; the fill names the
    // pattern in the pattern colour space inside the faded group's form.
    assert!(contains(pdf, b"/DCTDecode"));
    assert!(contains(pdf, b"/ca 0.5"));
    let streams: Vec<String> = inflated_streams(pdf)
        .into_iter()
        .map(|s| String::from_utf8_lossy(&s).into_owned())
        .collect();
    assert!(
        streams.iter().any(|s| s.contains("/Pattern cs\n/P1 scn\n")),
        "the fill in the pattern colour space"
    );
    let cell = streams
        .iter()
        .find(|s| s.starts_with("q\nq\n1 0 0 rg\n0 0 m\n20 0 l"))
        .expect("the cell's content");
    assert!(cell.contains("/Im1 Do"), "{cell}");
}

#[test]
fn a_masked_group_is_a_soft_masked_transparency_group() {
    let masked = |kind, mask_items: Vec<Item>, hex: &str| {
        let mut group = Group::new(vec![filled(rect(0.0, 0.0, 200.0, 100.0), hex)]);
        group.mask = Some(Box::new(Mask {
            kind,
            items: mask_items,
        }));
        Item::Group(group)
    };
    // A mask under its own mask: the inner one is a group's mask inside
    // the outer mask's items.
    let mut nested = Group::new(vec![filled(rect(0.0, 0.0, 200.0, 100.0), "FFFFFF")]);
    nested.mask = Some(Box::new(Mask {
        kind: MaskKind::Luminance,
        items: vec![filled(rect(0.0, 0.0, 200.0, 50.0), "FFFFFF")],
    }));
    let out = export_one(&slide(vec![
        masked(
            MaskKind::Luminance,
            vec![filled(rect(0.0, 0.0, 100.0, 100.0), "FFFFFF")],
            "FF0000",
        ),
        masked(MaskKind::Luminance, vec![Item::Group(nested)], "00FF00"),
        masked(
            MaskKind::Alpha,
            vec![filled(rect(0.0, 0.0, 50.0, 50.0), "123456")],
            "0000FF",
        ),
    ]));
    let pdf = &out.pdf;
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    // A colour form per mask, the nested one's own mask inside its
    // content; a luminosity state per masked group and one inside.
    assert_eq!(count(pdf, b"/CS /DeviceRGB"), 4);
    assert_eq!(count(pdf, b"/S /Luminosity"), 3);
    assert_eq!(count(pdf, b"/S /Alpha"), 1);
    assert!(contains(pdf, b"/BBox [0 0 200 100]"));
    // Each masked group is one form painted under its mask state.
    let ops = page_content(pdf, "405");
    assert_eq!(ops.matches(" gs\n/Im").count(), 3, "{ops}");
    assert_eq!(ops.matches(" Do").count(), 3, "{ops}");
}

#[test]
fn a_filtered_group_is_a_raster_with_an_alpha_mask() {
    let mut blurred = Group::new(vec![filled(rect(0.0, 0.0, 100.0, 50.0), "0000FF")]);
    blurred.filter = Some(Box::new(
        Filter::new(
            Rect::new(-10.0, -5.0, 120.0, 60.0),
            vec![Primitive::GaussianBlur {
                input: Input::SourceGraphic,
                std_dev_x: 4.0,
                std_dev_y: 4.0,
            }],
        )
        .expect("a filter"),
    ));
    let mut placed = Group::new(vec![Item::Group(blurred)]);
    placed.transform = Affine::translate(100.0, 100.0);
    let out = export_one(&slide(vec![Item::Group(placed)]));
    let pdf = &out.pdf;
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    // The filter region, 120 x 60 px, at two raster pixels per slide pixel.
    assert!(contains(pdf, b"/Width 240"), "raster width");
    assert!(contains(pdf, b"/Height 120"), "raster height");
    assert!(contains(pdf, b"/SMask "));
    assert!(contains(pdf, b"/ColorSpace /DeviceRGB"));
    let ops = page_content(pdf, "405");
    // Placed over the region: the group's translation plus the region's
    // origin at (-10, -5), flipped upright.
    assert!(ops.contains("120 0 0 -60 90 155 cm\n/Im1 Do"), "{ops}");
    assert!(
        !ops.contains(" rg"),
        "no vector fill for the blurred rect: {ops}"
    );

    // The raster's samples are blue where the rectangle is and transparent
    // at the region's edge.
    let streams = inflated_streams(pdf);
    let alpha = streams
        .iter()
        .find(|s| s.len() == 240 * 120)
        .expect("the alpha samples");
    assert_eq!(alpha[0], 0, "transparent corner");
    assert_eq!(alpha[60 * 240 + 120], 255, "opaque centre");
    let rgb = streams
        .iter()
        .find(|s| s.len() == 240 * 120 * 3)
        .expect("the colour samples");
    let centre = (60 * 240 + 120) * 3;
    assert_eq!(&rgb[centre..centre + 3], &[0, 0, 255]);
}

/// The cell of a pattern may be drawn in units of the box the pattern is laid over, as that of a
/// stretched picture is: a filtered group in it holds the pixels of the page it covers.
#[test]
fn a_filtered_group_in_a_patterns_cell_is_a_raster_of_the_pages_pixels() {
    let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
    let mut recoloured = Group::new(vec![filled(rect(0.0, 0.0, 0.5, 1.0), "0000FF")]);
    let blur = Primitive::GaussianBlur {
        input: Input::SourceGraphic,
        std_dev_x: 0.0,
        std_dev_y: 0.0,
    };
    recoloured.filter = Some(Box::new(Filter::new(whole, vec![blur]).expect("a filter")));
    let laid = Affine::new([100.0, 0.0, 0.0, 50.0, 40.0, 60.0]);
    let pattern = Pattern::new(whole, laid, vec![Item::Group(recoloured)]).expect("a pattern");
    let out = export_one(&slide(vec![painted(
        rect(40.0, 60.0, 100.0, 50.0),
        Paint::Pattern(Box::new(pattern)),
    )]));
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    // 100 px across at two raster pixels each, down as fine as across.
    let streams = inflated_streams(&out.pdf);
    let alpha = streams
        .iter()
        .find(|s| s.len() == 200 * 200)
        .expect("the alpha samples");
    let row = &alpha[100 * 200..101 * 200];
    assert!(row[..99].iter().all(|&a| a == 255) && row[101..].iter().all(|&a| a == 0));
}

#[test]
fn a_group_adding_an_item_is_a_raster_of_the_sum() {
    let faded = |colour: &str, opacity: f64, compose: Compose| {
        let mut group = Group::new(vec![filled(rect(10.0, 20.0, 100.0, 50.0), colour)]);
        group.opacity = Opacity::new(opacity).expect("an opacity");
        group.compose = compose;
        Item::Group(group)
    };
    let out = export_one(&slide(vec![Item::Group(Group::new(vec![
        faded("0000FF", 0.75, Compose::Over),
        faded("FF0000", 0.25, Compose::Plus),
    ]))]));
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    // Over the box of its items, at two raster pixels per slide pixel: a quarter of the red and
    // three quarters of the blue, opaque.
    let streams = inflated_streams(&out.pdf);
    let rgb = streams
        .iter()
        .find(|s| s.len() == 200 * 100 * 3)
        .expect("the colour samples");
    let centre = (50 * 200 + 100) * 3;
    assert!(
        rgb[centre..centre + 3]
            .iter()
            .zip([64_u8, 0, 191])
            .all(|(found, expected)| found.abs_diff(expected) <= 1),
        "{:?}",
        &rgb[centre..centre + 3]
    );
}

#[test]
fn a_tiff_and_a_webp_picture_are_written_as_their_decoded_samples() {
    let mut tiff = Cursor::new(Vec::new());
    TiffEncoder::new(&mut tiff)
        .expect("an encoder")
        .write_image::<colortype::RGB8>(1, 1, &[0, 255, 0])
        .expect("a TIFF");
    let mut webp = Vec::new();
    WebPEncoder::new_lossless(&mut webp)
        .encode(&[0, 0, 255, 255], 1, 1, ExtendedColorType::Rgba8)
        .expect("a WebP");
    for (format, bytes, rgb) in [
        (ImageFormat::Tiff, tiff.into_inner(), [0, 255, 0]),
        (ImageFormat::Webp, webp, [0, 0, 255]),
    ] {
        let mut list = slide(Vec::new());
        let id = list
            .add_image(ImageData {
                format,
                bytes: Arc::from(bytes),
                width: 1,
                height: 1,
            })
            .expect("an id");
        list.items = vec![Item::Picture(
            Picture::new(id, Rect::new(0.0, 0.0, 10.0, 10.0), None).expect("a picture"),
        )];
        let out = export_one(&list);
        assert!(
            inflated_streams(&out.pdf).iter().any(|s| s == &rgb),
            "{format:?}"
        );
    }
}

#[test]
fn a_picture_is_interpolated_as_powerpoint_draws_it() {
    // A 3 by 2 picture whose middle column is half transparent.
    let mut pixels = Vec::new();
    for _ in 0..2 {
        pixels.extend_from_slice(&[255, 0, 0, 255, 0, 255, 0, 128, 255, 0, 0, 255]);
    }
    let mut list = DisplayList::new(960.0, 540.0).expect("a list");
    let id = list
        .add_image(
            ImageData::rgba8(3, 2, typecore_draw::Alpha::Straight, Arc::from(pixels))
                .expect("pixels"),
        )
        .expect("an id");
    list.items = vec![Item::Picture(
        Picture::new(id, Rect::new(0.0, 0.0, 30.0, 20.0), None).expect("a picture"),
    )];
    let out = export_one(&list);
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    let streams = inflated_streams(&out.pdf);
    assert!(
        streams.iter().any(|s| s == &[255, 128, 255, 255, 128, 255]),
        "the alpha samples"
    );
    assert!(
        streams
            .iter()
            .any(|s| s.len() == 18 && s[..6] == [255, 0, 0, 0, 255, 0]),
        "the colour samples"
    );
    // Drawn ten times its size, a picture's samples blend as they do on
    // PowerPoint's page rather than standing as blocks.
    assert_eq!(count(&out.pdf, b"/Interpolate true"), 2, "image and mask");
    let ops = page_content(&out.pdf, "405");
    assert!(ops.contains("/Im1 Do"), "{ops}");
}

#[test]
fn a_solid_is_an_image_at_three_hundred_pixels_to_the_inch() {
    let corners = [(8.0, 8.0), (40.0, 8.0), (40.0, 24.0), (8.0, 24.0)];
    let front = Plane {
        outline: PlaneOutline::Quad(corners.map(|(x, y)| Point::new(x, y))),
        sight: Sight::flat(0.0),
        paint: PlanePaint::Drawing,
        shading: None,
        beneath: false,
    };
    let solid = Solid::new(vec![front], Vec::new()).expect("a solid");
    let source = Group::new(vec![filled(rect(0.0, 0.0, 48.0, 32.0), "C86428")]);
    let area = Rect::new(0.0, 0.0, 48.0, 32.0);
    let warp = Warp::over(source, area, solid).expect("a warp");
    let mut placed = Group::new(vec![Item::Warp(warp)]);
    placed.transform = Affine::translate(100.0, 100.0);
    let out = export_one(&slide(vec![Item::Group(placed)]));
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    let ops = page_content(&out.pdf, "405");
    // Over the 32 by 16 px it covers, and no path of what lies on it.
    assert!(ops.contains("32 0 0 -16 108 124 cm\n/Im1 Do"), "{ops}");
    assert!(!ops.contains(" rg"), "{ops}");
    let streams = inflated_streams(&out.pdf);
    let rgb = streams
        .iter()
        .find(|s| s.len() == 100 * 50 * 3)
        .expect("the colour samples");
    assert!(rgb.as_chunks::<3>().0.iter().all(|p| *p == [200, 100, 40]));
}
