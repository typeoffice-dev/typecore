//! Pictures, refusals and the document as a whole.

use typecore_draw::SvgOrigin;

use super::*;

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
    let svg = write_svg(&list, &[], &Names).expect("written");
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
fn an_svg_picture_is_written_at_the_size_it_is_drawn() {
    let mut list = DisplayList::new(500.0, 300.0).expect("a list");
    let id = list
        .add_image(ImageData {
            format: ImageFormat::Svg(SvgOrigin::Blip),
            bytes: Arc::from(&b"<svg/>"[..]),
            width: 199,
            height: 119,
        })
        .expect("an id");
    let cropped = Picture::new(
        id,
        Rect::new(100.0, 50.0, 200.0, 120.0),
        Some(Rect::new(99.5, 0.0, 99.5, 119.0)),
    )
    .expect("a picture");
    list.items = vec![Item::Picture(cropped)];
    let svg = write_svg(&list, &[], &Names).expect("written");
    let doc = Document::parse(&svg).expect("parsed");
    // No shared definition: the image is written inside its viewport, at
    // twice its intrinsic width where half of it fills the box.
    assert!(elements(&doc, "use").is_empty());
    let image = only(&doc, "image");
    assert_eq!(image.attribute("width"), Some("400"));
    assert_eq!(image.attribute("height"), Some("120"));
    assert_eq!(image.attribute("x"), Some("-200"));
    let viewport = image.parent_element().expect("its viewport");
    assert_eq!(viewport.tag_name().name(), "svg");
    assert_eq!(viewport.attribute("width"), Some("200"));
}

/// Each element holds the picture's file again, so past an amount the document leaves the picture
/// white where it is drawn once more.
#[test]
fn an_svg_picture_drawn_many_times_is_written_a_bounded_number_of_times() {
    let mut list = DisplayList::new(500.0, 300.0).expect("a list");
    let id = list
        .add_image(ImageData {
            format: ImageFormat::Svg(SvgOrigin::Metafile),
            bytes: Arc::from(vec![b' '; 8 << 20]),
            width: 10,
            height: 10,
        })
        .expect("an id");
    let picture = Picture::new(id, Rect::new(0.0, 0.0, 9.0, 9.0), None).expect("a picture");
    list.items = vec![Item::Picture(picture); 20];
    let svg = write_svg(&list, &[], &Names).expect("written");
    let written = |media: &str| svg.matches(&format!("href=\"data:{media};")).count();
    assert_eq!((written("image/svg+xml"), written("image/png")), (9, 11));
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
    let svg = write_svg(&list, &[], &Names).expect("written");
    assert!(
        svg.contains("href=\"data:image/png;base64,iVBORw0KGgo"),
        "{svg}"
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
        frame: None,
        growth: None,
    };
    assert_eq!(
        write_svg(&list(vec![Item::Path(nothing)]), &[], &Names),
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
