//! SVG documents read into display lists: what each construct maps onto
//! and what is named as lost.

use std::sync::Arc;

use image::ExtendedColorType;
use image::codecs::webp::WebPEncoder;
use typecore_draw::{
    Affine, CompositeOp, FilterKind, FilterSpace, Input, Item, MaskKind, Paint, PathEl, Point,
    Primitive,
};

use super::*;

pub(super) fn read(svg: &str) -> SvgPicture {
    read_svg(svg.as_bytes(), 100.0, 50.0, &SvgFonts::new(&[])).expect("a picture")
}

/// The items of the picture's one root group.
fn root(picture: &SvgPicture) -> &typecore_draw::Group {
    match picture.list.items.as_slice() {
        [Item::Group(g)] => g,
        other => panic!("one root group, got {other:?}"),
    }
}

/// How many items of the picture, at any depth, `pick` holds for.
pub(super) fn count(picture: &SvgPicture, pick: impl Fn(&Item) -> bool) -> usize {
    let mut n = 0;
    for item in &picture.list.items {
        item.visit(&mut |i| {
            n += usize::from(pick(i));
            Ok(())
        })
        .expect("the counter never fails");
    }
    n
}

fn only<T>(items: &[T]) -> &T {
    assert_eq!(items.len(), 1, "one item");
    &items[0]
}

#[test]
fn a_rectangle_is_a_filled_path_in_a_root_stretched_to_the_box() {
    let picture = read(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50"><rect x="10" y="10" width="20" height="20" fill="#336699" fill-opacity="0.5"/></svg>"##,
    );
    assert!(picture.losses.is_empty());
    let g = root(&picture);
    // A 50 by 50 document in a 100 by 50 box.
    assert_eq!(g.transform, Affine::scale(2.0, 1.0));
    let Item::Path(p) = only(&g.items) else {
        panic!("a path")
    };
    let Some(fill) = &p.fill else {
        panic!("a fill")
    };
    let Paint::Solid(c) = fill.paint else {
        panic!("a colour")
    };
    assert_eq!(c.rgb, typecore_color::Rgb::new(0x33, 0x66, 0x99));
    assert!((c.alpha - 0.5).abs() < 1e-6);
    assert_eq!(p.path.elements()[0], PathEl::MoveTo(Point::new(10.0, 10.0)));
}

/// A blended group draws as a normal one and is no loss: PowerPoint 16.114 drew every
/// `mix-blend-mode` as normal (testing/powerpoint-probes/pictures-text, `svgblend`).
#[test]
fn a_blend_mode_draws_as_normal() {
    for mode in ["multiply", "screen", "difference", "luminosity"] {
        let picture = read(&format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50"><rect width="50" height="50" fill="#f08000"/><g style="mix-blend-mode:{mode}"><circle cx="25" cy="25" r="10" fill="#d23c8c"/></g></svg>"##
        ));
        assert!(picture.losses.is_empty(), "{mode}: {:?}", picture.losses);
        let paths = count(&picture, |i| matches!(i, Item::Path(_)));
        assert_eq!(paths, 2, "{mode}");
    }
}

#[test]
fn a_gradient_folds_the_fill_opacity_into_its_stops() {
    let picture = read(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><defs><linearGradient id="g" x1="0" x2="1"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue" stop-opacity="0.5"/></linearGradient></defs><rect width="100" height="50" fill="url(#g)" fill-opacity="0.5"/></svg>"##,
    );
    let Item::Path(p) = only(&root(&picture).items) else {
        panic!("a path")
    };
    let Some(Paint::Linear(g)) = p.fill.as_ref().map(|f| &f.paint) else {
        panic!("a linear gradient")
    };
    let alphas: Vec<f64> = g.stops.as_slice().iter().map(|s| s.color.alpha).collect();
    assert_eq!(alphas, vec![0.5, 0.25]);
    // Bounding-box units are resolved to user space by usvg: the
    // gradient runs across the rectangle's 100 px.
    let mapped = g.transform.apply(g.end);
    assert!((mapped.x - 100.0).abs() < 1e-3, "{mapped:?}");
}

#[test]
fn a_clip_of_one_path_is_a_clip_and_of_two_an_alpha_mask() {
    let one = read(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><clipPath id="c"><rect width="10" height="10"/></clipPath><g clip-path="url(#c)"><rect width="100" height="50"/></g></svg>"##,
    );
    let Item::Group(g) = only(&root(&one).items) else {
        panic!("a group")
    };
    assert!(g.clip.is_some() && g.mask.is_none());
    let two = read(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><clipPath id="c"><rect width="10" height="10"/><rect x="20" width="10" height="10"/></clipPath><g clip-path="url(#c)"><rect width="100" height="50"/></g></svg>"##,
    );
    let Item::Group(g) = only(&root(&two).items) else {
        panic!("a group")
    };
    assert!(g.clip.is_none());
    let mask = g.mask.as_ref().expect("a mask");
    assert_eq!(mask.kind, MaskKind::Alpha);
}

#[test]
fn a_drop_shadow_becomes_the_five_primitives_it_is_defined_as() {
    let picture = read(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><filter id="f" color-interpolation-filters="sRGB"><feDropShadow dx="2" dy="3" stdDeviation="1"/></filter><rect width="10" height="10" filter="url(#f)"/></svg>"##,
    );
    assert!(picture.losses.is_empty(), "{:?}", picture.losses);
    let Item::Group(g) = only(&root(&picture).items) else {
        panic!("a group")
    };
    let filter = g.filter.as_ref().expect("a filter");
    assert_eq!(filter.space(), FilterSpace::Srgb);
    let p = filter.primitives();
    assert_eq!(p.len(), 5);
    assert!(matches!(
        p[0],
        Primitive::GaussianBlur {
            input: Input::SourceAlpha,
            ..
        }
    ));
    assert!(matches!(
        p[3],
        Primitive::Composite {
            op: CompositeOp::In,
            ..
        }
    ));
    assert_eq!(
        p[4],
        Primitive::Merge {
            inputs: vec![Input::Result(3), Input::SourceGraphic]
        }
    );
}

/// The filter of the only group `picture` draws.
fn filter_of(picture: &SvgPicture) -> typecore_draw::Filter {
    let Item::Group(g) = only(&root(picture).items) else {
        panic!("a group")
    };
    *g.filter.clone().expect("a filter")
}

#[test]
fn every_filter_primitive_svg_states_has_a_list_form() {
    // PowerPoint applies each of these (frames-and-pictures, svg): none is lost.
    for primitive in [
        r#"<feTurbulence type="fractalNoise" baseFrequency="0.05 0.1" numOctaves="2" seed="3"/>"#,
        r##"<feDiffuseLighting surfaceScale="5" lighting-color="#FFC000"><feDistantLight azimuth="45" elevation="45"/></feDiffuseLighting>"##,
        r#"<feSpecularLighting specularExponent="20"><fePointLight x="60" y="40" z="80"/></feSpecularLighting>"#,
        r#"<feSpecularLighting><feSpotLight x="1" y="2" z="3" pointsAtX="4" limitingConeAngle="30"/></feSpecularLighting>"#,
        r#"<feDisplacementMap in2="SourceGraphic" scale="30" xChannelSelector="R" yChannelSelector="G"/>"#,
        r#"<feConvolveMatrix order="3" kernelMatrix="-1 -1 -1 -1 8 -1 -1 -1 -1" preserveAlpha="true"/>"#,
        r#"<feTile/>"#,
        r#"<feBlend in2="SourceAlpha" mode="color-dodge"/>"#,
    ] {
        let picture = read(&format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><filter id="f">{primitive}</filter><rect width="10" height="10" filter="url(#f)"/></svg>"##
        ));
        assert!(
            picture.losses.is_empty(),
            "{primitive}: {:?}",
            picture.losses
        );
        assert_eq!(filter_of(&picture).primitives().len(), 1, "{primitive}");
    }
}

#[test]
fn each_primitive_keeps_its_subregion_and_colour_space() {
    let picture = read(concat!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><filter id="f" x="0" y="0" width="1" height="1" filterUnits="userSpaceOnUse">"##,
        r##"<feFlood flood-color="#0070C0" x="20" y="20" width="20" height="20" result="a"/>"##,
        r##"<feGaussianBlur stdDeviation="2" color-interpolation-filters="sRGB"/>"##,
        r##"</filter><rect width="10" height="10" filter="url(#f)"/></svg>"##
    ));
    let filter = filter_of(&picture);
    let flood = filter.subregion(0).expect("the flood's subregion");
    assert_eq!(
        (flood.x, flood.y, flood.width, flood.height),
        (20.0, 20.0, 20.0, 20.0)
    );
    assert_eq!(filter.space_of(0), FilterSpace::LinearRgb);
    assert_eq!(filter.space_of(1), FilterSpace::Srgb);
}

#[test]
fn a_composite_and_a_merge_work_in_srgb() {
    let picture = read(concat!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><filter id="f">"##,
        r##"<feGaussianBlur in="SourceAlpha" stdDeviation="2" result="b"/>"##,
        r##"<feComposite in="b" in2="SourceAlpha" operator="in" result="c"/>"##,
        r##"<feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="c"/></feMerge>"##,
        r##"</filter><rect width="10" height="10" filter="url(#f)"/></svg>"##
    ));
    let filter = filter_of(&picture);
    assert_eq!(filter.space_of(0), FilterSpace::LinearRgb);
    assert_eq!(filter.space_of(1), FilterSpace::Srgb);
    assert_eq!(filter.space_of(2), FilterSpace::Srgb);
    // And it is drawn as an SVG picture's.
    assert_eq!(filter.kind(), FilterKind::SvgPicture);
}

#[test]
fn a_blur_deviation_is_kept_within_the_filter_region() {
    // The region of a 10 by 10 rectangle is 12 by 12: a deviation of 1e9 blurs as 12.
    let picture = read(concat!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><filter id="f">"##,
        r##"<feGaussianBlur stdDeviation="1000000000"/>"##,
        r##"</filter><rect width="10" height="10" filter="url(#f)"/></svg>"##
    ));
    let Primitive::GaussianBlur { std_dev_x, .. } = filter_of(&picture).primitives()[0] else {
        panic!("a blur");
    };
    assert!((std_dev_x - 12.0).abs() < 1e-3, "{std_dev_x}");
}

/// `bytes` as a data URL of the media type `media`.
pub(crate) fn data_url(media: &str, bytes: &[u8]) -> String {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut b64 = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | (u32::from(b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                b64.push(char::from(alphabet[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                b64.push('=');
            }
        }
    }
    format!("data:{media};base64,{b64}")
}

/// A 1 by 1 PNG of one opaque red pixel, as a data URL.
fn red_png_url() -> String {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().expect("a header");
    writer.write_image_data(&[255, 0, 0, 255]).expect("a pixel");
    writer.finish().expect("the end");
    data_url("image/png", &out)
}

/// A 1 by 1 lossless WebP of one opaque blue pixel, as a data URL.
pub(super) fn blue_webp_url() -> String {
    let mut out = Vec::new();
    WebPEncoder::new_lossless(&mut out)
        .encode(&[0, 0, 255, 255], 1, 1, ExtendedColorType::Rgba8)
        .expect("a WebP");
    data_url("image/webp", &out)
}

#[test]
fn an_embedded_picture_is_decoded_and_a_named_file_is_never_read() {
    let url = red_png_url();
    let picture = read(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="50"><image width="10" height="10" xlink:href="{url}"/><image x="20" width="10" height="10" xlink:href="Cargo.toml"/></svg>"##
    ));
    assert_eq!(picture.list.images().len(), 1);
    let image = &picture.list.images()[0];
    assert_eq!(&image.bytes[..], &[255, 0, 0, 255]);
    assert_eq!(count(&picture, |i| matches!(i, Item::Picture(_))), 1);
}

#[test]
fn an_embedded_webp_is_decoded_like_any_other_picture() {
    let url = blue_webp_url();
    let picture = read(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="50"><image width="10" height="10" xlink:href="{url}"/></svg>"##
    ));
    assert!(picture.losses.is_empty(), "{:?}", picture.losses);
    assert_eq!(&picture.list.images()[0].bytes[..], &[0, 0, 255, 255]);
}

#[test]
fn text_with_no_face_is_named_and_with_one_is_drawn_as_outlines() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><text x="5" y="30" font-family="Nonexistent" font-size="20">Hi</text></svg>"##;
    let bare = read(svg);
    assert_eq!(bare.losses, vec![SvgLoss::Text]);
    let dejavu = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("the DejaVu fixture");
    let fonts = SvgFonts::new(&[Arc::new(dejavu)]);
    let set = read_svg(svg.as_bytes(), 100.0, 50.0, &fonts).expect("a picture");
    assert!(set.losses.is_empty());
    assert!(
        count(&set, |i| matches!(i, Item::Path(_))) > 0,
        "the text is drawn as paths"
    );
}

#[test]
fn a_pattern_fill_with_an_opacity_is_faded_by_a_group() {
    let picture = read(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><pattern id="p" width="4" height="4" patternUnits="userSpaceOnUse"><rect width="2" height="2"/></pattern><rect width="100" height="50" fill="url(#p)" fill-opacity="0.5"/></svg>"##,
    );
    let Item::Group(g) = only(&root(&picture).items) else {
        panic!("a fading group")
    };
    assert!((g.opacity.get() - 0.5).abs() < 1e-6);
    let Item::Path(p) = only(&g.items) else {
        panic!("a path")
    };
    assert!(matches!(
        p.fill.as_ref().map(|f| &f.paint),
        Some(Paint::Pattern(_))
    ));
}

#[test]
fn the_same_document_reads_into_the_same_list() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><circle cx="20" cy="20" r="10" stroke="black" stroke-dasharray="3"/></svg>"##;
    assert_eq!(read(svg).list, read(svg).list);
}

#[test]
fn a_document_usvg_cannot_read_is_refused() {
    assert!(matches!(
        read_svg(b"<svg", 10.0, 10.0, &SvgFonts::new(&[])),
        Err(ImageError::Malformed(_))
    ));
}

/// The width each stroked path of `picture` is drawn at on the list.
fn stroke_widths(picture: &SvgPicture) -> Vec<f64> {
    fn walk(items: &[Item], at: Affine, out: &mut Vec<f64>) {
        for item in items {
            match item {
                Item::Group(g) => walk(&g.items, at.then(g.transform), out),
                Item::Path(p) => {
                    if let Some(s) = &p.stroke {
                        let [a, b, c, d, _, _] = at.matrix();
                        out.push(s.width() * (a * d - b * c).abs().sqrt());
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&picture.list.items, Affine::IDENTITY, &mut out);
    out
}

/// A stroke with `vector-effect="non-scaling-stroke"` keeps its width on the
/// list whatever the view box, the element's transform and the picture's
/// box scale it by; one without it scales with them.
#[test]
fn a_non_scaling_stroke_keeps_its_width_on_the_list() {
    let picture = read(
        r#"<svg viewBox="0 0 10 5"><g transform="scale(3)"><path id="fixed" d="M0 1 L3 1" stroke="red" stroke-width="2" vector-effect="non-scaling-stroke"/></g><path id="scaled" d="M0 4 L9 4" stroke="red" stroke-width="2"/></svg>"#,
    );
    let widths = stroke_widths(&picture);
    assert_eq!(widths.len(), 2, "{widths:?}");
    assert!((widths[0] - 2.0).abs() < 1e-9, "{widths:?}");
    assert!((widths[1] - 20.0).abs() < 1e-9, "{widths:?}");
}
