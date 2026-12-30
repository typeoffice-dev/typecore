//! One slide becomes one page at the slide's size, with its paths and
//! pictures: a JPEG's bytes as they were, decoded pixels deflated with an
//! alpha mask, an SVG picture drawn in place as vectors.

use crate::common;

use std::sync::Arc;

use typecore_color::Rgb;
use typecore_draw::{
    Affine, Clip, Coverage, DisplayList, DrawError, EdgeMode, FillRule, Group, ImageData,
    ImageFormat, Item, Opacity, Paint, PathItem, Picture, Point, Rect, Stroke, SvgOrigin,
};
use typecore_pdf::{PdfError, PdfOptions, PdfPage, Undrawn, UndrawnKind, UnshownMark, export};
use typecore_pdf_inspect::{contains, count, document_text, inflated_streams, page_content};

use common::{color, dejavu, export_one, filled, jpeg, png, rect, run, slide, solid};

fn picture(list: &mut DisplayList, image: ImageData, dest: Rect) -> Item {
    let id = list.add_image(image).expect("an id");
    Item::Picture(Picture::new(id, dest, None).expect("a picture"))
}

#[test]
fn a_slide_becomes_a_page_with_its_paths_and_images() {
    let jpeg = jpeg();
    // 2 by 2 red, its alpha 0, 85, 170, 255.
    let png = png(
        2,
        2,
        &[255, 0, 0, 0, 255, 0, 0, 85, 255, 0, 0, 170, 255, 0, 0, 255],
    );
    let mut list = slide(Vec::new());
    let framed = Item::Path(PathItem {
        stroke: Some(Stroke::new(Paint::Solid(color("FF0000", 1.0)), 4.0).expect("a stroke")),
        ..PathItem::filled(rect(100.0, 80.0, 300.0, 200.0), solid("336699"))
    });
    let mut faded = Group::new(vec![filled(rect(620.0, 220.0, 160.0, 160.0), "00AA00")]);
    faded.opacity = Opacity::new(0.5).expect("an opacity");
    let photo = picture(
        &mut list,
        ImageData {
            format: ImageFormat::Jpeg,
            bytes: Arc::from(jpeg.clone()),
            width: 8,
            height: 8,
        },
        Rect::new(500.0, 60.0, 200.0, 150.0),
    );
    let icon = picture(
        &mut list,
        ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(png),
            width: 2,
            height: 2,
        },
        Rect::new(120.0, 350.0, 100.0, 100.0),
    );
    list.items = vec![framed, Item::Group(faded), photo, icon];
    let out = export_one(&list);
    let pdf = &out.pdf;
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);

    // One page at 960 x 540 px, which is 720 x 405 pt.
    assert_eq!(
        count(pdf, b"/Type /Page\n") + count(pdf, b"/Type /Page "),
        1
    );
    assert!(contains(pdf, b"/MediaBox [0 0 720 405]"), "media box");

    // The JPEG's bytes are in the file as they were, under DCTDecode with
    // the size the header states.
    assert!(contains(pdf, &jpeg), "jpeg bytes kept");
    assert!(contains(pdf, b"/Filter /DCTDecode"));
    assert!(contains(pdf, b"/Width 8"));
    assert!(contains(pdf, b"/ColorSpace /DeviceRGB"));

    // The PNG's samples are deflated and its alpha is a soft mask.
    assert!(contains(pdf, b"/SMask "));
    assert!(contains(pdf, b"/ColorSpace /DeviceGray"));
    let streams = inflated_streams(pdf);
    let rgb = [255u8, 0, 0].repeat(4);
    assert!(streams.contains(&rgb), "png samples as rgb");
    assert!(
        streams.iter().any(|s| *s == [0u8, 85, 170, 255]),
        "alpha as gray"
    );

    // The page's content: the page transform, the rectangle's fill and
    // stroke, the opacity group as one form, and two images.
    let ops = page_content(pdf, "405");
    assert!(ops.contains("0.2 0.4 0.6 rg"), "{ops}");
    assert!(ops.contains("1 0 0 RG"), "{ops}");
    assert!(ops.contains("4 w"), "{ops}");
    assert!(ops.contains("\nB\n"), "fill then stroke: {ops}");
    assert!(ops.contains("/GS1 gs"), "{ops}");
    assert_eq!(ops.matches(" Do").count(), 3, "form + two images: {ops}");
    // The JPEG is cut to its box and drawn over it: its 8 x 8 pixels
    // mapped onto 200 x 150, flipped upright.
    assert!(
        ops.contains("500 60 m\n700 60 l\n700 210 l\n500 210 l\nh\nW\nn\n25 0 0 18.75 500 60 cm\n8 0 0 -8 0 8 cm\n/Im2 Do"),
        "{ops}"
    );

    // The opacity group's form is an isolated transparency group with its
    // own resources, composited at 0.5.
    assert!(contains(pdf, b"/S /Transparency"));
    assert!(contains(pdf, b"/I true"));
    assert!(contains(pdf, b"/ca 0.5"));
    assert!(contains(pdf, b"/CA 0.5"));
    assert!(
        streams
            .iter()
            .any(|s| s.starts_with(b"q\nq\n0 0.6666667 0 rg\n620 220 m")),
        "the group's content stream, the square's fill"
    );
}

#[test]
fn a_clip_path_clips_and_a_played_metafile_is_drawn_in_place() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" width="10" height="10"><rect width="10" height="10" fill="#00ff00"/></svg>"##;
    let mut list = DisplayList::new(200.0, 100.0).expect("a list");
    let mut clipped = Group::new(vec![filled(rect(0.0, 0.0, 200.0, 100.0), "123456")]);
    clipped.clip = Some(Clip {
        path: rect(10.0, 10.0, 50.0, 30.0),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    let vector = picture(
        &mut list,
        ImageData {
            format: ImageFormat::Svg(SvgOrigin::Metafile),
            bytes: Arc::from(&svg[..]),
            width: 10,
            height: 10,
        },
        Rect::new(100.0, 50.0, 20.0, 20.0),
    );
    list.items = vec![Item::Group(clipped), vector];
    let out = export_one(&list);
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    let ops = page_content(&out.pdf, "75");
    assert!(
        ops.contains("10 10 m\n60 10 l\n60 40 l\n10 40 l\nh\nW\nn\n"),
        "{ops}"
    );
    // The SVG's green square is a path, scaled to the picture's box.
    assert!(ops.contains("0 1 0 rg"), "{ops}");
    assert!(ops.contains("2 0 0 2 100 50 cm"), "{ops}");
    assert_eq!(
        ops.matches(" Do").count(),
        0,
        "no image XObject for a vector picture"
    );
}

#[test]
fn an_svg_blip_filtered_or_not_is_placed_as_its_300_dpi_raster() {
    let plain = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect x="2" y="2" width="6" height="6" fill="#00ff00"/></svg>"##;
    let blurred = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><filter id="f"><feGaussianBlur stdDeviation="1"/></filter><rect x="2" y="2" width="6" height="6" fill="#00ff00" filter="url(#f)"/></svg>"##;
    for svg in [&plain[..], &blurred[..]] {
        let mut list = DisplayList::new(200.0, 100.0).expect("a list");
        let item = picture(
            &mut list,
            ImageData {
                format: ImageFormat::Svg(SvgOrigin::Blip),
                bytes: Arc::from(svg),
                width: 10,
                height: 10,
            },
            Rect::new(96.0, 48.0, 96.0, 48.0),
        );
        list.items = vec![item];
        let out = export_one(&list);
        let ops = page_content(&out.pdf, "75");
        // The box on the 300 dpi grid: 300 by 150 pixels, placed back on the
        // box (96 px at 0.75 pt a px is 72 pt).
        assert_eq!(ops.matches(" Do").count(), 1, "one image XObject: {ops}");
        assert!(contains(&out.pdf, b"/Width 300"), "a 300 pixel wide raster");
        assert!(
            contains(&out.pdf, b"/Height 150"),
            "a 150 pixel high raster"
        );
        assert!(!ops.contains("0 1 0 rg"), "no vector fill: {ops}");
    }
}

/// A filtered 10 by 10 SVG picture: a blurred green square.
fn blurred_svg() -> ImageData {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><filter id="f"><feGaussianBlur stdDeviation="1"/></filter><rect x="2" y="2" width="6" height="6" fill="#00ff00" filter="url(#f)"/></svg>"##;
    ImageData {
        format: ImageFormat::Svg(SvgOrigin::Blip),
        bytes: Arc::from(&svg[..]),
        width: 10,
        height: 10,
    }
}

#[test]
fn a_print_raster_in_a_moved_group_lies_on_the_pages_grid() {
    // Moved 10 px, the 96 px box spans 31.25 to 331.25 pixels of the page's
    // 300 dpi grid: 301 pixels from 31, not the 300 of its own space.
    let mut list = DisplayList::new(200.0, 100.0).expect("a list");
    let item = picture(&mut list, blurred_svg(), Rect::new(0.0, 0.0, 96.0, 48.0));
    let mut moved = Group::new(vec![item]);
    moved.transform = Affine::translate(10.0, 0.0);
    list.items = vec![Item::Group(moved)];
    let out = export_one(&list);
    assert!(contains(&out.pdf, b"/Width 301"), "301 pixels wide");
    assert!(!contains(&out.pdf, b"/Width 300"), "not the box's own grid");
}

#[test]
fn a_print_raster_placed_twice_is_one_image_object() {
    let mut list = DisplayList::new(200.0, 100.0).expect("a list");
    let image = blurred_svg();
    let a = picture(&mut list, image.clone(), Rect::new(0.0, 0.0, 48.0, 48.0));
    let b = picture(&mut list, image, Rect::new(0.0, 0.0, 48.0, 48.0));
    list.items = vec![a, b];
    let out = export_one(&list);
    let ops = page_content(&out.pdf, "75");
    assert_eq!(ops.matches(" Do").count(), 2, "placed twice: {ops}");
    assert_eq!(count(&out.pdf, b"/Width 150"), 2, "one raster and its mask");
}

#[test]
fn a_print_raster_holds_only_what_shows_on_the_page() {
    // A 960 px box of which the page shows 200 by 100 px.
    let mut list = DisplayList::new(200.0, 100.0).expect("a list");
    let item = picture(&mut list, blurred_svg(), Rect::new(0.0, 0.0, 960.0, 960.0));
    list.items = vec![item];
    let out = export_one(&list);
    assert!(contains(&out.pdf, b"/Width 625"), "200 px at 300 dpi");
    assert!(
        contains(&out.pdf, b"/Height 313"),
        "100 px at 300 dpi, one more"
    );
    assert!(!contains(&out.pdf, b"/Width 3000"), "not the whole box");
}

#[test]
fn an_invalid_list_names_its_page() {
    let good = DisplayList::new(10.0, 10.0).expect("a list");
    let mut bad = DisplayList::new(10.0, 10.0).expect("a list");
    bad.items = vec![Item::Path(PathItem {
        fill: None,
        ..PathItem::filled(rect(0.0, 0.0, 1.0, 1.0), solid("000000"))
    })];
    let err = export(
        &[PdfPage::new(&good, &[]), PdfPage::new(&bad, &[])],
        &PdfOptions::default(),
    )
    .expect_err("the second page is invalid");
    assert_eq!(
        err,
        PdfError::Invalid {
            page: 2,
            error: DrawError::PaintsNothing
        }
    );
}

#[test]
fn a_transformed_group_places_its_items() {
    let mut moved = Group::new(vec![filled(rect(0.0, 0.0, 10.0, 10.0), "FF0000")]);
    moved.transform = Affine::translate(30.0, 40.0);
    let out = export_one(&slide(vec![Item::Group(moved)]));
    let ops = page_content(&out.pdf, "405");
    assert!(ops.contains("1 0 0 1 30 40 cm"), "{ops}");
}

/// A picture that does not decode, or whose bytes no reader recognises, is written as a white
/// box with a one point black border, and the export goes on to the pages after it, as
/// PowerPoint 16.114 writes such a picture into its PDF (measured).
#[test]
fn a_picture_that_does_not_decode_is_a_box_and_the_export_goes_on() {
    let whole = png(2, 2, &[255, 0, 0, 255].repeat(4));
    let mut list = slide(Vec::new());
    let cut = picture(
        &mut list,
        ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(whole[..40].to_vec()),
            width: 2,
            height: 2,
        },
        Rect::new(100.0, 100.0, 200.0, 150.0),
    );
    let unread = picture(
        &mut list,
        ImageData::unread(Arc::from(vec![7u8; 64])),
        Rect::new(400.0, 100.0, 200.0, 150.0),
    );
    list.items = vec![cut, unread];
    let after = slide(vec![filled(rect(0.0, 0.0, 10.0, 10.0), "00AA00")]);
    let out = export(
        &[PdfPage::new(&list, &[]), PdfPage::new(&after, &[])],
        &PdfOptions::default(),
    )
    .expect("the export goes on past the pictures");
    let ops = page_content(&out.pdf, "405");
    assert_eq!(
        count(ops.as_bytes(), b"1 1 1 rg"),
        2,
        "two white boxes: {ops}"
    );
    assert_eq!(
        count(ops.as_bytes(), b"0 0 0 RG"),
        2,
        "each with a black border"
    );
    assert!(!contains(ops.as_bytes(), b" Do"), "no image is drawn");
    assert_eq!(
        out.undrawn,
        vec![Undrawn {
            page: 1,
            kind: UndrawnKind::Picture,
            count: 2,
        }],
        "the two pictures are told as left out of the first page"
    );
}

/// With the caller's mark, the box holds the icon, drawn in the mark's ink, and the words,
/// which the page's text layer carries, as PowerPoint 16.114 writes them (measured).
/// A picture no reader reads leaves a box and the rest of the page, whatever its format is, and
/// one the page has not enough left for does so on that page alone.
#[test]
fn a_page_leaves_out_the_pictures_it_cannot_read_and_goes_on() {
    let place = Rect::new(100.0, 100.0, 200.0, 150.0);
    let stated = |format: ImageFormat, bytes: &[u8], side: u32| ImageData {
        format,
        bytes: Arc::from(bytes),
        width: side,
        height: side,
    };
    let svg = ImageFormat::Svg(SvgOrigin::Metafile);
    let mut list = slide(Vec::new());
    list.items = vec![
        picture(&mut list, stated(svg, b"<svg", 9), place),
        picture(
            &mut list,
            stated(ImageFormat::Jpeg, b"\xFF\xD8\xFF\xD9", 1),
            place,
        ),
        picture(
            &mut list,
            stated(ImageFormat::Webp, b"RIFF\0\0\0\0WEBP", 1),
            place,
        ),
        filled(rect(0.0, 0.0, 10.0, 10.0), "00AA00"),
    ];
    let good = png(2, 2, &[255, 0, 0, 255].repeat(4));
    let mut after = slide(Vec::new());
    after.items = vec![picture(
        &mut after,
        stated(ImageFormat::Png, &good, 2),
        place,
    )];
    // Nine pictures that state 30,000 pixels a side, none of which decodes, and the good one.
    let mut full = slide(Vec::new());
    full.items = (0..9u8)
        .map(|tag| {
            picture(
                &mut full,
                stated(ImageFormat::Png, &[tag; 9], 30_000),
                place,
            )
        })
        .collect();
    let last = picture(&mut full, stated(ImageFormat::Png, &good, 2), place);
    full.items.push(last);
    let pages = [&list, &full, &after].map(|list| PdfPage::new(list, &[]));
    let out = export(&pages, &PdfOptions::default()).expect("the export");
    let left_out: Vec<(usize, usize)> = out
        .undrawn
        .iter()
        .filter(|u| u.kind == UndrawnKind::Picture)
        .map(|u| (u.page, u.count))
        .collect();
    assert_eq!(left_out, [(1, 3), (2, 9)]);
}

#[test]
fn a_picture_that_does_not_decode_is_marked_with_the_callers_icon_and_words() {
    let mut list = slide(Vec::new());
    let unread = picture(
        &mut list,
        ImageData::unread(Arc::from(vec![7u8; 64])),
        Rect::new(100.0, 100.0, 300.0, 200.0),
    );
    list.items = vec![unread];
    let mut icon = DisplayList::new(20.0, 20.0).expect("a list");
    icon.items = vec![filled(rect(2.0, 2.0, 16.0, 16.0), "212121")];
    let options = PdfOptions {
        unshown: Some(UnshownMark {
            words: "The picture can't be displayed.".to_string(),
            face: dejavu(),
            icon: Some(Arc::new(icon)),
            ink: Rgb::new(0xEB, 0x48, 0x3F),
        }),
        ..PdfOptions::default()
    };
    let out = export(&[PdfPage::new(&list, &[])], &options).expect("the export");
    let text = document_text(&out.pdf);
    assert!(
        text[0]
            .replace('\n', " ")
            .contains("The picture can't be displayed."),
        "{text:?}"
    );
    let ops = page_content(&out.pdf, "405");
    assert!(
        contains(ops.as_bytes(), b"0.92156863 0.28235295 0.24705882 rg"),
        "{ops}"
    );
}

/// The widths a page's content sets for its strokes, in the order it sets them.
fn widths(ops: &str) -> Vec<&str> {
    ops.lines().filter_map(|op| op.strip_suffix(" w")).collect()
}

/// A path's line is as wide as it states, and one of width 0 is not written: PDF draws `0 w` as thin
/// as a device can, where PowerPoint writes nothing.
#[test]
fn a_line_of_no_width_is_not_written() {
    let framed = |x: f64, width: f64| {
        let stroke = Stroke::new(Paint::Solid(color("FF0000", 1.0)), width).expect("a stroke");
        Item::Path(PathItem::stroked(rect(x, 80.0, 60.0, 60.0), stroke))
    };
    let thin = export_one(&slide(vec![framed(10.0, 0.0), framed(100.0, 0.05)]));
    let ops = page_content(&thin.pdf, "405");
    assert_eq!(widths(&ops), ["0.05"], "{ops}");
    let none = export_one(&slide(vec![framed(10.0, 0.0)]));
    let ops = page_content(&none.pdf, "405");
    assert!(!ops.contains("\nS\n"), "{ops}");
}

/// The line round letters is whole points wide, at least one, as PowerPoint writes it, whatever a
/// group's scale makes of a px; the stroke emboldening a face is as wide as it states.
#[test]
fn a_line_round_letters_is_whole_points_wide() {
    let face = dejavu();
    let width_of = |px: f64, coverage: Coverage, scale: f64| {
        let mut list = slide(Vec::new());
        let mut run = run(&mut list, &face, "H", 48.0, Point::new(40.0, 100.0));
        let mut stroke = Stroke::new(Paint::Solid(color("FF0000", 1.0)), px).expect("a stroke");
        stroke.coverage = coverage;
        run.stroke = Some(stroke);
        let mut group = Group::new(vec![Item::Glyphs(run)]);
        group.transform = Affine::scale(scale, scale);
        list.items = vec![Item::Group(group)];
        let page = PdfPage::new(&list, std::slice::from_ref(&face));
        let out = export(&[page], &PdfOptions::default()).expect("exported");
        let ops = page_content(&out.pdf, "405");
        let widths = widths(&ops);
        assert_eq!(widths.len(), 1, "{ops}");
        let width: f64 = widths[0].parse().expect("a width");
        // The page maps a px onto three quarters of a point.
        width * scale * 0.75
    };
    for (pt, written) in [
        (0.0, 1.0),
        (500.0 / 12_700.0, 1.0),
        (0.75, 1.0),
        (1.5, 2.0),
        (2.0, 2.0),
        (3.0, 3.0),
    ] {
        for scale in [1.0, 0.5] {
            let got = width_of(pt / 0.75 / scale, Coverage::Eighths, scale);
            assert!((got - written).abs() < 1e-4, "{pt} pt at {scale}: {got}");
        }
    }
    let bold = width_of(0.72, Coverage::Area, 1.0);
    assert!((bold - 0.54).abs() < 1e-4, "{bold}");
}
