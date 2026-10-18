//! Memory: a call keeps nothing once it returns, and a picture the list
//! draws many times is decoded once in the call.

use slideglance_draw::{FaceRef, ImageData, ImageFormat, Picture};

use super::path::run;
use super::picture::green_png;
use super::*;

/// How many times the operation is repeated.
const K: usize = 32;

/// An SVG picture holding text, which loads the call's faces for it.
const SVG_WITH_TEXT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><text x="1" y="8" font-family="DejaVu Sans" font-size="8">Hi</text></svg>"##;

/// A list drawing a glyph run, one PNG `K` times and one SVG picture
/// with text twice.
fn busy_list(faces: &[Arc<slideglance_font::FontFace>]) -> DisplayList {
    let mut l = list(Vec::new());
    let face = l
        .add_face(FaceRef {
            family: "DejaVu Sans".to_owned(),
            weight: 400,
            italic: false,
        })
        .expect("a face");
    let png = l
        .add_image(ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(green_png()),
            width: 1,
            height: 1,
        })
        .expect("an image");
    let svg = l
        .add_image(ImageData {
            format: ImageFormat::Svg,
            bytes: Arc::from(SVG_WITH_TEXT.as_bytes()),
            width: 20,
            height: 10,
        })
        .expect("an image");
    let ids: Vec<u16> = "HI"
        .chars()
        .map(|c| faces[0].glyph_index(c).map_or(0, |g| g.0))
        .collect();
    let mut items = vec![run(face, "HI", &ids)];
    for i in 0..K {
        let dest = Rect::new(i as f64, 0.0, 1.0, 1.0);
        items.push(Item::Picture(
            Picture::new(png, dest, None).expect("a picture"),
        ));
    }
    for x in [0.0, 20.0] {
        let dest = Rect::new(x, 10.0, 20.0, 10.0);
        items.push(Item::Picture(
            Picture::new(svg, dest, None).expect("a picture"),
        ));
    }
    l.items = items;
    l
}

/// The references held to the caller's faces, font file and picture bytes.
fn holders(faces: &[Arc<slideglance_font::FontFace>], l: &DisplayList) -> Vec<usize> {
    let file = faces[0].shared_data();
    let mut counts = vec![Arc::strong_count(&faces[0]), Arc::strong_count(&file) - 1];
    counts.extend(l.images().iter().map(|i| Arc::strong_count(&i.bytes)));
    counts
}

#[test]
fn repeated_renders_keep_nothing_and_a_picture_drawn_often_is_decoded_once() {
    let faces = faces();
    let l = busy_list(&faces);
    let before = holders(&faces, &l);
    let first = render(&l, &faces, 1.0).expect("drawn");
    // The PNG and the SVG picture, each once however often drawn.
    assert_eq!(first.decoded(), 2);
    for _ in 0..K {
        let again = render(&l, &faces, 1.0).expect("drawn");
        assert_eq!(again.decoded(), 2, "nothing is taken from an earlier call");
        assert_eq!(again.premultiplied(), first.premultiplied());
    }
    assert_eq!(
        holders(&faces, &l),
        before,
        "nothing the call was handed is held"
    );
}

#[test]
fn a_filtered_svg_pictures_print_raster_is_drawn_once_across_renders() {
    let image = super::picture::spread_svg("k-repeat");
    let mut l = list(Vec::new());
    let id = l.add_image(image).expect("an image");
    let picture = Picture::new(id, Rect::new(0.0, 0.0, 10.0, 10.0), None).expect("a picture");
    l.items = vec![Item::Picture(picture)];
    let first = render(&l, &[], 1.0).expect("drawn");
    assert_eq!(first.printed(), (1, 0));
    let held = crate::print_raster_bytes();
    assert!(held >= 32 * 32 * 4, "the raster is kept, {held} bytes held");
    for i in 0..K {
        // An edit elsewhere on the slide: another item drawn beside it.
        let mut edited = l.clone();
        edited
            .items
            .push(filled(rect(20.0, 0.0, 1.0 + i as f64 / 8.0, 5.0), "0000FF"));
        let again = render(&edited, &[], 1.0).expect("drawn");
        assert_eq!(again.printed(), (0, 1), "render {i} reuses the raster");
        // The picture's pixels, left of the edit.
        for y in 0..10 {
            let row = (y * 40 * 4) as usize;
            assert_eq!(
                &again.premultiplied()[row..row + 12 * 4],
                &first.premultiplied()[row..row + 12 * 4]
            );
        }
    }
    // Moving the picture lays it on the grid anew.
    let moved = Picture::new(id, Rect::new(0.5, 0.0, 10.0, 10.0), None).expect("a picture");
    l.items = vec![Item::Picture(moved)];
    assert_eq!(render(&l, &[], 1.0).expect("drawn").printed(), (1, 0));
}

#[test]
fn a_print_raster_is_drawn_again_for_other_faces() {
    let text = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10" id="faces-key"><filter id="f"><feGaussianBlur stdDeviation="0.5"/></filter><g filter="url(#f)"><text x="1" y="8" font-family="DejaVu Sans" font-size="8">Hi</text></g></svg>"##;
    let mut l = list(Vec::new());
    let id = l
        .add_image(ImageData {
            format: ImageFormat::Svg,
            bytes: Arc::from(text.as_bytes()),
            width: 20,
            height: 10,
        })
        .expect("an image");
    l.items = vec![Item::Picture(
        Picture::new(id, Rect::new(0.0, 0.0, 20.0, 10.0), None).expect("a picture"),
    )];
    let faces = faces();
    assert_eq!(render(&l, &faces, 1.0).expect("drawn").printed(), (1, 0));
    assert_eq!(render(&l, &faces, 1.0).expect("drawn").printed(), (0, 1));
    // Another face table (here one face more) may set the text otherwise:
    // not the raster drawn with the first.
    let more = [faces[0].clone(), faces[0].clone()];
    assert_eq!(render(&l, &more, 1.0).expect("drawn").printed(), (1, 0));
}
