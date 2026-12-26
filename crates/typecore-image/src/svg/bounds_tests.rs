//! Documents that ask for more than they hold are refused before anything follows what they ask
//! for, and those that refer to their parts as drawings do are read.

use typecore_draw::{MAX_OCTAVES, PathItem, Primitive};

use super::tests::{blue_webp_url, count, data_url, read};
use super::*;

pub(super) const HEAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">"#;

pub(super) fn refusal(within: &str) -> String {
    let svg = format!("{HEAD}{within}</svg>");
    match read_svg(svg.as_bytes(), 100.0, 50.0, &SvgFonts::new(&[])) {
        Err(ImageError::Malformed(why)) => why,
        Err(other) => panic!("refused otherwise: {other}"),
        Ok(picture) => panic!("read, {} items", count(&picture, |_| true)),
    }
}

pub(super) fn paths(within: &str) -> usize {
    drawn(&read(&format!("{HEAD}{within}</svg>")).list.items).len()
}

/// The paths `items` draw where they stand: not those a paint, a mask or a filter holds.
pub(super) fn drawn(items: &[Item]) -> Vec<&PathItem> {
    let each = items.iter().flat_map(|item| match item {
        Item::Path(path) => vec![path],
        Item::Group(group) => drawn(&group.items),
        _ => Vec::new(),
    });
    each.collect()
}

pub(super) const RECT: &str = r#"<rect width="9" height="9"/>"#;

#[test]
fn elements_used_twice_at_each_of_many_levels_are_refused() {
    let levels = |n: usize| {
        let mut svg = format!(r#"<defs><g id="g0">{RECT}</g>"#);
        for i in 1..=n {
            let used = format!(r##"<use href="#g{}"/>"##, i - 1).repeat(2);
            svg.push_str(&format!(r#"<g id="g{i}">{used}</g>"#));
        }
        format!(r##"{svg}</defs><use href="#g{n}"/>"##)
    };
    assert_eq!(paths(&levels(5)), 32);
    assert!(refusal(&levels(24)).contains("steps"));
}

#[test]
fn a_long_path_used_many_times_is_refused() {
    let line = "h1 1".repeat(20_000);
    let used = |times: usize| {
        let uses = r##"<use href="#p"/>"##.repeat(times);
        format!(r#"<path id="p" d="M0 0{line}"/>{uses}"#)
    };
    assert_eq!(paths(&used(5)), 6);
    assert!(refusal(&used(1_000)).contains("steps"));
}

#[test]
fn a_marker_at_each_point_of_a_long_path_is_counted_for_each() {
    let marked = |points: usize, marks: usize| {
        let marks = RECT.repeat(marks);
        let line = "l1 1 1 0".repeat(points);
        format!(
            r##"<marker id="m" markerWidth="9" markerHeight="9">{marks}</marker><g marker-mid="url(#m)"><path stroke="black" d="M0 0{line}"/></g>"##
        )
    };
    assert_eq!(paths(&marked(2, 1)), 4);
    assert!(refusal(&marked(5_000, 200)).contains("steps"));
}

#[test]
fn a_pattern_inherited_by_many_shapes_is_counted_for_each() {
    let filled = |shapes: usize| {
        let tile = RECT.repeat(200);
        let shapes = RECT.repeat(shapes);
        format!(
            r##"<style>.f {{ fill: url(#p) }}</style><pattern id="p" width="1" height="1">{tile}</pattern><g class="f">{shapes}</g>"##
        )
    };
    assert_eq!(paths(&filled(3)), 3);
    assert!(refusal(&filled(10_000)).contains("steps"));
}

#[test]
fn references_in_a_ring_are_refused_and_to_what_holds_them_left_out() {
    for (element, reference) in [
        ("clipPath", r#"clip-path="url(#ID)""#),
        ("mask", r#"mask="url(#ID)""#),
    ] {
        let ring: String = ["b", "c", "a"]
            .iter()
            .zip(["a", "b", "c"])
            .map(|(to, id)| {
                let reference = reference.replace("ID", to);
                format!(r#"<{element} id="{id}" {reference}>{RECT}</{element}>"#)
            })
            .collect();
        let first = reference.replace("ID", "a");
        let why = refusal(&format!("{ring}<g {first}>{RECT}</g>"));
        assert!(why.contains("ring"), "{why}");
    }
    let uses = r##"<g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g>"##;
    assert!(refusal(uses).contains("ring"));
    assert_eq!(
        paths(&format!(r##"<g id="a">{RECT}<g><use href="#a"/></g></g>"##)),
        1
    );
}

#[test]
fn elements_nested_past_the_bound_are_refused_by_tags_and_by_references() {
    let nested = |levels: usize| {
        let (open, close) = ("<g opacity=\"0.5\">".repeat(levels), "</g>".repeat(levels));
        format!("{open}{RECT}{close}")
    };
    assert_eq!(paths(&nested(bounds::MAX_DEPTH - 2)), 1);
    assert!(refusal(&nested(bounds::MAX_DEPTH - 1)).contains("deep"));
    assert!(refusal(&nested(100_000)).contains("deep"));
    let chain: String = (0..100)
        .map(|i| {
            let next = i + 1;
            format!(r##"<mask id="m{i}" mask="url(#m{next})">{RECT}</mask>"##)
        })
        .collect();
    let why = refusal(&format!(r##"{chain}<g mask="url(#m0)">{RECT}</g>"##));
    assert!(why.contains("deep"), "{why}");
    let filters = "url(#f) ".repeat(100);
    let filter = r#"<filter id="f"><feOffset dx="1"/></filter>"#;
    let why = refusal(&format!(r#"{filter}<g filter="{filters}">{RECT}</g>"#));
    assert!(why.contains("deep"), "{why}");
}

#[test]
fn a_selector_that_tries_every_way_up_a_deep_tree_is_refused() {
    let selector = format!("x {}", "g ".repeat(20));
    let (open, close) = ("<g>".repeat(50), "</g>".repeat(50));
    let svg =
        |selector: &str| format!("<style>{selector} {{ fill: red }}</style>{open}{RECT}{close}");
    assert_eq!(paths(&svg("g g > rect")), 1);
    assert!(refusal(&svg(&selector)).contains("steps"));
}

#[test]
fn a_rule_of_many_selectors_and_many_declarations_is_refused() {
    let selectors = vec!["a"; 20_000].join(",");
    let declarations = "fill:red;".repeat(20_000);
    let why = refusal(&format!(
        "<style>{selectors}{{{declarations}}}</style>{RECT}"
    ));
    assert!(why.contains("steps"), "{why}");
}

#[test]
fn what_the_parser_compares_with_all_before_it_is_bounded() {
    let attributes: String = (0..1_000).map(|i| format!(" a{i}=\"\"")).collect();
    assert!(refusal(&format!("<g{attributes}/>")).contains("attributes"));
    let prefixes: String = (0..100)
        .map(|i| format!("<g xmlns:p{i}=\"urn:{i}\"/>"))
        .collect();
    assert!(refusal(&prefixes).contains("prefixes"));
}

#[test]
fn an_entity_named_many_times_is_refused_and_one_an_export_declares_is_read() {
    let named = |value: &str, times: usize| {
        let refs = "&e;".repeat(times);
        format!(
            r#"<!DOCTYPE svg [ <!ENTITY ns "http://www.w3.org/2000/svg"> <!ENTITY e "{value}"> ]><svg xmlns="&ns;" width="9" height="9"><desc>{refs}</desc>{RECT}</svg>"#
        )
    };
    assert_eq!(
        count(&read(&named("x", 10)), |i| matches!(i, Item::Path(_))),
        1
    );
    for svg in [
        named(&"x".repeat(100_000), 1_000),
        named("&ns;&ns;", 1),
        named("<g/>", 1),
    ] {
        let read = read_svg(svg.as_bytes(), 9.0, 9.0, &SvgFonts::new(&[]));
        assert!(matches!(read, Err(ImageError::Malformed(_))), "{read:?}");
    }
}

#[test]
fn a_text_of_many_runs_is_refused() {
    let runs = "<tspan>word </tspan>".repeat(20_000);
    assert!(refusal(&format!("<text>{runs}</text>")).contains("steps"));
}

#[test]
fn a_picture_used_many_times_is_decoded_once() {
    let url = blue_webp_url();
    let image = format!(r#"<image id="i" width="9" height="9" href="{url}"/>"#);
    let uses = r##"<use href="#i"/>"##.repeat(20);
    let picture = read(&format!("{HEAD}{image}{uses}</svg>"));
    assert_eq!(count(&picture, |i| matches!(i, Item::Picture(_))), 21);
    assert_eq!(picture.list.images().len(), 1);
}

#[test]
fn the_pictures_of_a_document_decode_within_what_the_page_has_left() {
    let images: String = (0..6u8)
        .map(|shade| {
            let mut png = Vec::new();
            let mut encoder = png::Encoder::new(&mut png, 400, 300);
            encoder.set_color(png::ColorType::Grayscale);
            let mut writer = encoder.write_header().expect("a header");
            let pixels = vec![shade * 9; 120_000];
            writer.write_image_data(&pixels).expect("the pixels");
            writer.finish().expect("the end");
            let url = data_url("image/png", &png);
            format!(r#"<image width="9" height="9" href="{url}"/>"#)
        })
        .collect();
    let svg = format!("{HEAD}{images}</svg>");
    let sizes = |work: &mut PictureWork| {
        let fonts = SvgFonts::new(&[]);
        let picture = read_svg_within(svg.as_bytes(), 100.0, 50.0, &fonts, work).expect("read");
        let sizes: Vec<(u32, u32)> = picture
            .list
            .images()
            .iter()
            .map(|i| (i.width, i.height))
            .collect();
        (sizes, picture.losses)
    };
    let mut work = PictureWork::holding(8 * 120_000);
    let mut left = vec![(400, 300)];
    left.extend([(200, 150); 5]);
    assert_eq!(sizes(&mut work), (left, Vec::new()));
    // Another document of the page goes on with what this one left.
    assert_eq!(sizes(&mut work).0, [(200, 150); 6]);
    let mut none = PictureWork::holding(8 * 256 * 256 - 1);
    assert_eq!(sizes(&mut none), (Vec::new(), vec![SvgLoss::UnreadPicture]));
}

#[test]
fn a_picture_too_large_to_read_leaves_the_rest_of_its_document() {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 30_000, 20_000);
    encoder.set_color(png::ColorType::Grayscale);
    drop(encoder.write_header().expect("a header"));
    let url = data_url("image/png", &png);
    let picture = read(&format!(
        r#"{HEAD}<image width="9" height="9" href="{url}"/>{RECT}</svg>"#
    ));
    assert_eq!(picture.losses, [SvgLoss::UnreadPicture]);
    assert_eq!(drawn(&picture.list.items).len(), 1);
}

/// A document is read once and drawn for each element that names it.
#[test]
fn a_document_drawn_many_times_takes_its_steps_each_time() {
    let picture = |rects: usize| {
        let mut work = PictureWork::default();
        let svg = format!("{HEAD}{}</svg>", RECT.repeat(rects));
        let fonts = SvgFonts::new(&[]);
        let read = read_svg_within(svg.as_bytes(), 9.0, 9.0, &fonts, &mut work).expect("read");
        (0..100_000).take_while(|_| work.draw_again(&read)).count()
    };
    assert_eq!(picture(1), 100_000);
    let many = picture(5_000);
    assert!((10..5_000).contains(&many), "{many}");
}

/// What was gone through of a refused document counts too, so a page of many of them ends.
#[test]
fn the_documents_of_a_page_are_read_within_one_number_of_steps() {
    let levels: String = (0..24)
        .map(|i| {
            let next = i + 1;
            format!(r##"<g id="l{i}"><use href="#l{next}"/><use href="#l{next}"/></g>"##)
        })
        .collect();
    let refused = format!(r##"{HEAD}<defs>{levels}</defs><use href="#l0"/></svg>"##);
    // As long as the other: a document of more bytes than the page has left is not looked at.
    let good = format!("{HEAD}{RECT}{}</svg>", " ".repeat(refused.len()));
    let fonts = SvgFonts::new(&[]);
    let mut work = PictureWork::stepping(100 * refused.len() as u64);
    let mut read = |svg: &str| read_svg_within(svg.as_bytes(), 9.0, 9.0, &fonts, &mut work);
    assert!(read(&good).is_ok());
    // Each is gone through at least once, and the page has a hundred times its bytes.
    for _ in 0..100 {
        assert!(read(&refused).is_err());
    }
    assert!(read(&good).is_err());
}

#[test]
fn an_embedded_document_is_held_to_what_is_left() {
    let embedded = |within: &str| {
        let url = data_url("image/svg+xml", format!("{HEAD}{within}</svg>").as_bytes());
        format!(r#"{RECT}<image width="9" height="9" href="{url}"/>"#)
    };
    assert_eq!(paths(&embedded(RECT)), 2);
    // It stands two levels deep, and its own first element and its rectangle are two more.
    let nested = |levels: usize| {
        let (open, close) = ("<g opacity=\"0.5\">".repeat(levels), "</g>".repeat(levels));
        paths(&embedded(&format!("{open}{RECT}{close}")))
    };
    assert_eq!(nested(bounds::MAX_DEPTH - 4), 2);
    assert_eq!(nested(bounds::MAX_DEPTH - 3), 1);
}

/// `<svg width="9" height="9"><rect width="9" height="9"/></svg>`, of its namespace, as gzip packs
/// it.
const PACKED: [u8; 91] = [
    31, 139, 8, 0, 0, 0, 0, 0, 0, 255, 179, 41, 46, 75, 87, 168, 200, 205, 201, 43, 182, 85, 202,
    40, 41, 41, 176, 210, 215, 47, 47, 47, 215, 43, 55, 214, 203, 47, 74, 215, 55, 50, 48, 48, 208,
    7, 170, 80, 82, 40, 207, 76, 41, 201, 176, 85, 178, 84, 82, 200, 72, 205, 76, 207, 40, 1, 49,
    237, 108, 138, 82, 147, 75, 176, 74, 233, 219, 217, 128, 244, 217, 1, 0, 35, 60, 147, 248, 95,
    0, 0, 0,
];

#[test]
fn a_compressed_document_is_never_handed_on() {
    let handed_on = |mime: &str, data: &[u8]| {
        let mut asked = false;
        let kind = embedded(mime, data, &Budget::new(bounds::STEPS), || {
            asked = true;
            None
        });
        assert!(kind.is_none());
        asked
    };
    for mime in ["image/svg+xml", "text/plain", "image/svg"] {
        assert!(!handed_on(mime, &PACKED), "{mime}");
        let url = data_url(mime, &PACKED);
        let image = format!(r#"{RECT}<image width="9" height="9" href="{url}"/>"#);
        assert_eq!(paths(&image), 1, "{mime}");
    }
    assert!(handed_on("text/plain", b"\x89PNG\r\n\x1a\n"));
    assert!(handed_on("image/webp", b"RIFF\xff\0\0\0WEBP"));
    assert!(handed_on(
        "image/svg+xml",
        format!("{HEAD}{RECT}</svg>").as_bytes()
    ));
}

#[test]
fn what_a_filter_computes_at_each_pixel_is_bounded() {
    let filtered = |primitives: &str| {
        format!(
            r##"<filter id="f" x="0" y="0" width="1" height="1">{primitives}</filter><g filter="url(#f)">{RECT}</g>"##
        )
    };
    let noise = filtered(r#"<feTurbulence baseFrequency="0.1" numOctaves="4000000000"/>"#);
    let picture = read(&format!("{HEAD}{noise}</svg>"));
    let octaves: Vec<u32> = picture.list.items.iter().flat_map(octaves).collect();
    assert_eq!(octaves, [MAX_OCTAVES]);
    let kernel = |order: usize| {
        let entries = "1 ".repeat(order * order);
        let svg = format!(
            "{HEAD}{}</svg>",
            filtered(&format!(
                r#"<feConvolveMatrix order="{order}" kernelMatrix="{entries}"/>"#
            ))
        );
        read_svg(svg.as_bytes(), 100.0, 50.0, &SvgFonts::new(&[]))
    };
    assert!(kernel(9).is_ok());
    assert!(matches!(kernel(200), Err(ImageError::Draw(_))));
}

/// The octaves of every noise `item` holds.
fn octaves(item: &Item) -> Vec<u32> {
    let Item::Group(group) = item else {
        return Vec::new();
    };
    let own = group.filter.iter().flat_map(|f| f.primitives());
    let mut out: Vec<u32> = own
        .filter_map(|p| match p {
            Primitive::Turbulence { octaves, .. } => Some(*octaves),
            _ => None,
        })
        .collect();
    out.extend(group.items.iter().flat_map(octaves));
    out
}

#[test]
fn a_filter_of_many_primitives_that_name_one_another_is_refused() {
    let filtered = |primitives: usize| {
        let each = r#"<feOffset in="a" dx="1"/>"#.repeat(primitives);
        format!(
            r##"<filter id="f"><feOffset result="a"/>{each}</filter><g filter="url(#f)">{RECT}</g>"##
        )
    };
    assert_eq!(paths(&filtered(50)), 1);
    assert!(refusal(&filtered(20_000)).contains("steps"));
}
