//! Links: an annotation over what a linked group or glyph run draws, a URL
//! as a URI action and a move inside the document as a go-to to the page
//! of that unit or named place; a link that runs code is refused. And what an SVG picture held that was
//! not drawn is counted.

use crate::common;

use std::num::NonZeroU32;
use std::sync::Arc;

use typecore_draw::{
    Affine, Group, ImageData, ImageFormat, Item, Jump, Link, Picture, Point, Rect, SvgOrigin,
};
use typecore_pdf::{PdfError, PdfOptions, PdfPage, Undrawn, UndrawnKind, export};
use typecore_pdf_inspect::{numbers_after, objects, objects_with, ref_after};

use common::{dejavu, export_one, filled, rect, run, slide};

fn linked(link: Link, area: Rect) -> Item {
    let mut group = Group::new(vec![filled(
        rect(area.x, area.y, area.width, area.height),
        "336699",
    )]);
    group.link = Some(link);
    Item::Group(group)
}

#[test]
fn a_linked_group_is_a_uri_annotation_over_what_it_draws() {
    let list = slide(vec![linked(
        Link::Url("https://example.com/a".to_owned()),
        Rect::new(100.0, 80.0, 200.0, 40.0),
    )]);
    let out = export_one(&list);
    let objects = objects(&out.pdf);
    let annots = objects_with(&objects, "/Subtype /Link");
    assert_eq!(annots.len(), 1);
    let dict = &annots[0].dict;
    assert!(dict.contains("/S /URI"), "{dict}");
    assert!(dict.contains("(https://example.com/a)"), "{dict}");
    // 100..300 by 80..120 px is 75..225 by 315..345 pt, y up from the
    // page's foot.
    assert_eq!(numbers_after(dict, "Rect"), vec![75.0, 315.0, 225.0, 345.0]);
    let page = objects_with(&objects, "/Type /Page")
        .into_iter()
        .find(|o| !o.dict.contains("/Pages"))
        .expect("the page");
    assert!(page.dict.contains("/Annots"), "{}", page.dict);
}

/// A shape laid over a picture for its link alone paints nothing: the annotation covers its box,
/// and a text box's covers the box as well as the words in it.
#[test]
fn a_linked_group_that_paints_nothing_is_an_annotation_over_its_box() {
    for (items, wanted) in [
        (Vec::new(), [75.0, 315.0, 225.0, 345.0]),
        (
            vec![filled(rect(0.0, 20.0, 40.0, 40.0), "336699")],
            [75.0, 300.0, 225.0, 345.0],
        ),
    ] {
        let mut group = Group::new(items);
        group.transform = Affine::translate(100.0, 80.0);
        group.link = Some(Link::Url("https://example.com/a".to_owned()));
        group.link_area = Some(Rect::new(0.0, 0.0, 200.0, 40.0));
        let out = export_one(&slide(vec![Item::Group(group)]));
        let objects = objects(&out.pdf);
        let annots = objects_with(&objects, "/Subtype /Link");
        assert_eq!(annots.len(), 1);
        assert_eq!(numbers_after(&annots[0].dict, "Rect"), wanted);
    }
}

#[test]
fn a_slide_jump_goes_to_that_slides_page_and_the_end_of_the_show_nowhere() {
    let third = Jump::Part(NonZeroU32::new(3).expect("non-zero"));
    let first = slide(vec![
        linked(Link::Internal(third), Rect::new(0.0, 0.0, 10.0, 10.0)),
        linked(Link::Internal(Jump::End), Rect::new(20.0, 0.0, 10.0, 10.0)),
    ]);
    let other = slide(Vec::new());
    let pages = [
        PdfPage::new(&first, &[]),
        PdfPage::new(&other, &[]),
        PdfPage::new(&other, &[]),
    ];
    let out = export(&pages, &PdfOptions::default()).expect("export");
    let objects = objects(&out.pdf);
    let annots = objects_with(&objects, "/Subtype /Link");
    assert_eq!(annots.len(), 1, "the end of the show has no page");
    assert!(
        objects.iter().all(|o| !o.dict.contains("/Named")),
        "no viewer's own named action stands in for the end of the show"
    );
    let dict = &annots[0].dict;
    assert!(dict.contains("/S /GoTo"), "{dict}");
    let kids = objects_with(&objects, "/Kids")
        .into_iter()
        .next()
        .expect("the page tree");
    let listed = kids
        .dict
        .split_once("/Kids [")
        .map(|(_, rest)| rest)
        .expect("the kids");
    let third_page = listed
        .split(" 0 R")
        .nth(2)
        .map(str::trim)
        .expect("a third kid")
        .to_owned();
    assert!(
        dict.contains(&format!("[{third_page} 0 R /Fit]")),
        "the go-to names the third page: {dict}"
    );
    assert_eq!(ref_after(dict, "P"), None);
}

#[test]
fn a_move_to_a_named_place_goes_to_the_page_holding_it() {
    let first = slide(vec![linked(
        Link::Anchor("results".to_owned()),
        Rect::new(0.0, 0.0, 10.0, 10.0),
    )]);
    let other = slide(Vec::new());
    let held = ["results"];
    let pages = [
        PdfPage::new(&first, &[]),
        PdfPage {
            anchors: &held,
            ..PdfPage::new(&other, &[])
        },
    ];
    let out = export(&pages, &PdfOptions::default()).expect("export");
    let held_objects = objects(&out.pdf);
    let annots = objects_with(&held_objects, "/Subtype /Link");
    assert_eq!(annots.len(), 1);
    let dict = &annots[0].dict;
    let listed = objects_with(&held_objects, "/Kids")
        .into_iter()
        .next()
        .expect("the page tree")
        .dict
        .split_once("/Kids [")
        .map(|(_, rest)| rest.to_owned())
        .expect("the kids");
    let second_page = listed
        .split(" 0 R")
        .nth(1)
        .map(str::trim)
        .expect("a second kid")
        .to_owned();
    assert!(
        dict.contains(&format!("[{second_page} 0 R /Fit]")),
        "the go-to names the page holding the place: {dict}"
    );

    let nowhere = slide(vec![linked(
        Link::Anchor("missing".to_owned()),
        Rect::new(0.0, 0.0, 10.0, 10.0),
    )]);
    let out = export(&[PdfPage::new(&nowhere, &[])], &PdfOptions::default()).expect("export");
    let written = objects(&out.pdf);
    assert!(
        objects_with(&written, "/Subtype /Link").is_empty(),
        "a place no page holds writes no link"
    );
}

#[test]
fn a_linked_run_is_an_annotation_as_tall_as_its_line() {
    let face = dejavu();
    let em = 20.0 / f64::from(face.units_per_em());
    let above = f64::from(face.ascender()) * em * 0.75;
    let below = f64::from(face.descender()) * em * 0.75;
    let mut list = slide(Vec::new());
    let mut word = run(&mut list, &face, "Link", 20.0, Point::new(100.0, 100.0));
    word.link = Some(Link::Url("mailto:someone@example.com".to_owned()));
    list.items = vec![Item::Glyphs(word)];
    let out = export(&[PdfPage::new(&list, &[face])], &PdfOptions::default()).expect("export");
    let objects = objects(&out.pdf);
    let annots = objects_with(&objects, "/Subtype /Link");
    assert_eq!(annots.len(), 1);
    let r = numbers_after(&annots[0].dict, "Rect");
    // The word starts at 100 px (75 pt), and its baseline is 100 px down (330 pt from the foot).
    let wanted = [75.0, 330.0 + below, 330.0 + above];
    assert!(
        [r[0], r[1], r[3]]
            .iter()
            .zip(wanted)
            .all(|(got, want)| (got - want).abs() < 0.1),
        "{r:?}, not {wanted:?}"
    );
    assert!(r[2] > r[0], "{r:?}");
}

#[test]
fn a_link_that_runs_code_is_refused() {
    let list = slide(vec![linked(
        Link::Url(" JavaScript:alert(1)".to_owned()),
        Rect::new(0.0, 0.0, 10.0, 10.0),
    )]);
    let err = export(&[PdfPage::new(&list, &[])], &PdfOptions::default()).expect_err("refused");
    assert!(matches!(err, PdfError::UnsafeLink { page: 1, .. }), "{err}");
}

#[test]
fn what_an_svg_picture_cannot_carry_is_counted() {
    // Text with no face given to set it in is something the display list does not carry.
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text x="1" y="8">Hi</text></svg>"##;
    let mut list = slide(Vec::new());
    let id = list
        .add_image(ImageData {
            format: ImageFormat::Svg(SvgOrigin::Blip),
            bytes: Arc::from(&svg[..]),
            width: 10,
            height: 10,
        })
        .expect("an id");
    list.items = vec![Item::Picture(
        Picture::new(id, Rect::new(0.0, 0.0, 10.0, 10.0), None).expect("a picture"),
    )];
    let out = export_one(&list);
    assert_eq!(
        out.undrawn,
        vec![Undrawn {
            page: 1,
            kind: UndrawnKind::SvgPicture,
            count: 1
        }]
    );
}
